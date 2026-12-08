// Periodic Cloudflare clearance warm-up. `cf_clearance` cookies expire (about 30
// minutes), after which the first request to a protected host pays a slow solve.
// When `CLEARANCE_WARM_FILE` points to a JSON list of explicitly configured
// `{source, url}` targets, a background task re-solves them on a fixed interval
// so the cache stays warm. Only explicitly configured targets are touched.

use crate::api::AppState;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{path::Path, sync::Arc, time::Duration};
use tokio::task::JoinHandle;

const DEFAULT_INTERVAL_SECS: u64 = 1800;

#[derive(Debug, Deserialize)]
pub(crate) struct WarmConfig {
    #[serde(default = "default_interval")]
    pub interval_secs: u64,
    pub targets: Vec<WarmTarget>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct WarmTarget {
    pub source: String,
    pub url: String,
}

fn default_interval() -> u64 {
    DEFAULT_INTERVAL_SECS
}

impl WarmConfig {
    pub(crate) fn load(path: &Path) -> Result<Self> {
        let raw = std::fs::read_to_string(path)
            .with_context(|| format!("could not read clearance warm file {}", path.display()))?;
        Self::parse(&raw).with_context(|| format!("invalid clearance warm file {}", path.display()))
    }

    fn parse(raw: &str) -> Result<Self> {
        let config: WarmConfig =
            serde_json::from_str(raw).context("clearance warm file is not JSON")?;
        config.validate()?;
        Ok(config)
    }

    fn validate(&self) -> Result<()> {
        ensure!(
            (1..=86400).contains(&self.interval_secs),
            "interval_secs must be 1..86400"
        );
        ensure!(!self.targets.is_empty(), "targets must not be empty");
        for target in &self.targets {
            ensure!(
                !target.source.trim().is_empty(),
                "each target needs a non-empty source"
            );
            let parsed = reqwest::Url::parse(target.url.trim())
                .with_context(|| format!("target url for {} is invalid", target.source))?;
            ensure!(
                parsed.scheme() == "https",
                "target url for {} must be an absolute HTTPS URL",
                target.source
            );
            ensure!(
                parsed.host_str().is_some(),
                "target url for {} must be an absolute HTTPS URL",
                target.source
            );
        }
        Ok(())
    }
}

/// Start the warm-up task: solve every target once immediately, then sleep for
/// `interval` and repeat. Targets are re-validated on each round, so script
/// hot-swaps are respected. The task runs for the lifetime of the process.
pub(crate) fn spawn(
    state: Arc<AppState>,
    interval: Duration,
    targets: Vec<WarmTarget>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        loop {
            for target in &targets {
                match crate::api::solve_clearance_target(&state, &target.source, &target.url).await
                {
                    Ok(credentials) => eprintln!(
                        "clearance warmed: {} (source {}, {} cookies)",
                        credentials.host,
                        target.source,
                        credentials.cookies.len()
                    ),
                    Err((status, message)) => eprintln!(
                        "clearance warm failed: source {} ({}): HTTP {} {}",
                        target.source,
                        target.url,
                        status.as_u16(),
                        message
                    ),
                }
            }
            tokio::time::sleep(interval).await;
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(raw: &str) -> Result<WarmConfig> {
        WarmConfig::parse(raw)
    }

    #[test]
    fn defaults_interval_and_parses_targets() {
        let config = parse(
            r#"{"targets":[{"source":"javlibrary","url":"https://www.javlibrary.com/cn/"}]}"#,
        )
        .unwrap();
        assert_eq!(config.interval_secs, 1800);
        assert_eq!(config.targets.len(), 1);
        assert_eq!(config.targets[0].source, "javlibrary");
    }

    #[test]
    fn accepts_explicit_interval() {
        let config = parse(
            r#"{"interval_secs":60,"targets":[{"source":"a","url":"https://example.com/"}]}"#,
        )
        .unwrap();
        assert_eq!(config.interval_secs, 60);
    }

    #[test]
    fn rejects_empty_targets() {
        assert!(parse(r#"{"targets":[]}"#).is_err());
        assert!(parse(r#"{"interval_secs":60}"#).is_err());
    }

    #[test]
    fn rejects_out_of_range_interval() {
        let target = r#"[{"source":"a","url":"https://example.com/"}]"#;
        assert!(parse(&format!(r#"{{"interval_secs":0,"targets":{target}}}"#)).is_err());
        assert!(parse(&format!(r#"{{"interval_secs":86401,"targets":{target}}}"#)).is_err());
        assert!(parse(&format!(r#"{{"interval_secs":86400,"targets":{target}}}"#)).is_ok());
    }

    #[test]
    fn rejects_non_https_relative_and_hostless_urls() {
        for url in ["http://example.com/", "example.com/page", "https://"] {
            let raw = format!(r#"{{"targets":[{{"source":"a","url":"{url}"}}]}}"#);
            assert!(parse(&raw).is_err(), "expected rejection for {url}");
        }
    }

    #[test]
    fn rejects_empty_source() {
        assert!(parse(r#"{"targets":[{"source":"  ","url":"https://example.com/"}]}"#).is_err());
    }

    #[test]
    fn load_reports_path_without_echoing_contents() {
        let directory = tempfile::TempDir::new().unwrap();
        let path = directory.path().join("clearance-warm.json");
        std::fs::write(&path, r#"{"targets":[SECRET_MARKER]}"#).unwrap();
        let error = WarmConfig::load(&path).unwrap_err();
        let rendered = format!("{error:#}");
        assert!(rendered.contains("clearance-warm.json"), "{rendered}");
        assert!(!rendered.contains("SECRET_MARKER"), "{rendered}");
    }
}
