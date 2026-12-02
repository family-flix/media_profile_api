use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

pub fn read_env_file(path: &Path) -> Result<BTreeMap<String, String>> {
    match dotenvy::from_path_iter(path) {
        Ok(entries) => entries
            .map(|entry| entry.map_err(|_| anyhow::anyhow!("invalid .env entry")))
            .collect(),
        Err(dotenvy::Error::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok(BTreeMap::new())
        }
        Err(_) => anyhow::bail!("could not read .env"),
    }
}

pub fn script_config(raw: &str, tmdb_api_key: Option<&str>) -> Result<Value> {
    let mut config: Value = serde_json::from_str(raw)
        .map_err(|_| anyhow::anyhow!("SCRIPT_CONFIG must be valid JSON"))?;
    ensure!(
        config.is_object(),
        "SCRIPT_CONFIG must be an object keyed by source ID"
    );
    if let Some(key) = tmdb_api_key.filter(|key| !key.trim().is_empty()) {
        let tmdb = config
            .as_object_mut()
            .unwrap()
            .entry("tmdb")
            .or_insert_with(|| json!({}));
        tmdb.as_object_mut()
            .context("SCRIPT_CONFIG.tmdb must be an object")?
            .insert("api_key".into(), json!(key));
    }
    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_local_env_and_handles_missing_or_invalid_files() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(".env");
        assert!(read_env_file(&path).unwrap().is_empty());
        std::fs::write(&path, "TMDB_API_KEY='fixture-key'\nPORT=3201\n").unwrap();
        let config = read_env_file(&path).unwrap();
        assert_eq!(config["TMDB_API_KEY"], "fixture-key");
        assert_eq!(config["PORT"], "3201");
        std::fs::write(&path, "TMDB_API_KEY='unclosed-fixture-secret\n").unwrap();
        let error = read_env_file(&path).unwrap_err().to_string();
        assert!(!error.contains("unclosed-fixture-secret"));
    }

    #[test]
    fn key_is_scoped_to_tmdb_and_overrides_only_its_api_key() {
        let config = script_config(r#"{"tmdb":{"api_key":"old","language":"zh-CN"},"bilibili":{"cookie":"fixture-cookie"}}"#, Some("new")).unwrap();
        assert_eq!(config["tmdb"]["api_key"], "new");
        assert_eq!(config["tmdb"]["language"], "zh-CN");
        assert!(config["bilibili"].get("api_key").is_none());
        assert_eq!(script_config("{}", None).unwrap(), json!({}));
        assert!(script_config(r#"{"tmdb":false}"#, Some("key")).is_err());
        assert!(
            !script_config("invalid-secret-json", None)
                .unwrap_err()
                .to_string()
                .contains("invalid-secret-json")
        );
    }
}
