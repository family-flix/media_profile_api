use super::*;

/// Like `response`, but also reports an HTTP status (the FAKNetwork client checks it).
fn reply(value: Value, status: u16) -> Value {
    let text = if let Some(text) = value.as_str() {
        text.into()
    } else {
        value.to_string()
    };
    json!({ "text": text, "headers": [], "status": status })
}

fn categories(results: Value) -> Value {
    json!({ "results": results })
}

fn video(id: u64, title: &str) -> Value {
    json!({
        "id": id,
        "product": "fakings",
        "title": title,
        "date": "2024-01-15",
        "slug": "sample-slug",
        "categories": [{"id": 42, "title": "Fallback Category"}],
        "performers": [{
            "name": "Jane Doe",
            "profilePhoto": "jane.jpg",
            "product": "fakings",
            "slug": "jane-doe",
            "loverfansUrl": "https://loverfans.com/jane"
        }],
        "screenshot": "shot%201.jpg",
        "profile": "prof.jpg",
        "horizontalProfile": "horiz.jpg",
        "description": "A <b>sample</b> scene &amp; more",
        "filename": "fakings.24.01.15.sample-scene",
        "serie": {"slug": "milf-club", "title": "Series Fallback"}
    })
}

#[test]
fn faknetworks_fakings_scene_url_maps_tags_studio_and_cover() {
    let body = video(1, "Sample Scene");
    let result = fixture_run(
        "stash_fakings",
        "media.url",
        json!({"url": "https://www.fakings.com/en/video/sample-slug"}),
        move |url, options| {
            if url == "https://api.faknetworks.com/v1/categories?product=fakings&lang=en&page=1&take=1000" {
                return Ok(reply(categories(json!([{"id": 42, "title": "Mapped Category"}])), 200));
            }
            if url == "https://api.faknetworks.com/v1/public/videos/sample-slug?lang=en" {
                return Ok(reply(body.clone(), 200));
            }
            // Cover candidates: the screenshot 404s, the profile cover succeeds.
            if url == "https://almacen-faknetworks.b-cdn.net/videos/shot%201.jpg" {
                assert_eq!(options.method.as_deref(), Some("HEAD"));
                return Ok(reply(json!(""), 404));
            }
            if url == "https://almacen-faknetworks.b-cdn.net/videos/portada_prof.jpg" {
                assert_eq!(options.method.as_deref(), Some("HEAD"));
                return Ok(reply(json!(""), 200));
            }
            panic!("unexpected URL: {url}");
        },
    )
    .unwrap();
    assert_eq!(result["id"], "fakings.24.01.15.sample-scene");
    assert_eq!(result["source"], "stash_fakings");
    assert_eq!(result["adult"], true);
    assert_eq!(result["title"], "Sample Scene");
    assert_eq!(result["catalog_number"], "fakings.24.01.15.sample-scene");
    assert_eq!(result["overview"], "A sample scene & more");
    assert_eq!(result["release_date"], "2024-01-15");
    assert_eq!(
        result["homepage"],
        "https://fakings.com/en/video/sample-slug"
    );
    assert_eq!(
        result["poster_path"],
        "https://almacen-faknetworks.b-cdn.net/videos/portada_prof.jpg"
    );
    // Category 42 is remapped through the tag table.
    assert_eq!(result["genres"][0]["name"], "Mapped Category");
    // Serie slug `milf-club` resolves to the MILF Club studio entry.
    assert_eq!(result["production_companies"][0]["name"], "MILF Club");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
    assert_eq!(
        result["credits"]["cast"][0]["profile_path"],
        "https://almacen.fakings.com/almacen/actrices/jane.jpg"
    );
}

#[test]
fn faknetworks_fakings_search_returns_summaries() {
    let body = video(2, "Search Hit");
    let result = fixture_run(
        "stash_fakings",
        "media.search",
        json!({"keyword": "Sample Scene"}),
        move |url, _| {
            if url == "https://api.faknetworks.com/v1/categories?product=fakings&lang=en&page=1&take=1000" {
                return Ok(reply(categories(json!([])), 200));
            }
            if url.starts_with("https://api.faknetworks.com/v1/search?") {
                assert!(url.contains("product=fakings"));
                assert!(url.contains("limit=10"));
                return Ok(reply(json!({"videos": [body.clone()]}), 200));
            }
            // Search entries still fetch covers.
            if url.starts_with("https://almacen-faknetworks.b-cdn.net/") {
                return Ok(reply(json!(""), 200));
            }
            panic!("unexpected URL: {url}");
        },
    )
    .unwrap();
    let hits = result.as_array().unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["title"], "Search Hit");
    assert_eq!(hits[0]["source"], "stash_fakings");
    assert_eq!(hits[0]["adult"], true);
    assert_eq!(
        hits[0]["homepage"],
        "https://fakings.com/en/video/sample-slug"
    );
}

#[test]
fn faknetworks_pepeporn_fragment_falls_back_to_code_slug() {
    let body = json!({
        "id": 3,
        "product": "pepeporn",
        "title": "Code Scene",
        "date": "2023-05-01",
        "slug": "my-code",
        "horizontalProfile": "horiz.jpg",
        "serie": {"slug": "nuestra-primera-porno", "title": "Series Fallback"}
    });
    let result = fixture_run(
        "stash_pepeporn",
        "media.fragment",
        json!({"catalog_number": "my-code"}),
        move |url, _| {
            if url == "https://api.faknetworks.com/v1/categories?product=pepeporn&lang=en&page=1&take=1000" {
                return Ok(reply(categories(json!([])), 200));
            }
            assert_eq!(
                url,
                "https://api.faknetworks.com/v1/public/videos/my-code?lang=en"
            );
            Ok(reply(body.clone(), 200))
        },
    )
    .unwrap();
    // No filename in the payload, so the ID falls back to the homepage.
    assert_eq!(result["id"], "https://pepeporn.com/en/video/my-code");
    assert_eq!(result["catalog_number"], Value::Null);
    assert_eq!(result["title"], "Code Scene");
    assert_eq!(result["homepage"], "https://pepeporn.com/en/video/my-code");
    // Only the horizontal cover exists, so no HEAD probe is made.
    assert_eq!(
        result["poster_path"],
        "https://player.faknetworks.com/almacen/videos/listado_horizontal_horiz.jpg"
    );
    assert_eq!(result["production_companies"][0]["name"], "Our First Porn");
}
