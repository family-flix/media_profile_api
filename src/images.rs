//! Local image cache for detail responses.
//!
//! Detail endpoints return TMDB-style image fields (`poster_path`,
//! `backdrop_path`, cast avatars, ...) that point at third-party hosts. Some of
//! those hosts refuse hot-linking or are geo-restricted, so we download each
//! referenced image once into a local directory and rewrite the field to a
//! same-origin path served by `GET /images/{file}`.
//!
//! The cache is best-effort: a download that fails leaves the original URL in
//! place, and a response is never rejected because an image could not be
//! fetched. Files are named by a deterministic hash of the source URL, so the
//! same URL always maps to the same file and is fetched at most once.

use anyhow::{Context, Result};
use serde_json::Value;
use std::{collections::BTreeMap, path::PathBuf, time::Duration};
use tokio::task::JoinSet;

/// Derived fields whose value is an image URL. `homepage` is a page link, not
/// an image, so it is intentionally excluded.
const IMAGE_KEYS: &[&str] = &[
    "poster_path",
    "backdrop_path",
    "profile_path",
    "logo_path",
    "still_path",
    "image",
];

/// Never download more than this many unique images for one response.
const MAX_IMAGES: usize = 24;
/// Downloads performed at once.
const CONCURRENCY: usize = 6;
/// Upper bound on a single image body.
const MAX_BYTES: u64 = 20 * 1024 * 1024;
/// Public prefix the localized paths are served under.
const BASE: &str = "/images";

pub struct ImageCache {
    dir: PathBuf,
    client: reqwest::Client,
}

impl ImageCache {
    pub fn new(dir: PathBuf, timeout: Duration) -> Result<Self> {
        std::fs::create_dir_all(&dir)
            .with_context(|| format!("create image cache dir {}", dir.display()))?;
        let client = reqwest::Client::builder()
            .timeout(timeout)
            .build()
            .context("build image download client")?;
        Ok(Self { dir, client })
    }

    /// Rewrites every image URL in `data` to a cached `/images/{file}` path.
    /// Best-effort: images that fail to download keep their original URL.
    pub async fn localize(&self, data: &mut Value) {
        let mut targets = Vec::new();
        collect(data, "", &mut targets);
        if targets.is_empty() {
            return;
        }
        // De-duplicate by URL and cap the number of downloads.
        let mut urls: Vec<String> = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for (_, url) in &targets {
            if seen.insert(url.clone()) && urls.len() < MAX_IMAGES {
                urls.push(url.clone());
            }
        }
        let mut cache: BTreeMap<String, String> = BTreeMap::new();
        let mut pending = Vec::new();
        for url in &urls {
            let name = key(url);
            if self.dir.join(&name).is_file() {
                cache.insert(url.clone(), name);
            } else {
                pending.push(url.clone());
            }
        }
        for chunk in pending.chunks(CONCURRENCY) {
            let mut set = JoinSet::new();
            for url in chunk {
                let client = self.client.clone();
                let url = url.clone();
                set.spawn(async move {
                    let result = download(&client, &url).await;
                    (url, result)
                });
            }
            while let Some(joined) = set.join_next().await {
                let Ok((url, Ok(bytes))) = joined else {
                    continue;
                };
                let name = key(&url);
                if self.store(&name, &bytes).await {
                    cache.insert(url, name);
                }
            }
        }
        for (ptr, url) in &targets {
            if let Some(name) = cache.get(url)
                && let Some(slot) = data.pointer_mut(ptr)
            {
                *slot = Value::String(format!("{BASE}/{name}"));
            }
        }
    }

    async fn store(&self, name: &str, bytes: &[u8]) -> bool {
        let dir = self.dir.clone();
        let name = name.to_string();
        let bytes = bytes.to_vec();
        tokio::task::spawn_blocking(move || {
            let final_path = dir.join(&name);
            let tmp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
            if std::fs::write(&tmp, &bytes).is_err() {
                return false;
            }
            // Atomic on the same filesystem, so readers never see a partial file.
            std::fs::rename(&tmp, &final_path).is_ok()
        })
        .await
        .unwrap_or(false)
    }

    /// Reads a cached image for the `GET /images/{file}` route.
    pub async fn read(&self, file: &str) -> Option<(String, Vec<u8>)> {
        if !valid_name(file) {
            return None;
        }
        let path = self.dir.join(file);
        let bytes = tokio::task::spawn_blocking(move || std::fs::read(path))
            .await
            .ok()?
            .ok()?;
        let content_type = sniff(&bytes);
        Some((content_type, bytes))
    }
}

async fn download(client: &reqwest::Client, url: &str) -> Result<Vec<u8>> {
    let response = client.get(url).send().await?;
    anyhow::ensure!(
        response.status().is_success(),
        "image status {}",
        response.status()
    );
    if let Some(len) = response.content_length() {
        anyhow::ensure!(len <= MAX_BYTES, "image too large: {len} bytes");
    }
    let bytes = response.bytes().await?;
    anyhow::ensure!(
        (bytes.len() as u64) <= MAX_BYTES,
        "image too large: {} bytes",
        bytes.len()
    );
    anyhow::ensure!(!bytes.is_empty(), "empty image body");
    Ok(bytes.to_vec())
}

/// Collects `(json_pointer, url)` pairs for image fields holding an http(s) URL.
fn collect(value: &Value, ptr: &str, out: &mut Vec<(String, String)>) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                let child = format!("{ptr}/{}", k.replace('~', "~0").replace('/', "~1"));
                if IMAGE_KEYS.contains(&k.as_str())
                    && let Value::String(url) = v
                    && is_http(url)
                {
                    out.push((child.clone(), url.clone()));
                }
                collect(v, &child, out);
            }
        }
        Value::Array(items) => {
            for (i, v) in items.iter().enumerate() {
                collect(v, &format!("{ptr}/{i}"), out);
            }
        }
        _ => {}
    }
}

fn is_http(url: &str) -> bool {
    matches!(
        reqwest::Url::parse(url),
        Ok(parsed)
            if matches!(parsed.scheme(), "http" | "https")
                && parsed.host_str().is_some()
                && parsed.username().is_empty()
                && parsed.password().is_none()
    )
}

/// Deterministic 128-bit FNV-1a of the URL, as 32 lowercase hex characters.
fn key(url: &str) -> String {
    fn fnv(seed: u64, data: &[u8]) -> u64 {
        let mut hash = seed;
        for &byte in data {
            hash ^= byte as u64;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash
    }
    format!(
        "{:016x}{:016x}",
        fnv(0xcbf2_9ce4_8422_2325, url.as_bytes()),
        fnv(0x9e37_79b9_7f4a_7c15, url.as_bytes())
    )
}

fn valid_name(file: &str) -> bool {
    file.len() == 32
        && file
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn sniff(bytes: &[u8]) -> String {
    let content_type = if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        "image/jpeg"
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) {
        "image/png"
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        "image/gif"
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else if bytes.len() >= 12
        && &bytes[4..8] == b"ftyp"
        && (&bytes[8..12] == b"avif" || &bytes[8..12] == b"avis")
    {
        "image/avif"
    } else {
        "application/octet-stream"
    };
    content_type.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tempfile::TempDir;

    #[test]
    fn key_is_deterministic_and_distinct() {
        let one = key("https://example.com/a.jpg");
        assert_eq!(one, key("https://example.com/a.jpg"));
        assert_eq!(one.len(), 32);
        assert_ne!(one, key("https://example.com/b.jpg"));
        assert!(valid_name(&one));
    }

    #[test]
    fn collect_only_image_fields() {
        let data = json!({
            "poster_path": "https://cdn/a.jpg",
            "homepage": "https://example.com/page",
            "overview": "https://not-an-image.example/x",
            "credits": {"cast": [{"name": "A", "profile_path": "https://cdn/b.jpg"}]},
            "production_companies": [{"logo_path": null, "name": "C"}]
        });
        let mut out = Vec::new();
        collect(&data, "", &mut out);
        let mut urls: Vec<&str> = out.iter().map(|(_, url)| url.as_str()).collect();
        urls.sort_unstable();
        assert_eq!(urls, ["https://cdn/a.jpg", "https://cdn/b.jpg"]);
    }

    #[test]
    fn valid_name_rejects_traversal_and_non_hex() {
        assert!(!valid_name("../etc/passwd"));
        assert!(!valid_name("ABCDEF0123456789ABCDEF0123456789"));
        assert!(!valid_name("0123456789abcdef"));
        assert!(valid_name("0123456789abcdef0123456789abcdef"));
    }

    #[test]
    fn sniff_common_formats() {
        assert_eq!(sniff(&[0xff, 0xd8, 0xff, 0xe0]), "image/jpeg");
        assert_eq!(sniff(b"\x89PNG\r\n\x1a\nxxxx"), "image/png");
        assert_eq!(sniff(b"GIF89a....."), "image/gif");
        assert_eq!(sniff(b"RIFF\0\0\0\0WEBPjunk"), "image/webp");
        assert_eq!(sniff(b"\0\0\0\0ftypavifrest"), "image/avif");
        assert_eq!(sniff(b"not-an-image"), "application/octet-stream");
    }

    #[tokio::test]
    async fn localize_rewrites_cached_images_without_network() {
        let dir = TempDir::new().unwrap();
        let cache = ImageCache::new(dir.path().to_path_buf(), Duration::from_secs(2)).unwrap();
        let url = "https://cdn.example.com/poster.jpg";
        let name = key(url);
        std::fs::write(dir.path().join(&name), [0xff, 0xd8, 0xff, 0xe0]).unwrap();

        let mut data = json!({
            "poster_path": url,
            "backdrop_path": url,
            "homepage": "https://example.com/movie/1",
            "credits": {"cast": [{"name": "A", "profile_path": url}]}
        });
        cache.localize(&mut data).await;

        let expected = format!("/images/{name}");
        assert_eq!(data["poster_path"], expected);
        assert_eq!(data["backdrop_path"], expected);
        assert_eq!(data["credits"]["cast"][0]["profile_path"], expected);
        // Non-image fields are left untouched.
        assert_eq!(data["homepage"], "https://example.com/movie/1");

        let (content_type, bytes) = cache.read(&name).await.unwrap();
        assert_eq!(content_type, "image/jpeg");
        assert_eq!(bytes, [0xff, 0xd8, 0xff, 0xe0]);
    }

    #[tokio::test]
    async fn localize_is_a_noop_without_images() {
        let dir = TempDir::new().unwrap();
        let cache = ImageCache::new(dir.path().to_path_buf(), Duration::from_secs(2)).unwrap();
        let mut data = json!({"title": "T", "homepage": "https://example.com/"});
        cache.localize(&mut data).await;
        assert_eq!(data["homepage"], "https://example.com/");
    }

    #[tokio::test]
    async fn read_rejects_unknown_files() {
        let dir = TempDir::new().unwrap();
        let cache = ImageCache::new(dir.path().to_path_buf(), Duration::from_secs(2)).unwrap();
        assert!(cache.read("../secret").await.is_none());
        assert!(
            cache
                .read("0123456789abcdef0123456789abcdef")
                .await
                .is_none()
        );
    }
}
