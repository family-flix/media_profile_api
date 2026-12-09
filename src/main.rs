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
mod sql;
mod warm;
mod wasm;
mod xpath;

use anyhow::{Context, Result, ensure};
use std::{env, path::PathBuf, sync::Arc, time::Duration};

#[tokio::main]
async fn main() -> Result<()> {
    let local_env = config::read_env_file(std::path::Path::new(".env"))?;
    let setting = |name: &str| env::var(name).ok().or_else(|| local_env.get(name).cloned());
    let port: u16 = setting("PORT").unwrap_or_else(|| "3201".into()).parse()?;
    let host = setting("HOST").unwrap_or_else(|| "0.0.0.0".into());
    let timeout_ms: u64 = setting("SCRIPT_TIMEOUT_MS")
        .unwrap_or_else(|| "15000".into())
        .parse()?;
    let concurrency: usize = setting("MAX_CONCURRENCY")
        .unwrap_or_else(|| "8".into())
        .parse()?;
    let source_budget: usize = setting("SEARCH_MAX_SOURCES")
        .unwrap_or_else(|| "100".into())
        .parse()?;
    ensure!(
        (100..=120000).contains(&timeout_ms),
        "SCRIPT_TIMEOUT_MS must be 100..120000"
    );
    ensure!(
        (1..=64).contains(&concurrency),
        "MAX_CONCURRENCY must be 1..64"
    );
    ensure!(
        (1..=1024).contains(&source_budget),
        "SEARCH_MAX_SOURCES must be 1..1024"
    );
    let config = config::script_config(
        &setting("SCRIPT_CONFIG").unwrap_or_else(|| "{}".into()),
        setting("TMDB_API_KEY").as_deref(),
    )?;
    let clearance = match (setting("SANDBROWSER_URL"), setting("SANDBROWSER_SANDBOX")) {
        (Some(url), Some(sandbox)) if !url.trim().is_empty() && !sandbox.trim().is_empty() => {
            Some(Arc::new(clearance::ClearanceStore::new(
                url.trim(),
                setting("SANDBROWSER_TOKEN").unwrap_or_default().trim(),
                sandbox.trim(),
            )?))
        }
        _ => None,
    };
    let clearance_enabled = clearance.is_some();
    let cookies = match setting("COOKIE_FILE").filter(|path| !path.trim().is_empty()) {
        Some(path) => Some(Arc::new(clearance::CookieJar::load(std::path::Path::new(
            path.trim(),
        ))?)),
        None => None,
    };
    let sandbrowser_url = setting("SANDBROWSER_URL");
    let sandbrowser_sandbox = setting("SANDBROWSER_SANDBOX");
    let sandbrowser_token = setting("SANDBROWSER_TOKEN").unwrap_or_default();
    let cdp_url = setting("CDP_URL");
    let cdp_token = setting("CDP_TOKEN");
    let outer_browser = sandbrowser_url
        .as_deref()
        .filter(|url| !url.trim().is_empty())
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
    let directory = PathBuf::from(setting("SCRIPTS_DIR").unwrap_or_else(|| "scripts".into()));
    let sql = setting("SQL_DATABASE_URL")
        .filter(|url| !url.trim().is_empty())
        .map(|url| Arc::new(sql::SqlSettings { url }));
    // When a directory is configured, detail responses download their images
    // there and rewrite the fields to same-origin `/images/{file}` paths.
    let images = setting("IMAGE_CACHE_DIR")
        .filter(|dir| !dir.trim().is_empty())
        .map(|dir| images::ImageCache::new(PathBuf::from(dir.trim()), Duration::from_secs(15)))
        .transpose()?
        .map(Arc::new);
    let state = Arc::new(
        api::AppState::new(
            directory,
            Duration::from_millis(timeout_ms),
            concurrency,
            setting("ADMIN_TOKEN").filter(|s| !s.is_empty()),
            config,
        )?
        .with_source_budget(source_budget)
        .with_clearance(clearance)
        .with_cookies(cookies)
        .with_browser(browser.map(Arc::new))
        .with_outer_browser(outer_browser.map(Arc::new))
        .with_sql(sql)
        .with_images(images),
    );
    if let Some(path) = setting("CLEARANCE_WARM_FILE").filter(|path| !path.trim().is_empty()) {
        if !clearance_enabled {
            eprintln!(
                "CLEARANCE_WARM_FILE is set but clearance is disabled (set SANDBROWSER_URL and SANDBROWSER_SANDBOX); skipping warm-up"
            );
        } else {
            match warm::WarmConfig::load(std::path::Path::new(path.trim())) {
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
