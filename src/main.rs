mod api;
mod config;
mod models;
mod registry;
mod runner;

use anyhow::{Context, Result, ensure};
use std::{env, path::PathBuf, sync::Arc, time::Duration};

#[tokio::main]
async fn main() -> Result<()> {
    let local_env = config::read_env_file(std::path::Path::new(".env"))?;
    let setting = |name: &str| env::var(name).ok().or_else(|| local_env.get(name).cloned());
    let port: u16 = setting("PORT").unwrap_or_else(|| "3201".into()).parse()?;
    let host = setting("HOST").unwrap_or_else(|| "127.0.0.1".into());
    let timeout_ms: u64 = setting("SCRIPT_TIMEOUT_MS")
        .unwrap_or_else(|| "15000".into())
        .parse()?;
    let concurrency: usize = setting("MAX_CONCURRENCY")
        .unwrap_or_else(|| "8".into())
        .parse()?;
    ensure!(
        (100..=120000).contains(&timeout_ms),
        "SCRIPT_TIMEOUT_MS must be 100..120000"
    );
    ensure!(
        (1..=64).contains(&concurrency),
        "MAX_CONCURRENCY must be 1..64"
    );
    let config = config::script_config(
        &setting("SCRIPT_CONFIG").unwrap_or_else(|| "{}".into()),
        setting("TMDB_API_KEY").as_deref(),
    )?;
    let directory = PathBuf::from(setting("SCRIPTS_DIR").unwrap_or_else(|| "scripts".into()));
    let state = Arc::new(api::AppState::new(
        directory,
        Duration::from_millis(timeout_ms),
        concurrency,
        setting("ADMIN_TOKEN").filter(|s| !s.is_empty()),
        config,
    )?);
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
