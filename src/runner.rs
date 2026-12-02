use crate::registry::{Manifest, Script};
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
    net::IpAddr,
    sync::Arc,
    time::{Duration, Instant},
};

const CORE: &str = include_str!("runtime/core.js");
const CONFIG: &str = include_str!("runtime/config.js");
const MAX_RESPONSE_BYTES: u64 = 8 * 1024 * 1024;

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

struct PublicDns;
impl Resolve for PublicDns {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let addresses: Vec<_> = tokio::time::timeout(
                Duration::from_secs(3),
                tokio::net::lookup_host((name.as_str(), 0)),
            )
            .await??
            .collect();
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

fn checked_url(target: &str, domains: &[String]) -> Result<Url> {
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
            .is_some_and(|host| domains.iter().any(|domain| host == domain)),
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
) -> Result<Value> {
    let options: FetchOptions = serde_json::from_str(options)?;
    let mut url = checked_url(target, domains)?;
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
        ensure!(
            response.status().is_success() || (options.allow_not_found && status == 404),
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
) -> Result<Value> {
    let deadline = Instant::now() + timeout;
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
        for name in ["search", "details"] {
            module
                .get::<_, Function>(name)
                .catch(&ctx)
                .map_err(|e| anyhow::anyhow!("export {name}: {e}"))?;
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
                .dns_resolver(Arc::new(PublicDns))
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(Duration::from_secs(5))
                .user_agent("Mozilla/5.0 MediaProfileAPI/0.1")
                .build()?;
            let requests = std::cell::Cell::new(0);
            ctx.globals().set(
                "__fetch",
                Func::from(move |url: String, options: String| {
                    requests.set(requests.get() + 1);
                    envelope(if requests.get() > 128 {
                        Err(anyhow::anyhow!("script exceeded 128 upstream requests"))
                    } else {
                        fetch(&client, &url, &options, &domains, deadline)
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
            let handler: Function = module.get(operation)?;
            let result: MaybePromise = handler
                .call((input,))
                .catch(&ctx)
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            result
                .finish::<rquickjs::Value>()
                .catch(&ctx)
                .map_err(|e| anyhow::anyhow!("{e}"))?
        } else {
            let manifest: rquickjs::Object = module
                .get("manifest")
                .catch(&ctx)
                .map_err(|e| anyhow::anyhow!("manifest: {e}"))?;
            let metadata = rquickjs::Object::new(ctx.clone())?;
            for property in manifest.props::<String, rquickjs::Value>() {
                let (key, value) = property?;
                metadata.set(key, value)?;
            }
            metadata.set(
                "config_schema",
                if schema.is_undefined() {
                    rquickjs::Value::new_null(ctx.clone())
                } else {
                    schema
                },
            )?;
            metadata.into_value()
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
    if Instant::now() >= deadline {
        bail!("script timed out");
    }
    result
}

pub fn inspect(source: &str, timeout: Duration) -> Result<Manifest> {
    serde_json::from_value(execute(source, timeout, None)?).context("invalid manifest")
}

pub fn run(script: &Script, operation: &str, input: Value, timeout: Duration) -> Result<Value> {
    let output = execute(
        &script.source,
        timeout,
        Some((&script.manifest, operation, input)),
    )?;
    crate::models::normalize(output, operation, &script.manifest)
}

#[cfg(test)]
mod tests;
