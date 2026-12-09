use crate::runner;
use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Read, Write},
    path::PathBuf,
    sync::Mutex,
    time::Duration,
};

pub const MAX_SCRIPT_BYTES: usize = 512 * 1024;

/// Declared operations per resource type. Each operation maps to a module export.
pub type Capabilities = BTreeMap<String, Vec<String>>;

pub fn allowed_operations(resource: &str) -> Option<&'static [&'static str]> {
    match resource {
        "media" => Some(&["search", "details", "url", "fragment"]),
        // `works` lists a performer's media (paginated); it is performer-only.
        "performer" => Some(&["search", "details", "url", "fragment", "works"]),
        "gallery" | "image" => Some(&["details", "url", "fragment"]),
        _ => None,
    }
}

/// Sources that predate capability declarations keep the original media contract.
pub fn default_capabilities() -> Capabilities {
    BTreeMap::from([(
        "media".to_string(),
        vec!["search".to_string(), "details".to_string()],
    )])
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub category: String,
    pub domains: Vec<String>,
    #[serde(default = "default_weight")]
    pub weight: i32,
    /// New batch-imported sources start outside the aggregate search.
    #[serde(default = "default_enabled")]
    pub default_enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config_schema: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capabilities: Option<Capabilities>,
}

#[derive(Clone)]
pub struct Script {
    pub manifest: Manifest,
    pub source: String,
}

fn default_weight() -> i32 {
    50
}

fn default_enabled() -> bool {
    true
}

#[derive(Default, Serialize)]
pub struct Snapshot {
    #[serde(skip)]
    pub scripts: Vec<Script>,
    pub errors: BTreeMap<String, String>,
}

pub struct Registry {
    directory: PathBuf,
    // Serialize scans and atomic replacements so concurrent upgrades cannot mix versions.
    cache: Mutex<BTreeMap<String, CachedManifest>>,
}

type CachedManifest = (String, Result<Manifest, String>);

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}

impl Manifest {
    pub fn resolved_capabilities(&self) -> Capabilities {
        self.capabilities
            .clone()
            .unwrap_or_else(default_capabilities)
    }

    pub fn supports(&self, resource: &str, operation: &str) -> bool {
        self.resolved_capabilities()
            .get(resource)
            .is_some_and(|operations| operations.iter().any(|value| value == operation))
    }

    pub fn validate(&self, id: &str) -> Result<()> {
        ensure!(
            valid_id(id) && self.id == id,
            "manifest.id must match the script filename"
        );
        ensure!(
            !self.name.trim().is_empty() && self.name.len() <= 120,
            "invalid manifest.name"
        );
        ensure!(
            !self.version.trim().is_empty() && self.version.len() <= 64,
            "invalid manifest.version"
        );
        ensure!(
            ["video", "adult", "short-drama"].contains(&self.category.as_str()),
            "invalid manifest.category"
        );
        if let Some(capabilities) = &self.capabilities {
            ensure!(
                !capabilities.is_empty(),
                "manifest.capabilities must not be empty"
            );
            for (resource, operations) in capabilities {
                let allowed = allowed_operations(resource).ok_or_else(|| {
                    anyhow::anyhow!("invalid capability resource type: {resource}")
                })?;
                ensure!(
                    !operations.is_empty(),
                    "capabilities.{resource} must not be empty"
                );
                let mut seen = BTreeSet::new();
                for operation in operations {
                    ensure!(
                        allowed.contains(&operation.as_str()),
                        "unsupported capability: {resource}.{operation}"
                    );
                    ensure!(
                        seen.insert(operation),
                        "duplicate capability: {resource}.{operation}"
                    );
                }
            }
        }
        ensure!(
            !self.domains.is_empty() && self.domains.len() <= 256,
            "manifest.domains must contain 1..256 hostnames"
        );
        for domain in &self.domains {
            // A leading "*." wildcard matches any single-or-multi-label prefix of
            // the suffix (e.g. "*.algolia.net" matches "abc-dsn.algolia.net").
            let suffix = domain.strip_prefix("*.").unwrap_or(domain);
            ensure!(
                domain.len() <= 253
                    && suffix.len() <= 253
                    && suffix.contains('.')
                    && !suffix.ends_with('.')
                    && !suffix.starts_with('.')
                    && suffix.bytes().all(|c| c.is_ascii_lowercase()
                        || c.is_ascii_digit()
                        || c == b'.'
                        || c == b'-')
                    && suffix.parse::<std::net::IpAddr>().is_err(),
                "invalid allowed domain: {domain}"
            );
        }
        Ok(())
    }
}

impl Registry {
    pub fn new(directory: PathBuf) -> Result<Self> {
        fs::create_dir_all(&directory)?;
        Ok(Self {
            directory,
            cache: Mutex::new(BTreeMap::new()),
        })
    }

    pub fn snapshot(&self) -> Result<Snapshot> {
        let mut cache = self
            .cache
            .lock()
            .map_err(|_| anyhow::anyhow!("registry lock poisoned"))?;
        let mut snapshot = Snapshot::default();
        let mut present = Vec::new();
        for entry in fs::read_dir(&self.directory)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("js") {
                continue;
            }
            let id = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
            present.push(id.clone());
            let loaded = (|| -> Result<Script> {
                ensure!(
                    valid_id(&id) && entry.file_type()?.is_file(),
                    "script must be a regular file with a valid ID"
                );
                let mut source = String::new();
                fs::File::open(&path)?
                    .take((MAX_SCRIPT_BYTES + 1) as u64)
                    .read_to_string(&mut source)?;
                ensure!(source.len() <= MAX_SCRIPT_BYTES, "script exceeds 512 KiB");
                if cache.get(&id).is_none_or(|(old, _)| old != &source) {
                    let inspected = runner::inspect(&source, Duration::from_millis(500))
                        .and_then(|m| {
                            m.validate(&id)?;
                            Ok(m)
                        })
                        .map_err(|e| e.to_string());
                    cache.insert(id.clone(), (source.clone(), inspected));
                }
                let manifest = cache[&id].1.clone().map_err(anyhow::Error::msg)?;
                Ok(Script { manifest, source })
            })();
            match loaded {
                Ok(script) => snapshot.scripts.push(script),
                Err(error) => {
                    snapshot.errors.insert(id, error.to_string());
                }
            }
        }
        cache.retain(|id, _| present.contains(id));
        snapshot
            .scripts
            .sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
        Ok(snapshot)
    }

    pub fn install(&self, id: &str, source: String) -> Result<Manifest> {
        ensure!(valid_id(id), "invalid script ID");
        ensure!(source.len() <= MAX_SCRIPT_BYTES, "script exceeds 512 KiB");
        let manifest = runner::inspect(&source, Duration::from_millis(500))?;
        manifest.validate(id)?;
        let mut cache = self
            .cache
            .lock()
            .map_err(|_| anyhow::anyhow!("registry lock poisoned"))?;
        let path = self.directory.join(format!("{id}.js"));
        if path.symlink_metadata().is_ok_and(|meta| !meta.is_file()) {
            bail!("target is not a regular file");
        }
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos();
        let temporary = self
            .directory
            .join(format!(".{id}.{}.{nonce}.tmp", std::process::id()));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        let result = (|| -> Result<()> {
            file.write_all(source.as_bytes())?;
            file.sync_all()?;
            fs::rename(&temporary, &path)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result?;
        cache.insert(id.into(), (source, Ok(manifest.clone())));
        Ok(manifest)
    }

    pub fn remove(&self, id: &str) -> Result<bool> {
        ensure!(valid_id(id), "invalid script ID");
        let mut cache = self
            .cache
            .lock()
            .map_err(|_| anyhow::anyhow!("registry lock poisoned"))?;
        match fs::remove_file(self.directory.join(format!("{id}.js"))) {
            Ok(()) => {
                cache.remove(id);
                Ok(true)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error.into()),
        }
    }
}
