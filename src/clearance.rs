// Cloudflare clearance reuse. A sandbox (see the `sandbrowser` service) solves the
// challenge in a real browser and returns the cookies plus the User-Agent that set
// them. `cf_clearance` is bound to that User-Agent, so both must be replayed exactly.
// Credentials are cached per host and attached to matching script requests; refresh
// them by calling `POST /admin/clearance` (a solve can take far longer than the
// script timeout, so it must not run inside a search).

use anyhow::{Context, Result, ensure};
use reqwest::Url;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
    sync::Mutex,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug, Deserialize)]
pub struct ClearanceCookie {
    pub name: String,
    pub value: String,
    #[serde(default)]
    pub domain: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    #[allow(dead_code)] // Retained for completeness; every replay here is HTTPS-only.
    pub secure: bool,
    #[serde(default)]
    pub expires: f64,
}

#[derive(Clone, Debug)]
pub struct Credentials {
    /// Host the credentials were solved for; empty cookie domains fall back to it.
    pub host: String,
    pub user_agent: String,
    pub cookies: Vec<ClearanceCookie>,
}

pub struct ClearanceStore {
    base: String,
    token: String,
    sandbox: String,
    cache: Mutex<HashMap<String, Credentials>>,
}

#[derive(Deserialize)]
struct SolveEnvelope {
    #[serde(default)]
    code: i64,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    data: Option<SolveData>,
}

#[derive(Deserialize)]
struct SolveData {
    #[serde(default)]
    user_agent: String,
    #[serde(default)]
    cookies: Vec<ClearanceCookie>,
    #[serde(default)]
    status: Option<i64>,
}

/// Sandbox identifiers come from the sandbrowser service and are embedded in URLs,
/// so only URL-safe characters are accepted.
pub(crate) fn validate_sandbox_id(sandbox: &str) -> Result<()> {
    ensure!(
        !sandbox.is_empty()
            && sandbox
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-'),
        "SANDBROWSER_SANDBOX must contain only letters, digits, '-' or '_'"
    );
    Ok(())
}

impl ClearanceStore {
    pub fn new(base: &str, token: &str, sandbox: &str) -> Result<Self> {
        let base = base.trim_end_matches('/');
        let parsed = Url::parse(base).context("SANDBROWSER_URL must be an absolute URL")?;
        ensure!(
            ["http", "https"].contains(&parsed.scheme()),
            "SANDBROWSER_URL must use HTTP or HTTPS"
        );
        validate_sandbox_id(sandbox)?;
        Ok(Self {
            base: base.to_string(),
            token: token.to_string(),
            sandbox: sandbox.to_string(),
            cache: Mutex::new(HashMap::new()),
        })
    }

    /// Ask the sandbox browser to solve the challenge and cache the credentials.
    pub async fn solve(&self, target: &str) -> Result<Credentials> {
        let parsed = Url::parse(target).context("clearance URL is invalid")?;
        let host = parsed
            .host_str()
            .context("clearance URL has no host")?
            .to_string();
        let endpoint = format!("{}/sandbox/{}/browser/solve", self.base, self.sandbox);
        let payload = serde_json::json!({ "url": target, "max_timeout_ms": 120000 }).to_string();
        let mut request = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(150))
            .build()?
            .post(&endpoint)
            .header("content-type", "application/json")
            .body(payload);
        if !self.token.is_empty() {
            request = request.bearer_auth(&self.token);
        }
        let response = request.send().await.context("sandbrowser request failed")?;
        let status = response.status();
        let text = response
            .text()
            .await
            .context("sandbrowser response body failed")?;
        let envelope: SolveEnvelope = serde_json::from_str(&text)
            .with_context(|| format!("sandbrowser returned HTTP {status} without JSON"))?;
        ensure!(
            envelope.code == 0,
            "sandbrowser solve failed: {}",
            envelope
                .message
                .filter(|message| !message.is_empty())
                .unwrap_or_else(|| "unknown error".into())
        );
        let data = envelope
            .data
            .context("sandbrowser solve returned no data")?;
        ensure!(
            !data.user_agent.is_empty(),
            "sandbrowser solve returned no User-Agent"
        );
        if let Some(status) = data.status {
            ensure!(
                (200..300).contains(&status),
                "sandbrowser solved with HTTP {status}"
            );
        }
        let credentials = Credentials {
            host,
            user_agent: data.user_agent,
            cookies: data.cookies,
        };
        self.cache
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .insert(credentials.host.clone(), credentials.clone());
        Ok(credentials)
    }

    /// Cookie header and User-Agent to replay for this URL, when cached credentials
    /// cover its host and at least one non-expired cookie matches the path.
    pub fn headers_for(&self, url: &Url) -> Option<(String, String)> {
        let host = url.host_str()?;
        let cache = self
            .cache
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let credentials = cache.get(host)?;
        let header = cookie_header(&credentials.cookies, url)?;
        Some((header, credentials.user_agent.clone()))
    }

    /// Cache credentials that were solved elsewhere (for example by a script's
    /// `browser_solve` op) so later `fetch` calls for the same host replay them
    /// and skip the challenge. Incomplete solutions (no URL, User-Agent, or
    /// cookies) are ignored.
    pub fn remember_from_solution(&self, solution: &serde_json::Value) {
        let Some(url) = solution.get("url").and_then(|value| value.as_str()) else {
            return;
        };
        let Ok(parsed) = Url::parse(url) else {
            return;
        };
        let Some(host) = parsed.host_str() else {
            return;
        };
        let user_agent = solution
            .get("user_agent")
            .and_then(|value| value.as_str())
            .unwrap_or_default();
        let cookies: Vec<ClearanceCookie> = solution
            .get("cookies")
            .and_then(|value| serde_json::from_value(value.clone()).ok())
            .unwrap_or_default();
        if user_agent.is_empty() || cookies.is_empty() {
            return;
        }
        let credentials = Credentials {
            host: host.to_string(),
            user_agent: user_agent.to_string(),
            cookies,
        };
        self.cache
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .insert(credentials.host.clone(), credentials);
    }

    #[cfg(test)]
    pub fn seed(&self, url: &Url, credentials: Credentials) {
        let host = url
            .host_str()
            .expect("seed URL must have a host")
            .to_string();
        self.cache.lock().unwrap().insert(
            host.clone(),
            Credentials {
                host,
                ..credentials
            },
        );
    }
}

/// Cookies read from a JSON file (for example an export from a browser) and
/// replayed for every matching host. Unlike [`ClearanceStore`] this is static,
/// not tied to a solve, and may span multiple domains.
pub struct CookieJar {
    cookies: Vec<ClearanceCookie>,
    user_agent: Option<String>,
}

#[derive(Deserialize)]
struct CookieFile {
    #[serde(default)]
    cookies: Vec<ClearanceCookie>,
    #[serde(default)]
    headers: BTreeMap<String, String>,
}

impl CookieJar {
    pub fn load(path: &Path) -> Result<Self> {
        let raw = std::fs::read_to_string(path)
            .with_context(|| format!("could not read cookie file {}", path.display()))?;
        Self::parse(&raw).with_context(|| format!("invalid cookie file {}", path.display()))
    }

    fn parse(raw: &str) -> Result<Self> {
        let mut file: CookieFile = serde_json::from_str(raw).context("cookie file is not JSON")?;
        let user_agent = file
            .headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("user-agent"))
            .map(|(_, value)| value.trim().to_string())
            .filter(|value| !value.is_empty());
        // Only the structured `cookies` array carries per-cookie domains, so it is
        // required for host matching; a lone `headers.Cookie` string cannot be scoped.
        file.cookies
            .retain(|cookie| !cookie.name.is_empty() && !cookie.value.is_empty());
        ensure!(
            !file.cookies.is_empty(),
            "cookie file must contain a non-empty cookies array"
        );
        Ok(Self {
            cookies: file.cookies,
            user_agent,
        })
    }

    /// Cookie header to replay for this URL, when at least one non-expired cookie
    /// matches its host and path.
    pub fn cookies_for(&self, url: &Url) -> Option<String> {
        cookie_header(&self.cookies, url)
    }

    /// Cookie header and the configured User-Agent (if any) for this URL. The
    /// User-Agent matters because some clearance cookies (cf_clearance) are bound
    /// to it.
    pub fn headers_for(&self, url: &Url) -> Option<(String, Option<&str>)> {
        self.cookies_for(url)
            .map(|header| (header, self.user_agent.as_deref()))
    }
}

fn cookie_header(cookies: &[ClearanceCookie], url: &Url) -> Option<String> {
    let host = url.host_str()?;
    let path = if url.path().is_empty() {
        "/"
    } else {
        url.path()
    };
    let now = unix_now();
    let matched: Vec<String> = cookies
        .iter()
        .filter_map(|cookie| {
            if cookie.name.is_empty() || cookie.value.is_empty() {
                return None;
            }
            let domain = if cookie.domain.is_empty() {
                host
            } else {
                cookie.domain.trim_start_matches('.')
            };
            if !(host == domain || host.ends_with(&format!(".{domain}"))) {
                return None;
            }
            let cookie_path = if cookie.path.is_empty() {
                "/"
            } else {
                cookie.path.as_str()
            };
            if !path_matches(path, cookie_path) {
                return None;
            }
            if cookie.expires > 0.0 && cookie.expires as u64 <= now {
                return None;
            }
            Some(format!("{}={}", cookie.name, cookie.value))
        })
        .collect();
    (!matched.is_empty()).then(|| matched.join("; "))
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn path_matches(request: &str, cookie: &str) -> bool {
    if cookie == "/" {
        return true;
    }
    request == cookie
        || (request.starts_with(cookie) && request.as_bytes().get(cookie.len()) == Some(&b'/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> ClearanceStore {
        ClearanceStore::new("http://127.0.0.1:8000/", "", "sandbox-1").unwrap()
    }

    fn credentials(cookies: Vec<ClearanceCookie>) -> Credentials {
        Credentials {
            host: String::new(),
            user_agent: "Browser/9.0".into(),
            cookies,
        }
    }

    fn cookie(name: &str, value: &str, domain: &str, path: &str, expires: f64) -> ClearanceCookie {
        ClearanceCookie {
            name: name.into(),
            value: value.into(),
            domain: domain.into(),
            path: path.into(),
            secure: true,
            expires,
        }
    }

    #[test]
    fn replays_matching_cookies_and_user_agent() {
        let store = store();
        let url = Url::parse("https://www.javlibrary.com/cn/?v=abc").unwrap();
        store.seed(
            &url,
            credentials(vec![
                cookie("cf_clearance", "token", ".javlibrary.com", "/", 0.0),
                cookie("sample", "1", "", "/cn/", 0.0),
                cookie("elsewhere", "x", "evil.example", "/", 0.0),
                cookie("wrong-path", "y", ".javlibrary.com", "/en/", 0.0),
                cookie("stale", "z", ".javlibrary.com", "/", 1.0),
            ]),
        );
        let (header, user_agent) = store.headers_for(&url).unwrap();
        assert_eq!(header, "cf_clearance=token; sample=1");
        assert_eq!(user_agent, "Browser/9.0");
    }

    #[test]
    fn ignores_other_hosts_and_fully_expired_entries() {
        let store = store();
        let solved = Url::parse("https://www.javlibrary.com/cn/").unwrap();
        store.seed(
            &solved,
            credentials(vec![cookie("stale", "z", ".javlibrary.com", "/", 1.0)]),
        );
        assert!(
            store
                .headers_for(&Url::parse("https://www.javlibrary.com/cn/").unwrap())
                .is_none()
        );
        assert!(
            store
                .headers_for(&Url::parse("https://other.example/").unwrap())
                .is_none()
        );
    }

    #[test]
    fn remembers_solved_credentials_from_a_script_solution() {
        let store = store();
        // Nameless entries are ignored, so only cf_clearance is replayed.
        store.remember_from_solution(&serde_json::json!({
            "url": "https://www.javlibrary.com/cn/javlijqo4e.html",
            "user_agent": "Browser/9.0",
            "cookies": [
                {"name": "cf_clearance", "value": "token", "domain": ".javlibrary.com", "path": "/", "expires": 0.0},
                {"name": "", "value": "skip"}
            ]
        }));
        let (header, user_agent) = store
            .headers_for(&Url::parse("https://www.javlibrary.com/cn/vl_searchbyid.php").unwrap())
            .unwrap();
        assert_eq!(header, "cf_clearance=token");
        assert_eq!(user_agent, "Browser/9.0");
    }

    #[test]
    fn remembers_only_complete_solutions() {
        let store = store();
        store.remember_from_solution(&serde_json::json!({
            "url": "https://www.javlibrary.com/",
            "user_agent": "",
            "cookies": []
        }));
        assert!(
            store
                .headers_for(&Url::parse("https://www.javlibrary.com/").unwrap())
                .is_none()
        );
    }

    #[test]
    fn rejects_invalid_sandbox_ids() {
        assert!(ClearanceStore::new("http://127.0.0.1:8000", "", "bad id").is_err());
        assert!(ClearanceStore::new("ftp://x", "", "sandbox").is_err());
    }

    fn jar() -> CookieJar {
        CookieJar::parse(
            r#"{
                "url": "https://www.javlibrary.com/cn/",
                "cookies": [
                    {"name":"dm","value":"javlibrary","domain":".javlibrary.com","path":"/","expires":0,"httpOnly":false,"secure":false,"sameSite":"Lax"},
                    {"name":"timezone","value":"0","domain":"www.javlibrary.com","path":"/","expires":0},
                    {"name":"cf_clearance","value":"token","domain":".javlibrary.com","path":"/","expires":0,"httpOnly":true,"secure":true,"sameSite":"None"},
                    {"name":"elsewhere","value":"x","domain":"evil.example","path":"/","expires":0},
                    {"name":"wrong-path","value":"y","domain":".javlibrary.com","path":"/en/","expires":0},
                    {"name":"stale","value":"z","domain":".javlibrary.com","path":"/","expires":1}
                ],
                "headers": {"User-Agent":"Browser/9.0"}
            }"#,
        )
        .unwrap()
    }

    #[test]
    fn file_jar_matches_domain_path_and_user_agent() {
        let jar = jar();
        let (header, user_agent) = jar
            .headers_for(&Url::parse("https://www.javlibrary.com/cn/vl_searchbyid.php").unwrap())
            .unwrap();
        assert_eq!(header, "dm=javlibrary; timezone=0; cf_clearance=token");
        assert_eq!(user_agent, Some("Browser/9.0"));
        // A sibling host still matches the `.javlibrary.com` scoped cookies but not
        // the `www.javlibrary.com`-bound one.
        assert_eq!(
            jar.cookies_for(&Url::parse("https://en.javlibrary.com/cn/").unwrap())
                .unwrap(),
            "dm=javlibrary; cf_clearance=token"
        );
        assert!(
            jar.cookies_for(&Url::parse("https://other.example/").unwrap())
                .is_none()
        );
    }

    #[test]
    fn file_jar_rejects_empty_and_malformed_files() {
        assert!(CookieJar::parse("{}").is_err());
        assert!(CookieJar::parse(r#"{"cookies":[]}"#).is_err());
        assert!(CookieJar::parse("not json").is_err());
        assert!(
            CookieJar::parse(r#"{"cookies":[{"name":"","value":"x","domain":".a.com"}]}"#).is_err()
        );
    }
}
