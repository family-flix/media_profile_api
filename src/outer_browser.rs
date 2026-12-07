//! Sandbrowser's HTTP control API. This client uses the existing sandbox page
//! and session, independently of both upstream fetch and the CDP bridge.
use crate::{clearance::validate_sandbox_id, runner::host_allowed};
use anyhow::{Context, Result, bail, ensure};
use reqwest::{Method, Url, blocking::Client};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{io::Read, time::Instant};

const MAX_RESPONSE_BYTES: u64 = 8 * 1024 * 1024;
pub(crate) const MAX_CALLS: u32 = 64;

pub struct OuterBrowser {
    base: Url,
    token: String,
    sandbox: String,
}

#[derive(Default, Deserialize)]
pub(crate) struct Options {
    #[serde(default)]
    hostname: String,
    #[serde(default)]
    sandbox: String,
}

fn base_url(hostname: &str) -> Result<Url> {
    let hostname = hostname.trim();
    ensure!(!hostname.is_empty(), "sandbox API hostname is required");
    let mut url = Url::parse(&if hostname.contains("://") {
        hostname.to_string()
    } else {
        format!("http://{hostname}")
    })
    .context("invalid sandbox API hostname")?;
    ensure!(
        ["http", "https"].contains(&url.scheme())
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none(),
        "sandbox API hostname must be HTTP(S) without credentials, query or fragment"
    );
    url.set_path(&format!("{}/", url.path().trim_end_matches('/')));
    Ok(url)
}

fn validate_navigation(target: &str, domains: &[String], blank: bool) -> Result<()> {
    if blank && target == "about:blank" {
        return Ok(());
    }
    let url = Url::parse(target).context("invalid sandbox navigation URL")?;
    ensure!(
        ["http", "https"].contains(&url.scheme())
            && url.username().is_empty()
            && url.password().is_none(),
        "sandbox navigation requires HTTP(S) without credentials"
    );
    ensure!(
        url.host_str()
            .is_some_and(|host| domains.iter().any(|domain| host_allowed(host, domain))),
        "sandbox navigation hostname is not declared in manifest.domains"
    );
    Ok(())
}

impl OuterBrowser {
    pub fn new(hostname: &str, token: &str, sandbox: &str) -> Result<Self> {
        if !sandbox.trim().is_empty() {
            validate_sandbox_id(sandbox.trim())?;
        }
        Ok(Self {
            base: base_url(hostname)?,
            token: token.trim().to_string(),
            sandbox: sandbox.trim().to_string(),
        })
    }

    pub(crate) fn call(
        &self,
        options: &str,
        operation: &str,
        args: &str,
        domains: &[String],
        deadline: Instant,
    ) -> Result<Value> {
        let options: Options = serde_json::from_str(options)?;
        // The administrator configures the control plane; a script cannot send
        // its management token to another server by overriding the hostname.
        ensure!(
            options.hostname.is_empty() || base_url(&options.hostname)? == self.base,
            "OuterBrowser hostname must match configured SANDBROWSER_URL"
        );
        let mut args: Value = serde_json::from_str(args)?;
        ensure!(args.is_object(), "OuterBrowser arguments must be an object");
        let (method, suffix) = match operation {
            "health" => (Method::GET, None),
            "list_sandboxes" => (Method::GET, None),
            "get_sandbox" => (Method::GET, Some("")),
            "navigate" => (Method::POST, Some("/browser/navigate")),
            "solve" => (Method::POST, Some("/browser/solve")),
            "content" => (Method::POST, Some("/browser/content")),
            "screenshot" => (Method::POST, Some("/browser/screenshot")),
            "actions" => (Method::POST, Some("/browser/actions")),
            "diagnose" => (Method::GET, Some("/browser/diagnose")),
            "cdp_ticket" => (Method::POST, Some("/cdp/apply")),
            _ => bail!("unsupported OuterBrowser operation: {operation}"),
        };
        let path = if let Some(suffix) = suffix {
            let sandbox = if options.sandbox.is_empty() {
                &self.sandbox
            } else {
                &options.sandbox
            };
            ensure!(
                !sandbox.is_empty(),
                "OuterBrowser requires sandbox or SANDBROWSER_SANDBOX; use list_sandboxes() to find an id"
            );
            validate_sandbox_id(sandbox)?;
            format!("sandbox/{sandbox}{suffix}")
        } else if operation == "health" {
            "healthz".into()
        } else {
            "sandbox".into()
        };
        if operation == "navigate" || operation == "solve" {
            if operation == "navigate" {
                if args.get("flaresolverr").is_none() {
                    args["flaresolverr"] = json!(1);
                }
                ensure!(
                    matches!(args["flaresolverr"].as_u64(), Some(0 | 1)),
                    "flaresolverr must be the integer 0 or 1"
                );
            }
            let solving = operation == "solve" || args["flaresolverr"] == 1;
            validate_navigation(
                args["url"].as_str().context("navigation URL is required")?,
                domains,
                !solving,
            )?;
            if solving {
                // Reserve the OpenAPI-required 15 seconds after solver timeout
                // for the control API to return, within the script deadline.
                let available = deadline
                    .saturating_duration_since(Instant::now())
                    .as_millis();
                let budget = available.saturating_sub(15_000).min(180_000) as u64;
                ensure!(
                    budget >= 1000,
                    "sandbox solve needs at least 16 seconds remaining in SCRIPT_TIMEOUT_MS"
                );
                let requested = args
                    .get("max_timeout_ms")
                    .map(|value| value.as_u64().context("max_timeout_ms must be an integer"))
                    .transpose()?
                    .unwrap_or(budget.min(120_000));
                ensure!(
                    (1000..=180_000).contains(&requested),
                    "max_timeout_ms must be 1000..180000"
                );
                ensure!(
                    requested <= budget,
                    "sandbox max_timeout_ms plus 15 seconds exceeds remaining SCRIPT_TIMEOUT_MS"
                );
                args["max_timeout_ms"] = json!(requested);
            }
        }
        let body = args.to_string();
        ensure!(
            body.len() <= 512 * 1024,
            "sandbox request body exceeds 512 KiB"
        );
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .context("script timed out")?;
        let client = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(remaining.min(std::time::Duration::from_secs(5)))
            .timeout(remaining)
            .build()?;
        let mut request = client.request(method.clone(), self.base.join(&path)?);
        if operation != "health" && !self.token.is_empty() {
            request = request.bearer_auth(&self.token);
        }
        if method == Method::POST {
            request = request
                .header("Content-Type", "application/json")
                .body(body);
        }
        let response = request
            .send()
            .map_err(reqwest::Error::without_url)
            .context("sandbox API request failed")?;
        let status = response.status();
        let mut body = Vec::new();
        response
            .take(MAX_RESPONSE_BYTES + 1)
            .read_to_end(&mut body)?;
        ensure!(
            body.len() as u64 <= MAX_RESPONSE_BYTES,
            "sandbox API response exceeds 8 MiB"
        );
        ensure!(
            status.is_success(),
            "sandbox API {operation} failed: HTTP {status}"
        );
        let value: Value =
            serde_json::from_slice(&body).context("sandbox API did not return valid JSON")?;
        if operation == "health" {
            ensure!(value["status"] == "ok", "sandbox API is not healthy");
            return Ok(value);
        }
        ensure!(
            value["code"].as_i64() == Some(0),
            "sandbox API {operation} failed: {}",
            value["message"]
                .as_str()
                .unwrap_or("invalid response envelope")
        );
        if operation == "list_sandboxes" && value.get("data").is_none() {
            return Ok(json!([]));
        }
        let data = value
            .get("data")
            .filter(|data| !data.is_null())
            .context("sandbox API response has no data")?;
        if operation == "actions" {
            ensure!(
                data["ok"] == true,
                "sandbox browser actions failed: {}",
                data["errors"]
            );
        }
        Ok(data.clone())
    }
}
