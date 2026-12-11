mod api;
mod apidocs;
mod browser;
mod clearance;
mod config;
mod images;
mod models;
mod outer_browser;
mod registry;
mod runner;
mod sandbox_boot;
mod sql;
mod warm;
mod wasm;
mod xpath;

use anyhow::{Context, Result};
use std::{env, path::PathBuf, sync::Arc, time::Duration};

#[tokio::main]
async fn main() -> Result<()> {
    // All settings come from one JSON file (default `config.json`), so a host
    // file can be mounted straight into the container. An optional positional
    // argument overrides the path.
    let path = env::args().nth(1).unwrap_or_else(|| "config.json".into());
    let settings = config::load(std::path::Path::new(&path))?;
    let port = settings.port;
    let host = settings.host.clone();
    let timeout_ms = settings.script_timeout_ms;
    let concurrency = settings.max_concurrency;
    let source_budget = settings.search_max_sources;
    let script_config = settings.script_config()?;
    let sandbrowser_url = optional(&settings.sandbrowser.url);
    let sandbrowser_token = settings.sandbrowser.token.clone();
    let mut sandbrowser_sandbox = optional(&settings.sandbrowser.sandbox);
    // Compose starts both services together, so the sandbox ID is only known at
    // runtime. Provision one when no explicit ID is configured.
    if sandbrowser_sandbox.is_none()
        && settings.sandbrowser.auto_sandbox
        && let Some(url) = sandbrowser_url.as_deref()
    {
        let state = if settings.sandbrowser.sandbox_file.trim().is_empty() {
            ".local/sandbrowser_sandbox".to_string()
        } else {
            settings.sandbrowser.sandbox_file.trim().to_string()
        };
        let state = std::path::Path::new(&state);
        match sandbox_boot::ensure_running(url.trim(), sandbrowser_token.trim(), Some(state)).await
        {
            Ok(id) => {
                eprintln!("sandbrowser auto-provisioned sandbox {id}");
                sandbrowser_sandbox = Some(id);
            }
            Err(error) => eprintln!("sandbrowser auto-provision skipped: {error:#}"),
        }
    }
    let clearance = match (sandbrowser_url.as_deref(), sandbrowser_sandbox.as_deref()) {
        (Some(url), Some(sandbox)) => Some(Arc::new(clearance::ClearanceStore::new(
            url.trim(),
            sandbrowser_token.trim(),
            sandbox.trim(),
        )?)),
        _ => None,
    };
    let clearance_enabled = clearance.is_some();
    let cookies = match optional(&settings.cookie_file) {
        Some(path) => Some(Arc::new(clearance::CookieJar::load(std::path::Path::new(
            &path,
        ))?)),
        None => None,
    };
    let cdp_url = optional(&settings.cdp.url);
    let cdp_token = optional(&settings.cdp.token);
    let outer_browser = sandbrowser_url
        .as_deref()
        .map(|url| {
            outer_browser::OuterBrowser::new(
                url,
                &sandbrowser_token,
                sandbrowser_sandbox.as_deref().unwrap_or_default(),
            )
        })
        .transpose()?;
    let browser = browser::BrowserSettings::settings(
        sandbrowser_url
            .as_deref()
            .zip(sandbrowser_sandbox.as_deref())
            .map(|(url, sandbox)| (url, sandbrowser_token.as_str(), sandbox)),
        cdp_url.as_deref(),
        cdp_token.as_deref(),
        Duration::from_millis(timeout_ms),
    )?;
    let directory = if settings.scripts_dir.trim().is_empty() {
        PathBuf::from("scripts")
    } else {
        PathBuf::from(settings.scripts_dir.trim())
    };
    let sql = optional(&settings.sql_database_url).map(|url| Arc::new(sql::SqlSettings { url }));
    // When a directory is configured, detail responses download their images
    // there and rewrite the fields to same-origin `/images/{file}` paths.
    let images = optional(&settings.image_cache_dir)
        .map(|dir| images::ImageCache::new(PathBuf::from(dir), Duration::from_secs(15)))
        .transpose()?
        .map(Arc::new);
    let state = Arc::new(
        api::AppState::new(
            directory,
            Duration::from_millis(timeout_ms),
            concurrency,
            optional(&settings.admin_token),
            script_config,
        )?
        .with_source_budget(source_budget)
        .with_search_timeout(Duration::from_millis(settings.search_timeout_ms))
        .with_clearance(clearance)
        .with_cookies(cookies)
        .with_browser(browser.map(Arc::new))
        .with_outer_browser(outer_browser.map(Arc::new))
        .with_sql(sql)
        .with_images(images),
    );
    if let Some(path) = optional(&settings.clearance_warm_file) {
        if !clearance_enabled {
            eprintln!(
                "CLEARANCE_WARM_FILE is set but clearance is disabled (set SANDBROWSER_URL and SANDBROWSER_SANDBOX); skipping warm-up"
            );
        } else {
            match warm::WarmConfig::load(std::path::Path::new(&path)) {
                Ok(config) => {
                    eprintln!(
                        "clearance warm-up enabled: {} target(s) every {}s",
                        config.targets.len(),
                        config.interval_secs
                    );
                    warm::spawn(
                        state.clone(),
                        Duration::from_secs(config.interval_secs),
                        config.targets,
                    );
                }
                Err(error) => eprintln!("CLEARANCE_WARM_FILE disabled: {error:#}"),
            }
        }
    }
    let listener = tokio::net::TcpListener::bind(format!("{host}:{port}"))
        .await
        .context("bind HTTP listener")?;
    eprintln!(
        "media-profile-api listening on http://{}",
        listener.local_addr()?
    );
    axum::serve(listener, api::router(state))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}

/// Treat an absent or whitespace-only string setting as unset.
fn optional(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_string())
}
