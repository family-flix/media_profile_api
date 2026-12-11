//! Single-file JSON configuration.
//!
//! All runtime settings come from one JSON document so a deployment can mount a
//! host file straight into the container (e.g. `./config.json:/app/config.json`)
//! without sprinkling environment variables. Missing keys fall back to the
//! defaults below; [`Settings::validate`] rejects out-of-range values.

use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;

#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub host: String,
    pub port: u16,
    pub script_timeout_ms: u64,
    /// Per-source deadline for a non-streaming aggregate search. Kept much
    /// shorter than `script_timeout_ms` so one slow/timed-out source (e.g. a
    /// broken Cloudflare solve) cannot hold the whole response. Details/url
    /// lookups keep using the full `script_timeout_ms`.
    pub search_timeout_ms: u64,
    pub max_concurrency: usize,
    pub search_max_sources: usize,
    pub scripts_dir: String,
    pub admin_token: String,
    pub tmdb_api_key: String,
    /// Per-source configuration, keyed by source ID (see scripts' `config_schema`).
    pub script_config: Value,
    pub sandbrowser: SandbrowserSettings,
    pub cdp: CdpSettings,
    pub cookie_file: String,
    pub sql_database_url: String,
    pub image_cache_dir: String,
    pub clearance_warm_file: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct SandbrowserSettings {
    pub url: String,
    pub token: String,
    pub sandbox: String,
    /// Create/reuse a sandbox at boot when `sandbox` is empty (Compose-only).
    pub auto_sandbox: bool,
    pub sandbox_file: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct CdpSettings {
    pub url: String,
    pub token: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            host: "0.0.0.0".into(),
            port: 3201,
            script_timeout_ms: 15_000,
            search_timeout_ms: 10_000,
            max_concurrency: 8,
            search_max_sources: 100,
            scripts_dir: "scripts".into(),
            admin_token: String::new(),
            tmdb_api_key: String::new(),
            script_config: json!({}),
            sandbrowser: SandbrowserSettings::default(),
            cdp: CdpSettings::default(),
            cookie_file: String::new(),
            sql_database_url: String::new(),
            image_cache_dir: String::new(),
            clearance_warm_file: String::new(),
        }
    }
}

impl Settings {
    fn validate(&self) -> Result<()> {
        ensure!(
            (100..=120_000).contains(&self.script_timeout_ms),
            "script_timeout_ms must be 100..120000"
        );
        ensure!(
            (100..=120_000).contains(&self.search_timeout_ms),
            "search_timeout_ms must be 100..120000"
        );
        ensure!(
            (1..=64).contains(&self.max_concurrency),
            "max_concurrency must be 1..64"
        );
        ensure!(
            (1..=1024).contains(&self.search_max_sources),
            "search_max_sources must be 1..1024"
        );
        Ok(())
    }

    /// The per-source configuration with `tmdb_api_key` merged into `tmdb`.
    pub fn script_config(&self) -> Result<Value> {
        merge_tmdb_key(self.script_config.clone(), &self.tmdb_api_key)
    }
}

/// Read and validate the JSON configuration file at `path`.
pub fn load(path: &Path) -> Result<Settings> {
    if path.is_dir() {
        anyhow::bail!(
            "config path {} is a directory; mount a JSON file there instead",
            path.display()
        );
    }
    let text = std::fs::read_to_string(path).with_context(|| {
        format!(
            "read config file {} (create one from config.example.json)",
            path.display()
        )
    })?;
    let settings: Settings = serde_json::from_str(&text)
        .with_context(|| format!("parse config file {}", path.display()))?;
    settings.validate()?;
    Ok(settings)
}

pub fn merge_tmdb_key(mut config: Value, tmdb_api_key: &str) -> Result<Value> {
    ensure!(
        config.is_object(),
        "script_config must be an object keyed by source ID"
    );
    if !tmdb_api_key.trim().is_empty() {
        let tmdb = config
            .as_object_mut()
            .unwrap()
            .entry("tmdb")
            .or_insert_with(|| json!({}));
        tmdb.as_object_mut()
            .context("script_config.tmdb must be an object")?
            .insert("api_key".into(), json!(tmdb_api_key));
    }
    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_config_file_and_applies_defaults() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("config.json");
        std::fs::write(
            &path,
            r#"{"port":8080,"sandbrowser":{"url":"http://sb:8000","auto_sandbox":true}}"#,
        )
        .unwrap();
        let settings = load(&path).unwrap();
        assert_eq!(settings.port, 8080);
        assert_eq!(settings.host, "0.0.0.0");
        assert_eq!(settings.script_timeout_ms, 15_000);
        assert_eq!(settings.search_timeout_ms, 10_000);
        assert_eq!(settings.sandbrowser.url, "http://sb:8000");
        assert!(settings.sandbrowser.auto_sandbox);
    }

    #[test]
    fn rejects_missing_invalid_or_out_of_range_files() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("config.json");
        assert!(load(&path).is_err());
        std::fs::write(&path, "not-json-secret").unwrap();
        let error = load(&path).unwrap_err().to_string();
        assert!(!error.contains("not-json-secret"));
        std::fs::write(&path, r#"{"max_concurrency":0}"#).unwrap();
        assert!(
            load(&path)
                .unwrap_err()
                .to_string()
                .contains("max_concurrency")
        );
        assert!(load(directory.path()).is_err());
    }

    #[test]
    fn key_is_scoped_to_tmdb_and_overrides_only_its_api_key() {
        let config = merge_tmdb_key(
            json!({"tmdb":{"api_key":"old","language":"zh-CN"},"bilibili":{"cookie":"fixture-cookie"}}),
            "new",
        )
        .unwrap();
        assert_eq!(config["tmdb"]["api_key"], "new");
        assert_eq!(config["tmdb"]["language"], "zh-CN");
        assert!(config["bilibili"].get("api_key").is_none());
        assert_eq!(merge_tmdb_key(json!({}), "").unwrap(), json!({}));
        assert!(merge_tmdb_key(json!({"tmdb":false}), "key").is_err());
        assert!(
            !merge_tmdb_key(json!([]), "")
                .unwrap_err()
                .to_string()
                .is_empty()
        );
    }
}
