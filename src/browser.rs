// Real browser page fetching for scripts that cannot be served by the controlled
// HTTP client (`__fetch`), for example pages that need JavaScript rendering or a
// persistent cookie/session state. Two backends are supported:
//
// * an external `sandbrowser` deployment: a CDP ticket is issued through
//   `POST {base}/sandbox/{sandbox}/cdp/apply`, and the returned WebSocket URL is
//   used directly (the sandbrowser only verifies the ticket, so the Bearer token
//   is sent as well).
// * a direct CDP endpoint (`CDP_URL` / `CDP_TOKEN`, ws or wss).
//
// Every script execution gets its own incognito browser context, so concurrent
// sources never share cookies or localStorage. The context and its target are
// explicitly finalized when the script finishes.
//
// Trust boundary: top-level navigations are validated against `manifest.domains`
// exactly like `__fetch`, but DNS for the browser is resolved by Chrome, not the
// `PublicDns` resolver used for HTTP. Scripts are therefore trusted to only
// navigate to hosts the source declares; the allowlist is a typo guard, not an
// SSRF sandbox for arbitrary script code.

use crate::clearance::validate_sandbox_id;
use crate::runner::checked_url;
use anyhow::{Context, Result, bail, ensure};
use reqwest::Url;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::{self, Read, Write},
    net::{TcpStream, ToSocketAddrs},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tungstenite::{
    Message, WebSocket, client::IntoClientRequest, client_tls_with_config, http::HeaderValue,
    protocol::WebSocketConfig, stream::MaybeTlsStream,
};

pub(crate) const MAX_BROWSER_CALLS: u32 = 64;
const MAX_PROTOCOL_CALLS: u32 = 2000;
const MAX_PAGE_BYTES: usize = 8 * 1024 * 1024;
const MAX_SCREENSHOT_BYTES: usize = 4 * 1024 * 1024;
const MAX_CDP_MESSAGE: usize = 16 * 1024 * 1024;
const READ_TIMEOUT: Duration = Duration::from_secs(30);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const WAIT_POLL: Duration = Duration::from_millis(50);

/// CDP methods a script may never call: they would take the whole browser down
/// for every other concurrent source.
const FORBIDDEN_METHODS: &[&str] = &["Browser.close", "Browser.crash", "Browser.crashGpuProcess"];
/// Methods that target a page session; with no explicit session id they run on
/// the execution's own target.
const PAGE_METHODS: &[&str] = &[
    "Page.",
    "Runtime.",
    "DOM.",
    "Network.",
    "Emulation.",
    "Input.",
];

#[derive(Clone)]
enum Backend {
    Sandbrowser {
        base: String,
        token: String,
        sandbox: String,
    },
    Direct {
        cdp_url: String,
        token: String,
    },
}

/// Where the browser comes from. Built once at startup from environment.
#[derive(Clone)]
pub struct BrowserSettings {
    backend: Backend,
    /// Ticket lifetime for the sandbrowser backend, at least the script timeout.
    ttl_sec: u64,
}

impl BrowserSettings {
    /// Resolve browser settings from the environment. `CDP_URL` takes priority
    /// over the sandbrowser trio; when neither is configured this returns `None`
    /// and browser helpers raise "browser is not configured".
    pub fn settings(
        sandbrowser: Option<(&str, &str, &str)>,
        cdp_url: Option<&str>,
        cdp_token: Option<&str>,
        script_timeout: Duration,
    ) -> Result<Option<Self>> {
        if let Some(cdp_url) = cdp_url.map(str::trim).filter(|url| !url.is_empty()) {
            let parsed = Url::parse(cdp_url).context("CDP_URL must be an absolute URL")?;
            ensure!(
                ["ws", "wss"].contains(&parsed.scheme()),
                "CDP_URL must use ws or wss"
            );
            ensure!(parsed.host_str().is_some(), "CDP_URL must include a host");
            return Ok(Some(Self {
                backend: Backend::Direct {
                    cdp_url: cdp_url.to_string(),
                    token: cdp_token.unwrap_or_default().trim().to_string(),
                },
                ttl_sec: 0,
            }));
        }
        if let Some((base, token, sandbox)) = sandbrowser {
            let base = base.trim();
            let sandbox = sandbox.trim();
            if !base.is_empty() && !sandbox.is_empty() {
                let parsed = Url::parse(base).context("SANDBROWSER_URL must be an absolute URL")?;
                ensure!(
                    ["http", "https"].contains(&parsed.scheme()),
                    "SANDBROWSER_URL must use HTTP or HTTPS"
                );
                validate_sandbox_id(sandbox)?;
                return Ok(Some(Self {
                    backend: Backend::Sandbrowser {
                        base: base.trim_end_matches('/').to_string(),
                        token: token.trim().to_string(),
                        sandbox: sandbox.to_string(),
                    },
                    ttl_sec: script_timeout.as_secs().max(120),
                }));
            }
        }
        Ok(None)
    }

    pub fn backend_name(&self) -> &'static str {
        match self.backend {
            Backend::Sandbrowser { .. } => "sandbrowser",
            Backend::Direct { .. } => "direct",
        }
    }

    /// Ask the sandbrowser to restart its browser process. Direct CDP endpoints
    /// cannot be restarted from here, so this bails for the direct backend.
    pub fn restart(&self, deadline: Instant) -> Result<Value> {
        let Backend::Sandbrowser {
            base,
            token,
            sandbox,
        } = &self.backend
        else {
            bail!("restart is only supported by the sandbrowser backend");
        };
        let endpoint = format!("{base}/sandbox/{sandbox}/browser/restart");
        let timeout = deadline
            .checked_duration_since(Instant::now())
            .context("browser restart timed out")?
            .min(CONNECT_TIMEOUT);
        let client = reqwest::blocking::Client::builder()
            .no_proxy()
            .timeout(timeout)
            .build()?;
        let mut request = client.post(&endpoint);
        if !token.is_empty() {
            request = request.bearer_auth(token);
        }
        let response = request
            .send()
            .context("sandbrowser browser restart request failed")?;
        let status = response.status();
        let text = response
            .text()
            .context("sandbrowser browser restart body failed")?;
        ensure!(
            status.is_success(),
            "sandbrowser browser restart failed: HTTP {status}"
        );
        Ok(serde_json::from_str(&text).unwrap_or_else(|_| json!({})))
    }
}

#[derive(Deserialize)]
struct ApplyEnvelope {
    #[serde(default)]
    code: i64,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    data: Option<ApplyData>,
}

#[derive(Deserialize)]
struct ApplyData {
    #[serde(default)]
    cdp_url: String,
}

#[derive(Clone, Copy)]
struct Limits {
    read: Duration,
    write: Duration,
}

/// A TCP stream whose read/write deadlines are re-applied before every I/O call.
/// tungstenite owns the stream once the WebSocket is built, so a shared handle is
/// the only way to tighten the socket timeout per CDP read.
struct TimeoutStream {
    inner: TcpStream,
    limits: Arc<Mutex<Limits>>,
}

impl TimeoutStream {
    fn read_limit(&self) -> Duration {
        self.limits
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .read
    }

    fn write_limit(&self) -> Duration {
        self.limits
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .write
    }
}

impl Read for TimeoutStream {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.inner.set_read_timeout(Some(self.read_limit()))?;
        self.inner.read(buffer)
    }
}

impl Write for TimeoutStream {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.inner.set_write_timeout(Some(self.write_limit()))?;
        self.inner.write(buffer)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

struct CdpSocket {
    ws: WebSocket<MaybeTlsStream<TimeoutStream>>,
    limits: Arc<Mutex<Limits>>,
}

impl CdpSocket {
    fn set_limits(&self, limit: Duration) {
        let mut limits = self
            .limits
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        limits.read = limit;
        limits.write = limit;
    }

    fn write_text(&mut self, text: String) -> Result<()> {
        self.ws
            .send(Message::Text(text.into()))
            .context("browser CDP write failed")
    }

    fn read_json(&mut self) -> Result<Value> {
        loop {
            let message = self.ws.read().context("browser CDP read failed")?;
            match message {
                Message::Text(text) => {
                    return serde_json::from_str(&text)
                        .context("browser returned invalid CDP JSON");
                }
                Message::Binary(bytes) => {
                    return serde_json::from_slice(&bytes)
                        .context("browser returned invalid CDP JSON");
                }
                Message::Ping(_) | Message::Pong(_) | Message::Frame(_) => continue,
                Message::Close(frame) => {
                    bail!("browser closed the CDP connection {frame:?}");
                }
            }
        }
    }
}

/// One execution's browser session. Connections are lazy; the incognito context
/// and target are only created when a page-level operation runs.
pub struct BrowserState {
    settings: Arc<BrowserSettings>,
    deadline: Instant,
    socket: Option<CdpSocket>,
    next_id: u64,
    protocol_calls: u32,
    browser_context: Option<String>,
    target_id: Option<String>,
    session_id: Option<String>,
    network_enabled: bool,
}

impl BrowserState {
    pub fn new(settings: Arc<BrowserSettings>, deadline: Instant) -> Self {
        Self {
            settings,
            deadline,
            socket: None,
            next_id: 0,
            protocol_calls: 0,
            browser_context: None,
            target_id: None,
            session_id: None,
            network_enabled: false,
        }
    }

    /// Run a high-level operation. `args` is the raw JSON object from the script.
    pub fn dispatch(&mut self, operation: &str, args: &str) -> Result<Value> {
        match operation {
            "open" => {
                let args: NavigateArgs = serde_json::from_str(args)?;
                self.navigate(&args)?;
                self.page_info()
            }
            "source" => {
                let args: NavigateArgs = serde_json::from_str(args)?;
                self.navigate(&args)?;
                let text = self
                    .evaluate("document.documentElement.outerHTML")?
                    .as_str()
                    .context("browser did not return page source")?
                    .to_string();
                ensure!(
                    text.len() <= MAX_PAGE_BYTES,
                    "browser page source exceeds 8 MiB"
                );
                let info = self.page_info()?;
                Ok(json!({
                    "text": text,
                    "url": info.get("url").cloned().unwrap_or(Value::Null),
                    "title": info.get("title").cloned().unwrap_or(Value::Null),
                }))
            }
            "eval" => {
                let args: EvalArgs = serde_json::from_str(args)?;
                self.ensure_target()?;
                self.run_evaluate(&args.expression, args.await_promise)
            }
            "cookies" => {
                let args: CookiesArgs = serde_json::from_str(args)?;
                self.ensure_target()?;
                self.enable_network()?;
                let session = self.session()?;
                let mut params = json!({});
                if let Some(urls) = args.urls {
                    params["urls"] = json!(urls);
                }
                let result = self.send("Network.getCookies", params, Some(&session))?;
                Ok(result.get("cookies").cloned().unwrap_or_else(|| json!([])))
            }
            "set_cookies" => {
                let args: SetCookiesArgs = serde_json::from_str(args)?;
                self.ensure_target()?;
                self.enable_network()?;
                let session = self.session()?;
                let cookies: Vec<Value> = args
                    .cookies
                    .into_iter()
                    .map(|mut cookie| {
                        if let Some(url) = &args.url
                            && cookie.get("url").is_none()
                            && cookie.get("domain").is_none()
                        {
                            cookie["url"] = json!(url);
                        }
                        cookie
                    })
                    .collect();
                self.send(
                    "Network.setCookies",
                    json!({ "cookies": cookies }),
                    Some(&session),
                )?;
                Ok(Value::Null)
            }
            "solve" => {
                let args: NavigateArgs = serde_json::from_str(args)?;
                self.solve(&args.url)
            }
            "screenshot" => {
                let args: ScreenshotArgs = serde_json::from_str(args)?;
                self.ensure_target()?;
                let format = args.format.as_deref().unwrap_or("png");
                ensure!(
                    ["png", "jpeg"].contains(&format),
                    "screenshot format must be png or jpeg"
                );
                let mut params = json!({ "format": format });
                if let Some(quality) = args.quality {
                    params["quality"] = json!(quality.min(100));
                }
                let session = self.session()?;
                let result = self.send("Page.captureScreenshot", params, Some(&session))?;
                let data = result
                    .get("data")
                    .and_then(Value::as_str)
                    .context("browser did not return a screenshot")?;
                ensure!(
                    data.len() <= MAX_SCREENSHOT_BYTES,
                    "screenshot exceeds 4 MiB"
                );
                Ok(json!({ "data": data, "format": format }))
            }
            _ => bail!("unsupported browser operation: {operation}"),
        }
    }

    /// Run a raw CDP method. Page-level methods without an explicit session use
    /// this execution's own target.
    pub fn raw(&mut self, method: &str, params: &str, session_id: &str) -> Result<Value> {
        let params: Value = if params.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(params).context("CDP params must be a JSON object")?
        };
        let page_method = PAGE_METHODS.iter().any(|prefix| method.starts_with(prefix));
        let session = if !session_id.is_empty() {
            Some(session_id.to_string())
        } else if page_method {
            self.ensure_target()?;
            Some(self.session()?)
        } else {
            self.ensure_connected()?;
            None
        };
        self.send(method, params, session.as_deref())
    }

    /// Close the incognito context and the target. Best effort: a script that
    /// already failed may leave the browser in an inconsistent state.
    pub fn finalize(&mut self) {
        if let Some(target) = self.target_id.take() {
            let _ = self.send("Target.closeTarget", json!({ "targetId": target }), None);
        }
        if let Some(context) = self.browser_context.take() {
            let _ = self.send(
                "Target.disposeBrowserContext",
                json!({ "browserContextId": context }),
                None,
            );
        }
        self.session_id = None;
        if let Some(mut socket) = self.socket.take() {
            let _ = socket.ws.close(None);
        }
    }

    /// Solve a challenge for `url` and return the resulting cookies plus the
    /// User-Agent that set them. The sandbrowser backend delegates to its
    /// FlareSolverr runtime (the raw CDP browser cannot pass an interactive
    /// Cloudflare challenge); a direct CDP endpoint falls back to a best-effort
    /// navigate-and-read, which only helps for pages that set cookies without one.
    fn solve(&mut self, url: &str) -> Result<Value> {
        match self.settings.backend.clone() {
            Backend::Sandbrowser {
                base,
                token,
                sandbox,
            } => {
                let remaining = self
                    .deadline
                    .checked_duration_since(Instant::now())
                    .context("browser solve timed out")?;
                let max_timeout_ms = remaining.as_millis().min(120_000) as u64;
                ensure!(max_timeout_ms >= 1_000, "browser solve timed out");
                let endpoint = format!("{base}/sandbox/{sandbox}/browser/solve");
                let client = reqwest::blocking::Client::builder()
                    .no_proxy()
                    .timeout(remaining)
                    .build()?;
                let mut request = client
                    .post(&endpoint)
                    .header("content-type", "application/json")
                    .body(json!({ "url": url, "max_timeout_ms": max_timeout_ms }).to_string());
                if !token.is_empty() {
                    request = request.bearer_auth(&token);
                }
                let response = request.send().context("sandbrowser solve request failed")?;
                let status = response.status();
                let text = response.text().context("sandbrowser solve body failed")?;
                let envelope: Value = serde_json::from_str(&text)
                    .with_context(|| format!("sandbrowser returned HTTP {status} without JSON"))?;
                ensure!(
                    envelope["code"].as_i64() == Some(0),
                    "sandbrowser solve failed: {}",
                    envelope["message"]
                        .as_str()
                        .filter(|message| !message.is_empty())
                        .unwrap_or("unknown error")
                );
                let data = envelope
                    .get("data")
                    .filter(|data| !data.is_null())
                    .context("sandbrowser solve returned no data")?;
                let user_agent = data["user_agent"].as_str().unwrap_or_default();
                ensure!(
                    !user_agent.is_empty(),
                    "sandbrowser solve returned no User-Agent"
                );
                if let Some(status) = data["status"].as_i64() {
                    ensure!(
                        (200..300).contains(&status),
                        "sandbrowser solved with HTTP {status}"
                    );
                }
                Ok(json!({
                    "url": data["url"].as_str().unwrap_or(url),
                    "user_agent": user_agent,
                    "cookies": data["cookies"].clone(),
                }))
            }
            Backend::Direct { .. } => {
                self.navigate(&NavigateArgs {
                    url: url.to_string(),
                    wait_ms: Some(8_000),
                    ..Default::default()
                })?;
                let user_agent = self
                    .evaluate("navigator.userAgent")?
                    .as_str()
                    .unwrap_or_default()
                    .to_string();
                self.ensure_target()?;
                self.enable_network()?;
                let session = self.session()?;
                let result = self.send(
                    "Network.getCookies",
                    json!({ "urls": [url] }),
                    Some(&session),
                )?;
                Ok(json!({
                    "url": url,
                    "user_agent": user_agent,
                    "cookies": result.get("cookies").cloned().unwrap_or_else(|| json!([])),
                }))
            }
        }
    }

    fn limit(&self) -> Result<Duration> {
        Ok(self
            .deadline
            .checked_duration_since(Instant::now())
            .context("script timed out")?
            .min(READ_TIMEOUT))
    }

    fn send(&mut self, method: &str, params: Value, session: Option<&str>) -> Result<Value> {
        let id = self.next_id;
        self.next_id += 1;
        let mut payload = json!({ "id": id, "method": method, "params": params });
        if let Some(session) = session {
            payload["sessionId"] = json!(session);
        }
        let text = serde_json::to_string(&payload)?;
        {
            let limit = self.limit()?;
            let socket = self.socket.as_mut().context("browser is not connected")?;
            socket.set_limits(limit);
            socket.write_text(text)?;
        }
        loop {
            self.protocol_calls += 1;
            ensure!(
                self.protocol_calls <= MAX_PROTOCOL_CALLS,
                "browser exceeded {MAX_PROTOCOL_CALLS} CDP protocol calls"
            );
            let limit = self.limit()?;
            let message = {
                let socket = self.socket.as_mut().context("browser is not connected")?;
                socket.set_limits(limit);
                socket.read_json()?
            };
            if message.get("id").and_then(Value::as_u64) != Some(id) {
                continue; // protocol event, not our reply
            }
            if let Some(error) = message.get("error") {
                bail!("browser CDP error: {error}");
            }
            return Ok(message.get("result").cloned().unwrap_or_else(|| json!({})));
        }
    }

    fn connect(&self) -> Result<CdpSocket> {
        let (cdp_url, token) = match &self.settings.backend {
            Backend::Direct { cdp_url, token } => (cdp_url.clone(), token.clone()),
            Backend::Sandbrowser { .. } => self.apply_sandbrowser()?,
        };
        self.open_socket(&cdp_url, &token)
    }

    fn apply_sandbrowser(&self) -> Result<(String, String)> {
        let Backend::Sandbrowser {
            base,
            token,
            sandbox,
        } = &self.settings.backend
        else {
            unreachable!("apply_sandbrowser is only used by the sandbrowser backend");
        };
        let endpoint = format!("{base}/sandbox/{sandbox}/cdp/apply");
        let timeout = self
            .deadline
            .checked_duration_since(Instant::now())
            .context("script timed out")?
            .min(CONNECT_TIMEOUT);
        let client = reqwest::blocking::Client::builder()
            .no_proxy()
            .timeout(timeout)
            .build()?;
        let body = json!({ "mode": "reusable", "ttl_sec": self.settings.ttl_sec }).to_string();
        let mut request = client
            .post(&endpoint)
            .header("content-type", "application/json")
            .body(body);
        if !token.is_empty() {
            request = request.bearer_auth(token);
        }
        let response = request
            .send()
            .context("sandbrowser CDP ticket request failed")?;
        let status = response.status();
        let text = response
            .text()
            .context("sandbrowser CDP ticket body failed")?;
        let envelope: ApplyEnvelope = serde_json::from_str(&text)
            .with_context(|| format!("sandbrowser returned HTTP {status} without JSON"))?;
        ensure!(
            envelope.code == 0,
            "sandbrowser CDP ticket failed: {}",
            envelope
                .message
                .filter(|message| !message.is_empty())
                .unwrap_or_else(|| "unknown error".into())
        );
        let data = envelope
            .data
            .context("sandbrowser CDP ticket returned no data")?;
        ensure!(
            !data.cdp_url.is_empty(),
            "sandbrowser CDP ticket returned no cdp_url"
        );
        Ok((data.cdp_url, token.clone()))
    }

    fn open_socket(&self, cdp_url: &str, token: &str) -> Result<CdpSocket> {
        let url = Url::parse(cdp_url).context("CDP URL is invalid")?;
        ensure!(
            ["ws", "wss"].contains(&url.scheme()),
            "CDP URL must use ws or wss"
        );
        let host = url.host_str().context("CDP URL has no host")?;
        let port = url.port_or_known_default().context("CDP URL has no port")?;
        let timeout = self
            .deadline
            .checked_duration_since(Instant::now())
            .context("script timed out")?
            .min(CONNECT_TIMEOUT);
        let addresses: Vec<_> = (host, port)
            .to_socket_addrs()
            .context("CDP URL host did not resolve")?
            .collect();
        ensure!(!addresses.is_empty(), "CDP URL host did not resolve");
        let mut last_error = None;
        let mut stream = None;
        for address in addresses {
            match TcpStream::connect_timeout(&address, timeout) {
                Ok(connected) => {
                    stream = Some(connected);
                    break;
                }
                Err(error) => last_error = Some(error),
            }
        }
        let stream = stream.context(format!(
            "CDP connection failed: {}",
            last_error
                .map(|error| error.to_string())
                .unwrap_or_else(|| "no address".into())
        ))?;
        let _ = stream.set_nodelay(true);
        let limits = Arc::new(Mutex::new(Limits {
            read: READ_TIMEOUT,
            write: READ_TIMEOUT,
        }));
        let wrapped = TimeoutStream {
            inner: stream,
            limits: limits.clone(),
        };
        let mut request = cdp_url
            .into_client_request()
            .context("CDP URL is not a valid WebSocket URL")?;
        if !token.is_empty() {
            request.headers_mut().insert(
                "Authorization",
                HeaderValue::from_str(&format!("Bearer {token}"))
                    .context("CDP token is not a valid header value")?,
            );
        }
        let config = WebSocketConfig::default()
            .max_message_size(Some(MAX_CDP_MESSAGE))
            .max_frame_size(Some(MAX_CDP_MESSAGE));
        let (ws, _) = client_tls_with_config(request, wrapped, Some(config), None)
            .map_err(|error| anyhow::anyhow!("CDP handshake failed: {error}"))?;
        Ok(CdpSocket { ws, limits })
    }

    fn ensure_connected(&mut self) -> Result<()> {
        if self.socket.is_none() {
            let socket = self.connect()?;
            self.socket = Some(socket);
        }
        Ok(())
    }

    fn ensure_target(&mut self) -> Result<()> {
        if self.session_id.is_some() {
            return Ok(());
        }
        self.ensure_connected()?;
        let context = self.send("Target.createBrowserContext", json!({}), None)?;
        let context_id = context
            .get("browserContextId")
            .and_then(Value::as_str)
            .context("CDP createBrowserContext returned no id")?
            .to_string();
        self.browser_context = Some(context_id.clone());
        let target = self.send(
            "Target.createTarget",
            json!({ "url": "about:blank", "browserContextId": context_id }),
            None,
        )?;
        let target_id = target
            .get("targetId")
            .and_then(Value::as_str)
            .context("CDP createTarget returned no id")?
            .to_string();
        self.target_id = Some(target_id.clone());
        let attached = self.send(
            "Target.attachToTarget",
            json!({ "targetId": target_id, "flatten": true }),
            None,
        )?;
        let session = attached
            .get("sessionId")
            .and_then(Value::as_str)
            .context("CDP attachToTarget returned no session")?
            .to_string();
        self.session_id = Some(session);
        Ok(())
    }

    fn session(&self) -> Result<String> {
        self.session_id
            .clone()
            .context("browser has no page session")
    }

    fn enable_network(&mut self) -> Result<()> {
        if !self.network_enabled {
            let session = self.session()?;
            self.send("Network.enable", json!({}), Some(&session))?;
            self.network_enabled = true;
        }
        Ok(())
    }

    fn navigate(&mut self, args: &NavigateArgs) -> Result<()> {
        self.ensure_target()?;
        self.enable_network()?;
        let session = self.session()?;
        if let Some(user_agent) = args.user_agent.as_deref().filter(|value| !value.is_empty()) {
            self.send(
                "Emulation.setUserAgentOverride",
                json!({ "userAgent": user_agent }),
                Some(&session),
            )?;
        }
        if let Some(cookie_header) = args
            .cookies
            .as_deref()
            .filter(|value| !value.trim().is_empty())
        {
            let cookies = parse_cookie_header(cookie_header, &args.url)?;
            self.send(
                "Network.setCookies",
                json!({ "cookies": cookies }),
                Some(&session),
            )?;
        }
        if !args.headers.is_empty() {
            self.send(
                "Network.setExtraHTTPHeaders",
                json!({ "headers": args.headers }),
                Some(&session),
            )?;
        }
        let result = self.send("Page.navigate", json!({ "url": args.url }), Some(&session))?;
        if let Some(error) = result.get("errorText").and_then(Value::as_str)
            && !error.is_empty()
        {
            bail!("browser navigation failed: {error}");
        }
        let until = Instant::now()
            + Duration::from_millis(args.timeout_ms.unwrap_or(10_000).clamp(1, 30_000));
        self.wait_ready(until)?;
        if let Some(selector) = args
            .wait_for
            .as_deref()
            .filter(|value| !value.trim().is_empty())
        {
            self.wait_selector(selector, until)?;
        }
        if let Some(wait_ms) = args.wait_ms {
            let remaining = self
                .deadline
                .checked_duration_since(Instant::now())
                .context("script timed out")?;
            std::thread::sleep(Duration::from_millis(wait_ms).min(remaining));
        }
        Ok(())
    }

    fn wait_ready(&mut self, until: Instant) -> Result<()> {
        loop {
            if self.evaluate("document.readyState")?.as_str() == Some("complete") {
                return Ok(());
            }
            let now = Instant::now();
            ensure!(
                now < until && now < self.deadline,
                "browser page did not finish loading"
            );
            std::thread::sleep(WAIT_POLL);
        }
    }

    fn wait_selector(&mut self, selector: &str, until: Instant) -> Result<()> {
        let expression = format!(
            "document.querySelector({}) !== null",
            serde_json::to_string(selector)?
        );
        loop {
            if self.evaluate(&expression)?.as_bool() == Some(true) {
                return Ok(());
            }
            let now = Instant::now();
            ensure!(
                now < until && now < self.deadline,
                "browser page did not render the expected selector"
            );
            std::thread::sleep(WAIT_POLL);
        }
    }

    fn run_evaluate(&mut self, expression: &str, await_promise: bool) -> Result<Value> {
        let session = self.session()?;
        let result = self.send(
            "Runtime.evaluate",
            json!({
                "expression": expression,
                "returnByValue": true,
                "awaitPromise": await_promise,
            }),
            Some(&session),
        )?;
        if let Some(details) = result.get("exceptionDetails") {
            bail!("browser evaluation failed: {details}");
        }
        Ok(result
            .get("result")
            .and_then(|result| result.get("value"))
            .cloned()
            .unwrap_or(Value::Null))
    }

    fn evaluate(&mut self, expression: &str) -> Result<Value> {
        self.run_evaluate(expression, false)
    }

    fn page_info(&mut self) -> Result<Value> {
        let raw =
            self.evaluate("JSON.stringify({url: document.location.href, title: document.title})")?;
        let text = raw.as_str().context("browser did not return page info")?;
        serde_json::from_str(text).context("browser page info is not JSON")
    }

    /// Backend name plus browser version and page target count, for the admin
    /// endpoint. Connects (without creating a page) and disconnects.
    pub fn info(settings: &BrowserSettings, deadline: Instant) -> Result<Value> {
        let mut state = Self::new(Arc::new(settings.clone()), deadline);
        state.ensure_connected()?;
        let version = state.send("Browser.getVersion", json!({}), None)?;
        let targets = state.send("Target.getTargets", json!({}), None)?;
        let count = targets
            .get("targetInfos")
            .and_then(Value::as_array)
            .map(|targets| {
                targets
                    .iter()
                    .filter(|target| target.get("type").and_then(Value::as_str) == Some("page"))
                    .count()
            })
            .unwrap_or(0);
        Ok(json!({
            "backend": settings.backend_name(),
            "version": version.get("product").cloned().unwrap_or(Value::Null),
            "target_count": count,
        }))
    }
}

#[derive(Default, Deserialize)]
struct NavigateArgs {
    url: String,
    #[serde(default)]
    wait_ms: Option<u64>,
    #[serde(default)]
    wait_for: Option<String>,
    #[serde(default)]
    timeout_ms: Option<u64>,
    #[serde(default)]
    headers: BTreeMap<String, String>,
    #[serde(default)]
    cookies: Option<String>,
    #[serde(default)]
    user_agent: Option<String>,
}

#[derive(Deserialize)]
struct EvalArgs {
    expression: String,
    #[serde(default)]
    await_promise: bool,
}

#[derive(Default, Deserialize)]
struct CookiesArgs {
    #[serde(default)]
    urls: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct SetCookiesArgs {
    cookies: Vec<Value>,
    #[serde(default)]
    url: Option<String>,
}

#[derive(Default, Deserialize)]
struct ScreenshotArgs {
    #[serde(default)]
    format: Option<String>,
    #[serde(default)]
    quality: Option<u8>,
}

/// Turn a `Cookie` header into CDP cookies scoped to the navigation URL.
fn parse_cookie_header(header: &str, url: &str) -> Result<Vec<Value>> {
    let cookies: Vec<Value> = header
        .split(';')
        .filter_map(|pair| {
            let (name, value) = pair.trim().split_once('=')?;
            let name = name.trim();
            if name.is_empty() {
                return None;
            }
            Some(json!({ "name": name, "value": value.trim(), "url": url }))
        })
        .collect();
    ensure!(!cookies.is_empty(), "cookie header contains no cookies");
    Ok(cookies)
}

/// Validate a high-level operation and its navigation URLs *before* any browser
/// is connected, so tests can assert that undeclared hosts are rejected without
/// a mock in place.
pub(crate) fn validate_operation(operation: &str, args: &str, domains: &[String]) -> Result<()> {
    match operation {
        "open" | "source" | "solve" => {
            let args: NavigateArgs =
                serde_json::from_str(args).context("browser arguments must be a JSON object")?;
            checked_url(&args.url, domains)?;
        }
        "eval" => {
            let args: EvalArgs =
                serde_json::from_str(args).context("browser arguments must be a JSON object")?;
            ensure!(
                !args.expression.trim().is_empty(),
                "browser eval requires an expression"
            );
        }
        "cookies" => {
            serde_json::from_str::<CookiesArgs>(args)
                .context("browser arguments must be a JSON object")?;
        }
        "set_cookies" => {
            let args: SetCookiesArgs =
                serde_json::from_str(args).context("browser arguments must be a JSON object")?;
            ensure!(!args.cookies.is_empty(), "no cookies to set");
        }
        "screenshot" => {
            serde_json::from_str::<ScreenshotArgs>(args)
                .context("browser arguments must be a JSON object")?;
        }
        _ => bail!("unsupported browser operation: {operation}"),
    }
    Ok(())
}

/// Validate a raw CDP method and any navigation URL it carries.
pub(crate) fn validate_cdp(method: &str, params: &str, domains: &[String]) -> Result<()> {
    ensure!(!method.trim().is_empty(), "CDP method is required");
    ensure!(
        !FORBIDDEN_METHODS.contains(&method),
        "CDP method {method} is not allowed"
    );
    let params: Value = if params.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(params).context("CDP params must be a JSON object")?
    };
    if (method == "Page.navigate" || method == "Target.createTarget")
        && let Some(url) = params.get("url").and_then(Value::as_str)
        && url != "about:blank"
    {
        checked_url(url, domains)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> BrowserSettings {
        BrowserSettings::settings(
            Some(("http://127.0.0.1:8000", "", "sandbox-1")),
            None,
            None,
            Duration::from_secs(15),
        )
        .unwrap()
        .unwrap()
    }

    #[test]
    fn picks_direct_endpoint_over_sandbrowser() {
        let settings = BrowserSettings::settings(
            Some(("http://127.0.0.1:8000", "", "sandbox-1")),
            Some("wss://cdp.example/devtools/browser/abc"),
            Some("token"),
            Duration::from_secs(15),
        )
        .unwrap()
        .unwrap();
        assert!(matches!(settings.backend, Backend::Direct { .. }));
        assert_eq!(settings.backend_name(), "direct");
    }

    #[test]
    fn builds_sandbrowser_ticket_ttl_from_script_timeout() {
        let settings = settings();
        assert!(matches!(settings.backend, Backend::Sandbrowser { .. }));
        assert_eq!(settings.ttl_sec, 120);
        assert_eq!(settings.backend_name(), "sandbrowser");
    }

    #[test]
    fn requires_a_configured_backend() {
        assert!(
            BrowserSettings::settings(None, None, None, Duration::from_secs(15))
                .unwrap()
                .is_none()
        );
        assert!(
            BrowserSettings::settings(Some(("  ", "", "")), None, None, Duration::from_secs(15))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn rejects_invalid_environment() {
        assert!(
            BrowserSettings::settings(None, Some("https://x"), None, Duration::from_secs(1))
                .is_err()
        );
        assert!(
            BrowserSettings::settings(
                Some(("ftp://x", "", "sandbox")),
                None,
                None,
                Duration::from_secs(1)
            )
            .is_err()
        );
        assert!(
            BrowserSettings::settings(
                Some(("http://127.0.0.1:8000", "", "bad id")),
                None,
                None,
                Duration::from_secs(1)
            )
            .is_err()
        );
    }

    #[test]
    fn rejects_undeclared_navigation_hosts_before_connecting() {
        let domains = vec!["example.com".to_string()];
        assert!(validate_operation("open", r#"{"url":"https://example.com/a"}"#, &domains).is_ok());
        assert!(
            validate_operation("source", r#"{"url":"https://evil.test/a"}"#, &domains).is_err()
        );
        assert!(validate_operation("open", r#"{"url":"http://example.com/a"}"#, &domains).is_err());
        assert!(
            validate_operation("solve", r#"{"url":"https://example.com/a"}"#, &domains).is_ok()
        );
        assert!(validate_operation("solve", r#"{"url":"https://evil.test/a"}"#, &domains).is_err());
        assert!(validate_operation("eval", r#"{"expression":"1+1"}"#, &domains).is_ok());
        assert!(validate_operation("eval", r#"{"expression":"  "}"#, &domains).is_err());
        assert!(validate_operation("nope", "{}", &domains).is_err());
    }

    #[test]
    fn rejects_destructive_and_undeclared_raw_calls() {
        let domains = vec!["example.com".to_string()];
        assert!(validate_cdp("Browser.close", "{}", &domains).is_err());
        assert!(validate_cdp("Browser.crashGpuProcess", "{}", &domains).is_err());
        assert!(validate_cdp("Page.navigate", r#"{"url":"https://evil.test"}"#, &domains).is_err());
        assert!(validate_cdp("Page.navigate", r#"{"url":"about:blank"}"#, &domains).is_ok());
        assert!(
            validate_cdp(
                "Page.navigate",
                r#"{"url":"https://example.com"}"#,
                &domains
            )
            .is_ok()
        );
        assert!(
            validate_cdp(
                "Target.createTarget",
                r#"{"url":"https://evil.test"}"#,
                &domains
            )
            .is_err()
        );
        assert!(validate_cdp("Runtime.evaluate", r#"{"expression":"1"}"#, &domains).is_ok());
        assert!(validate_cdp("", "{}", &domains).is_err());
    }

    #[test]
    fn splits_cookie_header_into_scoped_cookies() {
        let cookies = parse_cookie_header("a=1; b = two", "https://example.com/x").unwrap();
        assert_eq!(cookies.len(), 2);
        assert_eq!(cookies[0]["name"], "a");
        assert_eq!(cookies[1]["value"], "two");
        assert_eq!(cookies[1]["url"], "https://example.com/x");
        assert!(parse_cookie_header(" ; ", "https://example.com").is_err());
    }
}
