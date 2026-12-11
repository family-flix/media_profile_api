//! Boot-time sandbox provisioning for Docker Compose.
//!
//! `sandbrowser` generates a random sandbox ID (`sb_<hex>`) when one is created,
//! so a compose deployment cannot declare `SANDBROWSER_SANDBOX` ahead of time.
//! When `SANDBROWSER_AUTO_SANDBOX` is enabled and no explicit ID is configured,
//! reuse the ID recorded on disk (resuming a stopped sandbox if needed) or create
//! a fresh one, then hand it back for clearance and CDP. Provisioning is best
//! effort: if the service is unreachable the API still boots without it.

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde_json::json;
use std::path::Path;
use std::time::Duration;

const STARTUP_WAIT: Duration = Duration::from_secs(120);

#[derive(Deserialize)]
struct Envelope<T> {
    #[serde(default)]
    code: i64,
    message: Option<String>,
    data: Option<T>,
}

#[derive(Deserialize)]
struct Sandbox {
    id: String,
    #[serde(default)]
    status: String,
}

/// Ensure a running sandbox exists and return its ID.
pub async fn ensure_running(base: &str, token: &str, state_file: Option<&Path>) -> Result<String> {
    let base = base.trim_end_matches('/');
    // Creating or resuming a docker sandbox starts a container and its browser,
    // which can take tens of seconds; allow a generous ceiling here.
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(120))
        .build()
        .context("build sandbrowser client")?;
    wait_ready(&client, base).await?;

    if let Some(saved) = state_file.and_then(read_saved) {
        match get_sandbox(&client, base, token, &saved).await {
            Ok(Some(sandbox)) if sandbox.status == "running" => return Ok(sandbox.id),
            Ok(Some(_)) => {
                if resume(&client, base, token, &saved).await.is_ok() {
                    return Ok(saved);
                }
            }
            Ok(None) => {}
            Err(error) => eprintln!("sandbrowser sandbox lookup failed: {error:#}"),
        }
    }

    let id = create(&client, base, token).await?;
    if let Some(path) = state_file
        && let Err(error) = write_saved(path, &id)
    {
        eprintln!("record sandbox id in {} failed: {error:#}", path.display());
    }
    Ok(id)
}

fn read_saved(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let id = text.trim();
    (!id.is_empty()).then(|| id.to_string())
}

fn write_saved(path: &Path, id: &str) -> Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }
    std::fs::write(path, format!("{id}\n")).with_context(|| format!("write {}", path.display()))
}

fn authorized(request: reqwest::RequestBuilder, token: &str) -> reqwest::RequestBuilder {
    if token.is_empty() {
        request
    } else {
        request.bearer_auth(token)
    }
}

async fn wait_ready(client: &reqwest::Client, base: &str) -> Result<()> {
    let endpoint = format!("{base}/healthz");
    let deadline = tokio::time::Instant::now() + STARTUP_WAIT;
    loop {
        if let Ok(response) = client
            .get(&endpoint)
            .timeout(Duration::from_secs(5))
            .send()
            .await
            && response.status().is_success()
        {
            return Ok(());
        }
        if tokio::time::Instant::now() >= deadline {
            bail!("sandbrowser at {base} did not become ready");
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

async fn get_sandbox(
    client: &reqwest::Client,
    base: &str,
    token: &str,
    id: &str,
) -> Result<Option<Sandbox>> {
    let request = client.get(format!("{base}/sandbox/{id}"));
    let response = authorized(request, token)
        .send()
        .await
        .context("get sandbox request")?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let envelope = parse_envelope::<Sandbox>(response, "get sandbox").await?;
    Ok(envelope.data)
}

async fn resume(client: &reqwest::Client, base: &str, token: &str, id: &str) -> Result<()> {
    let request = client.post(format!("{base}/sandbox/{id}/resume"));
    let response = authorized(request, token)
        .send()
        .await
        .context("resume sandbox request")?;
    parse_envelope::<serde_json::Value>(response, "resume sandbox").await?;
    Ok(())
}

async fn create(client: &reqwest::Client, base: &str, token: &str) -> Result<String> {
    let body = json!({ "runtime_type": "docker", "default_url": "about:blank" }).to_string();
    let request = client
        .post(format!("{base}/sandbox"))
        .header("content-type", "application/json")
        .body(body);
    let response = authorized(request, token)
        .send()
        .await
        .context("create sandbox request")?;
    let envelope = parse_envelope::<Sandbox>(response, "create sandbox").await?;
    let sandbox = envelope.data.context("create sandbox returned no data")?;
    Ok(sandbox.id)
}

async fn parse_envelope<T: serde::de::DeserializeOwned>(
    response: reqwest::Response,
    action: &str,
) -> Result<Envelope<T>> {
    let status = response.status();
    let text = response
        .text()
        .await
        .with_context(|| format!("{action} response body"))?;
    let envelope: Envelope<T> = serde_json::from_str(&text)
        .with_context(|| format!("{action} returned HTTP {status} without JSON"))?;
    if !status.is_success() || envelope.code != 0 {
        let message = envelope
            .message
            .filter(|message| !message.is_empty())
            .unwrap_or_else(|| format!("HTTP {status}"));
        bail!("{action} failed: {message}");
    }
    Ok(envelope)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_id_round_trips_and_ignores_blank_files() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("nested/sandbox_id");
        assert!(read_saved(&path).is_none());
        write_saved(&path, "sb_abc123").unwrap();
        assert_eq!(read_saved(&path).as_deref(), Some("sb_abc123"));
        std::fs::write(&path, "   \n").unwrap();
        assert!(read_saved(&path).is_none());
    }
}
