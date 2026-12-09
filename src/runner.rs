use crate::{
    browser::{BrowserSettings, BrowserState},
    clearance::{ClearanceStore, CookieJar},
    registry::{Manifest, Script},
};
use anyhow::{Context as _, Result, bail, ensure};
use reqwest::{
    Url,
    blocking::Client,
    dns::{Addrs, Name, Resolve, Resolving},
};
use rquickjs::{
    CatchResultExt, Context, Function, Module, Runtime,
    function::Func,
    loader::{BuiltinLoader, BuiltinResolver},
    promise::MaybePromise,
};
use scraper::{Html, Selector};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::Read,
    net::{IpAddr, SocketAddr},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const CORE: &str = include_str!("runtime/core.js");
const CONFIG: &str = include_str!("runtime/config.js");
const MAX_RESPONSE_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Default)]
pub struct RunServices {
    pub clearance: Option<Arc<ClearanceStore>>,
    pub cookies: Option<Arc<CookieJar>>,
    pub browser: Option<Arc<BrowserSettings>>,
    pub outer_browser: Option<Arc<crate::outer_browser::OuterBrowser>>,
    pub sql: Option<Arc<crate::sql::SqlSettings>>,
}

/// Maps a declared capability to its module export name.
pub fn handler_export(resource: &str, operation: &str) -> String {
    match (resource, operation) {
        ("media", "search") => "search".into(),
        ("media", "details") => "details".into(),
        ("media", "url") => "url".into(),
        ("media", "fragment") => "fragment".into(),
        _ => format!("{resource}_{operation}"),
    }
}

fn parse_operation(operation: &str) -> Result<(String, String)> {
    let (resource, operation) = match operation {
        "search" => ("media", "search"),
        "details" => ("media", "details"),
        _ => operation
            .split_once('.')
            .context("operation must be search or resource.operation")?,
    };
    Ok((resource.to_string(), operation.to_string()))
}

pub fn public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, _, _] = ip.octets();
            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_multicast()
                || ip.is_broadcast()
                || ip.is_documentation()
                || a == 0
                || a >= 240
                || a == 100 && (64..=127).contains(&b)
                || a == 198 && (b == 18 || b == 19)
                || a == 192 && b == 0)
        }
        IpAddr::V6(ip) => {
            let segments = ip.segments();
            // Accept globally routed unicast only; exclude mapped and transition addresses.
            (segments[0] & 0xe000) == 0x2000
                && segments[0] != 0x2002
                && !(segments[0] == 0x2001 && segments[1] < 0x200)
                && !(segments[0] == 0x2001 && segments[1] == 0xdb8)
        }
    }
}

struct PublicDns {
    doh: reqwest::Client,
}

impl PublicDns {
    fn new() -> Result<Self> {
        let doh = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(3))
            .build()?;
        Ok(Self { doh })
    }
}

/// Resolve `host` through Cloudflare DoH (1.1.1.1). The system resolver on some
/// networks returns poisoned records for upstream hosts (e.g. javdb.com), so DoH
/// is authoritative; the caller falls back to the system resolver only on failure.
async fn resolve_via_doh(doh: &reqwest::Client, host: &str) -> Result<Vec<SocketAddr>> {
    for qtype in ["A", "AAAA"] {
        let url = format!("https://1.1.1.1/dns-query?name={host}&type={qtype}");
        let body = doh
            .get(&url)
            .header("accept", "application/dns-json")
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;
        let json: Value = serde_json::from_str(&body)?;
        if json.get("Status").and_then(Value::as_u64) != Some(0) {
            continue;
        }
        let addresses: Vec<SocketAddr> = json
            .get("Answer")
            .and_then(Value::as_array)
            .map(|answers| {
                answers
                    .iter()
                    .filter_map(|answer| answer.get("data").and_then(Value::as_str))
                    .filter_map(|data| data.parse::<IpAddr>().ok())
                    .map(|ip| SocketAddr::new(ip, 0))
                    .collect()
            })
            .unwrap_or_default();
        if !addresses.is_empty() {
            return Ok(addresses);
        }
    }
    Ok(Vec::new())
}

impl Resolve for PublicDns {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_owned();
        let doh = self.doh.clone();
        Box::pin(async move {
            let addresses = match resolve_via_doh(&doh, &host).await {
                Ok(addresses) if !addresses.is_empty() => addresses,
                _ => tokio::time::timeout(
                    Duration::from_secs(3),
                    tokio::net::lookup_host((host.as_str(), 0)),
                )
                .await??
                .collect(),
            };
            if addresses.is_empty() || addresses.iter().any(|address| !public_ip(address.ip())) {
                return Err(
                    std::io::Error::other("upstream DNS resolved to a non-public address").into(),
                );
            }
            Ok(Box::new(addresses.into_iter()) as Addrs)
        })
    }
}

#[derive(Default, Deserialize)]
struct FetchOptions {
    #[serde(default)]
    method: Option<String>,
    #[serde(default)]
    headers: BTreeMap<String, String>,
    body: Option<String>,
    timeout_ms: Option<u64>,
    #[serde(default)]
    allow_not_found: bool,
}

pub(crate) fn host_allowed(host: &str, domain: &str) -> bool {
    if let Some(suffix) = domain.strip_prefix("*.") {
        host.len() > suffix.len() + 1 && host.ends_with(&format!(".{suffix}"))
    } else {
        host == domain
    }
}

pub(crate) fn checked_url(target: &str, domains: &[String]) -> Result<Url> {
    let url = Url::parse(target)?;
    ensure!(
        url.scheme() == "https"
            && url.port_or_known_default() == Some(443)
            && url.username().is_empty()
            && url.password().is_none(),
        "only HTTPS on port 443 without credentials is allowed"
    );
    ensure!(
        url.host_str()
            .is_some_and(|host| domains.iter().any(|domain| host_allowed(host, domain))),
        "upstream hostname is not declared in manifest.domains"
    );
    Ok(url)
}

fn fetch(
    client: &Client,
    target: &str,
    options: &str,
    domains: &[String],
    deadline: Instant,
    clearance: Option<&ClearanceStore>,
    cookies: Option<&CookieJar>,
) -> Result<Value> {
    let mut options: FetchOptions = serde_json::from_str(options)?;
    let mut url = checked_url(target, domains)?;
    // Replay browser-solved Cloudflare credentials for this host, unless the script
    // already set its own Cookie / User-Agent header.
    if let Some(store) = clearance
        && let Some((cookie, user_agent)) = store.headers_for(&url)
    {
        if !options
            .headers
            .keys()
            .any(|name| name.eq_ignore_ascii_case("cookie"))
        {
            options.headers.insert("Cookie".into(), cookie);
        }
        if !options
            .headers
            .keys()
            .any(|name| name.eq_ignore_ascii_case("user-agent"))
        {
            options.headers.insert("User-Agent".into(), user_agent);
        }
    }
    // Fall back to the static cookie file for matching hosts. The configured
    // User-Agent is replayed too because cf_clearance is bound to it.
    if let Some(jar) = cookies
        && let Some((cookie, user_agent)) = jar.headers_for(&url)
    {
        if !options
            .headers
            .keys()
            .any(|name| name.eq_ignore_ascii_case("cookie"))
        {
            options.headers.insert("Cookie".into(), cookie);
        }
        if let Some(user_agent) = user_agent
            && !options
                .headers
                .keys()
                .any(|name| name.eq_ignore_ascii_case("user-agent"))
        {
            options
                .headers
                .insert("User-Agent".into(), user_agent.to_string());
        }
    }
    #[cfg(test)]
    if let Some(response) = tests::mock_fetch(target, &options) {
        return response;
    }
    let method = options.method.as_deref().unwrap_or("GET");
    ensure!(
        ["GET", "POST", "HEAD"].contains(&method),
        "unsupported HTTP method"
    );
    ensure!(
        options
            .body
            .as_ref()
            .is_none_or(|body| body.len() <= 512 * 1024),
        "request body too large"
    );
    for hop in 0..=5 {
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .context("script timed out")?;
        let timeout = remaining.min(Duration::from_millis(
            options.timeout_ms.unwrap_or(10000).clamp(1, 30000),
        ));
        let mut request = client
            .request(method.parse()?, url.clone())
            .timeout(timeout);
        for (name, value) in &options.headers {
            ensure!(
                ![
                    "host",
                    "connection",
                    "content-length",
                    "transfer-encoding",
                    "proxy-authorization"
                ]
                .contains(&name.to_ascii_lowercase().as_str()),
                "forbidden request header"
            );
            request = request.header(name, value);
        }
        if let Some(body) = &options.body {
            request = request.body(body.clone());
        }
        let response = request
            .send()
            .map_err(reqwest::Error::without_url)
            .context("upstream request failed")?;
        if response.status().is_redirection() {
            ensure!(
                method == "GET" || method == "HEAD",
                "POST redirects are not supported"
            );
            ensure!(hop < 5, "too many redirects");
            let location = response
                .headers()
                .get("location")
                .context("redirect has no location")?;
            let next = url.join(
                std::str::from_utf8(location.as_bytes())
                    .context("redirect location is not UTF-8")?,
            )?;
            ensure!(
                next.origin() == url.origin(),
                "cross-origin redirects are not allowed"
            );
            url = checked_url(next.as_str(), domains)?;
            continue;
        }
        let status = response.status().as_u16();
        // `allow_not_found` tolerates 404 (missing page) and 402 (Payment Required,
        // which some APIs like BellesaPlus use while still returning the payload).
        ensure!(
            response.status().is_success()
                || (options.allow_not_found && (status == 404 || status == 402)),
            "upstream returned HTTP {}",
            response.status().as_u16()
        );
        let headers: Vec<_> = response
            .headers()
            .iter()
            .map(|(name, value)| {
                (
                    name.as_str().to_string(),
                    value.to_str().unwrap_or_default().to_string(),
                )
            })
            .collect();
        let mut bytes = Vec::new();
        response
            .take(MAX_RESPONSE_BYTES + 1)
            .read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() as u64 <= MAX_RESPONSE_BYTES,
            "upstream response exceeds 8 MiB"
        );
        let text = String::from_utf8(bytes).context("upstream response is not UTF-8")?;
        return Ok(json!({ "text": text, "headers": headers, "status": status }));
    }
    unreachable!()
}

fn select(html: &str, selector: &str) -> Result<Value> {
    let selector =
        Selector::parse(selector).map_err(|_| anyhow::anyhow!("invalid CSS selector"))?;
    let document = Html::parse_fragment(html);
    let nodes: Vec<_> = document
        .select(&selector)
        .take(10001)
        .map(|node| {
            json!({
                "html": node.html(), "text": node.text().collect::<String>(),
                "attrs": node.value().attrs().collect::<BTreeMap<_,_>>()
            })
        })
        .collect();
    ensure!(nodes.len() <= 10000, "too many selected nodes");
    Ok(json!(nodes))
}

fn envelope(result: Result<Value>) -> String {
    match result {
        Ok(data) => json!({"data":data}).to_string(),
        Err(error) => json!({"error":format!("{error:#}")}).to_string(),
    }
}

fn execute(
    source: &str,
    timeout: Duration,
    invocation: Option<(&Manifest, &str, Value)>,
    services: RunServices,
) -> Result<Value> {
    let RunServices {
        clearance,
        cookies,
        browser,
        outer_browser,
        sql,
    } = services;
    let deadline = Instant::now() + timeout;
    let browser_handle: Arc<Mutex<Option<BrowserState>>> = Arc::new(Mutex::new(None));
    let runtime = Runtime::new()?;
    runtime.set_memory_limit(64 * 1024 * 1024);
    runtime.set_max_stack_size(512 * 1024);
    runtime.set_interrupt_handler(Some(Box::new(move || Instant::now() >= deadline)));
    runtime.set_loader(
        BuiltinResolver::default().with_module("@media/core"),
        BuiltinLoader::default().with_module("@media/core", CORE),
    );
    let context = Context::full(&runtime)?;
    let result = context.with(|ctx| -> Result<Value> {
        let configuration = Module::declare(ctx.clone(), "configuration.js", CONFIG)?;
        let (configuration, ready) = configuration.eval()?;
        ready
            .finish::<()>()
            .catch(&ctx)
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        ctx.globals().set(
            "__select",
            Func::from(|html: String, selector: String| envelope(select(&html, &selector))),
        )?;
        ctx.globals().set(
            "__xpath",
            Func::from(|html: String, expression: String, variables: String| {
                envelope((|| {
                    let variables: BTreeMap<String, String> = if variables.trim().is_empty() {
                        BTreeMap::new()
                    } else {
                        serde_json::from_str(&variables)
                            .context("XPath variables must be a string map")?
                    };
                    crate::xpath::evaluate(&html, &expression, &variables)
                })())
            }),
        )?;
        ctx.globals().set(
            "__url",
            Func::from(|value: String, base: String| {
                envelope((|| {
                    let url = if base.is_empty() {
                        Url::parse(&value)?
                    } else {
                        Url::parse(&base)?.join(&value)?
                    };
                    ensure!(
                        ["https", "http"].contains(&url.scheme()),
                        "invalid URL scheme"
                    );
                    Ok(json!(url.as_str()))
                })())
            }),
        )?;
        // Module initialization cannot make network requests, including during installation.
        let module = Module::declare(ctx.clone(), "provider.js", source)
            .catch(&ctx)
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let (module, promise) = module
            .eval()
            .catch(&ctx)
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        promise
            .finish::<()>()
            .catch(&ctx)
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let manifest_object: rquickjs::Object = module
            .get("manifest")
            .catch(&ctx)
            .map_err(|e| anyhow::anyhow!("manifest: {e}"))?;
        let manifest_value: Value = serde_json::from_str(
            &ctx.json_stringify(manifest_object)
                .catch(&ctx)
                .map_err(|e| anyhow::anyhow!("manifest: {e}"))?
                .context("manifest must be an object")?
                .to_string()?,
        )
        .context("invalid manifest")?;
        let declared: Manifest =
            serde_json::from_value(manifest_value.clone()).context("invalid manifest")?;
        for (resource, operations) in declared.resolved_capabilities() {
            for operation in operations {
                let name = handler_export(&resource, &operation);
                module
                    .get::<_, Function>(name.as_str())
                    .catch(&ctx)
                    .map_err(|e| anyhow::anyhow!("export {name}: {e}"))?;
            }
        }
        let namespace = module.namespace()?;
        let schema: rquickjs::Value = if namespace.contains_key("config_schema")? {
            module.get("config_schema")?
        } else {
            rquickjs::Value::new_undefined(ctx.clone())
        };
        let validate: Function = configuration.get("validate_config_schema")?;
        validate
            .call::<_, ()>((schema.clone(),))
            .catch(&ctx)
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let output = if let Some((manifest, operation, input)) = invocation {
            let domains = manifest.domains.clone();
            let client = Client::builder()
                .no_proxy()
                .dns_resolver(Arc::new(PublicDns::new()?))
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(Duration::from_secs(10))
                .user_agent("Mozilla/5.0 MediaProfileAPI/0.1")
                .build()?;
            let requests = std::cell::Cell::new(0);
            let fetch_clearance = clearance.clone();
            let fetch_cookies = cookies.clone();
            ctx.globals().set(
                "__fetch",
                Func::from(move |url: String, options: String| {
                    requests.set(requests.get() + 1);
                    envelope(if requests.get() > 128 {
                        Err(anyhow::anyhow!("script exceeded 128 upstream requests"))
                    } else {
                        fetch(
                            &client,
                            &url,
                            &options,
                            &domains,
                            deadline,
                            fetch_clearance.as_deref(),
                            fetch_cookies.as_deref(),
                        )
                    })
                }),
            )?;
            // Let scripts read the domain-matched cookie header explicitly. The URL
            // must be an HTTPS:443 host the source declares, so a script cannot read
            // cookies for sites it is not allowed to fetch.
            let cookie_domains = manifest.domains.clone();
            let cookie_jar = cookies.clone();
            ctx.globals().set(
                "__cookies",
                Func::from(move |target: String| {
                    envelope((|| {
                        let url = checked_url(&target, &cookie_domains)?;
                        Ok(json!(
                            cookie_jar.as_ref().and_then(|jar| jar.cookies_for(&url))
                        ))
                    })())
                }),
            )?;
            let wasm_calls = std::cell::Cell::new(0u32);
            ctx.globals().set(
                "__wasm",
                Func::from(move |module: String, stdin: String, options: String| {
                    wasm_calls.set(wasm_calls.get() + 1);
                    envelope(if wasm_calls.get() > 32 {
                        Err(anyhow::anyhow!("script exceeded 32 wasm invocations"))
                    } else {
                        crate::wasm::run(&module, &stdin, &options, deadline)
                    })
                }),
            )?;
            // Read-only SQL bridge. One connection is lazily opened per invocation
            // and reused for every query it makes.
            let sql_calls = std::cell::Cell::new(0u32);
            let sql_settings = sql.clone();
            let sql_client: Arc<Mutex<Option<postgres::Client>>> = Arc::new(Mutex::new(None));
            ctx.globals().set(
                "__sql",
                Func::from(move |query: String, params: String| {
                    sql_calls.set(sql_calls.get() + 1);
                    envelope(if sql_calls.get() > 64 {
                        Err(anyhow::anyhow!("script exceeded 64 SQL queries"))
                    } else {
                        (|| {
                            #[cfg(test)]
                            if let Some(result) = tests::mock_sql(&query, &params) {
                                return result;
                            }
                            let settings = sql_settings.as_ref().context(
                                "SQL bridge is not configured; set SQL_DATABASE_URL",
                            )?;
                            let mut guard = sql_client
                                .lock()
                                .unwrap_or_else(|poison| poison.into_inner());
                            if guard.is_none() {
                                *guard = Some(crate::sql::connect(&settings.url, deadline)?);
                            }
                            crate::sql::query(
                                guard.as_mut().expect("sql client was just initialized"),
                                &query,
                                &params,
                                deadline,
                            )
                        })()
                    })
                }),
            )?;
            // Sandbox HTTP control has its own budget and persistent session.
            let outer_domains = manifest.domains.clone();
            let outer_calls = std::cell::Cell::new(0u32);
            ctx.globals().set(
                "__outer_browser",
                Func::from(move |options: String, operation: String, args: String| {
                    outer_calls.set(outer_calls.get() + 1);
                    envelope((|| {
                        ensure!(outer_calls.get() <= crate::outer_browser::MAX_CALLS,
                            "script exceeded 64 sandbox API operations");
                        outer_browser.as_ref().context(
                            "OuterBrowser is not configured; set SANDBROWSER_URL"
                        )?.call(&options, &operation, &args, &outer_domains, deadline)
                    })())
                }),
            )?;
            // High-level browser helpers and raw CDP share one budget and one
            // isolated session per execution. Validation precedes test mocks.
            let browser_calls = std::rc::Rc::new(std::cell::Cell::new(0u32));
            let browser_domains = manifest.domains.clone();
            let browser_handle_ref = browser_handle.clone();
            let browser_settings = browser.clone();
            let operation_domains = browser_domains.clone();
            let operation_calls = browser_calls.clone();
            let operation_clearance = clearance.clone();
            ctx.globals().set(
                "__browser",
                Func::from(move |operation: String, args: String| {
                    operation_calls.set(operation_calls.get() + 1);
                    envelope(if operation_calls.get() > crate::browser::MAX_BROWSER_CALLS {
                        Err(anyhow::anyhow!("script exceeded 64 browser operations"))
                    } else {
                        crate::browser::validate_operation(
                            &operation,
                            &args,
                            &operation_domains,
                        )
                        .and_then(|()| {
                            #[cfg(test)]
                            if let Some(result) = tests::mock_browser(&operation, &args) {
                                return result;
                            }
                            let mut state = browser_handle_ref
                                .lock()
                                .unwrap_or_else(|poison| poison.into_inner());
                            if state.is_none() {
                                let settings = browser_settings.as_ref().context(
                                    "browser is not configured; set SANDBROWSER_URL/SANDBROWSER_SANDBOX or CDP_URL",
                                )?;
                                *state = Some(BrowserState::new(settings.clone(), deadline));
                            }
                            let outcome = state
                                .as_mut()
                                .expect("browser state was just initialized")
                                .dispatch(&operation, &args);
                            // Persist a solved challenge so later `fetch` calls reuse
                            // the cached cf_clearance instead of paying for another solve.
                            if operation == "solve"
                                && let Ok(value) = &outcome
                                && let Some(store) = &operation_clearance
                            {
                                store.remember_from_solution(value);
                            }
                            outcome
                        })
                    })
                }),
            )?;
            let raw_domains = browser_domains.clone();
            let raw_handle = browser_handle.clone();
            let raw_settings = browser.clone();
            let raw_calls = browser_calls.clone();
            ctx.globals().set(
                "__cdp",
                Func::from(move |method: String, params: String, session: String| {
                    raw_calls.set(raw_calls.get() + 1);
                    envelope(if raw_calls.get() > crate::browser::MAX_BROWSER_CALLS {
                        Err(anyhow::anyhow!("script exceeded 64 browser operations"))
                    } else {
                        crate::browser::validate_cdp(&method, &params, &raw_domains).and_then(
                            |()| {
                                #[cfg(test)]
                                if let Some(result) = tests::mock_cdp(&method, &params, &session) {
                                    return result;
                                }
                                let mut state = raw_handle
                                    .lock()
                                    .unwrap_or_else(|poison| poison.into_inner());
                                if state.is_none() {
                                    let settings = raw_settings.as_ref().context(
                                        "browser is not configured; set SANDBROWSER_URL/SANDBROWSER_SANDBOX or CDP_URL",
                                    )?;
                                    *state = Some(BrowserState::new(settings.clone(), deadline));
                                }
                                state
                                    .as_mut()
                                    .expect("browser state was just initialized")
                                    .raw(&method, &params, &session)
                            },
                        )
                    })
                }),
            )?;
            let input = ctx
                .json_parse(input.to_string())
                .catch(&ctx)
                .map_err(|e| anyhow::anyhow!("{e}"))?
                .into_object()
                .context("script input must be an object")?;
            let configured: Function = configuration.get("script_config_value")?;
            let supplied: rquickjs::Value = input.get("config")?;
            let config: rquickjs::Value = configured
                .call((schema, supplied))
                .catch(&ctx)
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            input.set("config", config)?;
            let (resource, action) = parse_operation(operation)?;
            ensure!(
                manifest.supports(&resource, &action),
                "unsupported operation: {operation} is not declared by source {}",
                manifest.id
            );
            let handler: Function = module.get(handler_export(&resource, &action).as_str())?;
            let result: MaybePromise = handler
                .call((input,))
                .catch(&ctx)
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            result
                .finish::<rquickjs::Value>()
                .catch(&ctx)
                .map_err(|e| anyhow::anyhow!("{e}"))?
        } else {
            let mut metadata = manifest_value;
            metadata["config_schema"] = if schema.is_undefined() {
                Value::Null
            } else {
                serde_json::from_str(
                    &ctx.json_stringify(schema)
                        .catch(&ctx)
                        .map_err(|e| anyhow::anyhow!("config_schema: {e}"))?
                        .context("config_schema must be JSON")?
                        .to_string()?,
                )
                .context("config_schema must be JSON")?
            };
            ctx.json_parse(metadata.to_string())
                .catch(&ctx)
                .map_err(|e| anyhow::anyhow!("manifest: {e}"))?
        };
        ensure!(Instant::now() < deadline, "script timed out");
        let output = ctx
            .json_stringify(output)
            .catch(&ctx)
            .map_err(|e| anyhow::anyhow!("{e}"))?
            .context("script returned undefined")?
            .to_string()?;
        ensure!(
            output.len() <= MAX_RESPONSE_BYTES as usize,
            "script output exceeds 8 MiB"
        );
        serde_json::from_str(&output).context("script result is not JSON")
    });
    if let Some(mut state) = browser_handle
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .take()
    {
        state.finalize();
    }
    if Instant::now() >= deadline {
        bail!("script timed out");
    }
    result
}

pub fn inspect(source: &str, timeout: Duration) -> Result<Manifest> {
    let mut manifest: Manifest =
        serde_json::from_value(execute(source, timeout, None, RunServices::default())?)
            .context("invalid manifest")?;
    // Expose the legacy default explicitly so clients can inspect supported operations.
    if manifest.capabilities.is_none() {
        manifest.capabilities = Some(crate::registry::default_capabilities());
    }
    Ok(manifest)
}

#[cfg(test)]
pub fn run(script: &Script, operation: &str, input: Value, timeout: Duration) -> Result<Value> {
    run_with_context(script, operation, input, timeout, RunServices::default())
}

pub fn run_with_context(
    script: &Script,
    operation: &str,
    input: Value,
    timeout: Duration,
    services: RunServices,
) -> Result<Value> {
    let (resource, action) = parse_operation(operation)?;
    ensure!(
        script.manifest.supports(&resource, &action),
        "unsupported operation: {operation} is not declared by source {}",
        script.manifest.id
    );
    let output = execute(
        &script.source,
        timeout,
        Some((&script.manifest, operation, input)),
        services,
    )?;
    crate::models::normalize_resource(&resource, &action, output, &script.manifest)
}

#[cfg(test)]
mod tests;
