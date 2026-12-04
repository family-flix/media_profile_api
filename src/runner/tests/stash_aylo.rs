use super::*;

/// Builds the body `site-api.project1service.com` returns under `result`.
fn release(id: u64, title: &str, brand: &str, studio: &str, network: &str) -> Value {
    json!({
        "result": {
            "type": "scene",
            "id": id,
            "title": title,
            "dateReleased": "2024-01-15T12:00:00Z",
            "brand": brand,
            "description": "A <b>sample</b> scene.",
            "images": {"poster": [{"xx": {"url": "https://images.example/poster.jpg/m=abc"}}]},
            "actors": [{
                "name": "Jane Doe",
                "gender": "female",
                "images": {"master_profile": {"1": {"xx": {"url": "https://images.example/jane.jpg"}}}}
            }],
            "tags": [{"id": 126, "name": "Blond"}],
            "videos": {"mediabook": {"length": 1800}},
            "collections": [{"name": studio}],
            "brandMeta": {"displayName": network}
        }
    })
}

fn token_response() -> Value {
    json!({
        "text": "<html></html>",
        "headers": [["set-cookie", "instance_token=tok123; path=/; Secure"]]
    })
}

#[test]
fn aylo_babes_scene_url_discovers_token_and_maps_scene() {
    let body = release(123, "Sample Scene", "babes", "Babes", "Babes");
    let result = fixture_run(
        "stash_babes",
        "media.url",
        json!({"url": "https://www.babes.com/scene/123/sample-scene"}),
        move |url, options| {
            if url == "https://www.babes.com" {
                return Ok(token_response());
            }
            assert_eq!(url, "https://site-api.project1service.com/v2/releases/123");
            assert_eq!(options.headers["Instance"], "tok123");
            assert_eq!(options.headers["Origin"], "https://babes");
            Ok(response(body.clone()))
        },
    )
    .unwrap();
    assert_eq!(result["id"], "123");
    assert_eq!(result["source"], "stash_babes");
    assert_eq!(result["adult"], true);
    assert_eq!(result["media_type"], "video");
    assert_eq!(result["title"], "Sample Scene");
    assert_eq!(result["catalog_number"], "123");
    assert_eq!(result["overview"], "A sample scene.");
    assert_eq!(result["release_date"], "2024-01-15");
    assert_eq!(result["runtime"], 1800);
    // Full-size image: `?m=` marker stripped.
    assert_eq!(result["poster_path"], "https://images.example/poster.jpg");
    assert_eq!(
        result["homepage"],
        "https://www.babes.com/scene/123/sample-scene"
    );
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
    assert_eq!(
        result["credits"]["cast"][0]["profile_path"],
        "https://images.example/jane.jpg"
    );
    // Tag 126 is remapped to its gender-specific label.
    assert_eq!(result["genres"][0]["name"], "Blond Hair (Female)");
    assert_eq!(result["production_companies"][0]["name"], "Babes");
}

#[test]
fn aylo_babes_fragment_search_matches_by_title_similarity() {
    let body = release(456, "Exact Match Scene", "babes", "Babes", "Babes");
    let result = fixture_run(
        "stash_babes",
        "media.fragment",
        json!({"title": "Exact Match Scene"}),
        move |url, _| {
            if url == "https://www.babes.com" {
                return Ok(token_response());
            }
            assert!(url.starts_with(
                "https://site-api.project1service.com/v2/releases?search=Exact%20Match%20Scene"
            ));
            Ok(response(json!({"result": [body["result"].clone()]})))
        },
    )
    .unwrap();
    assert_eq!(result["id"], "456");
    assert_eq!(result["title"], "Exact Match Scene");
}

#[test]
fn aylo_brazzers_url_applies_scene_and_studio_postprocess() {
    let body = release(123, "Sample Scene", "brazzers", "JugFuckers", "Brazzers");
    let result = fixture_run(
        "stash_brazzers",
        "media.url",
        json!({"url": "https://www.brazzers.com/scene/123/sample-scene"}),
        move |url, _| {
            if url == "https://www.brazzers.com" {
                return Ok(token_response());
            }
            assert_eq!(url, "https://site-api.project1service.com/v2/releases/123");
            Ok(response(body.clone()))
        },
    )
    .unwrap();
    // `/scene/` is rewritten to `/video/` for the Brazzers network.
    assert_eq!(
        result["homepage"],
        "https://www.brazzers.com/video/123/sample-scene"
    );
    // `JugFuckers` is renamed to `Jug Fuckers` via the studio map.
    assert_eq!(result["production_companies"][0]["name"], "Jug Fuckers");
}

#[test]
fn aylo_mofos_gallery_url_redirects_studio_domain() {
    let body = release(789, "Sample Scene", "mofos", "I Know That Girl", "Mofos");
    let result = fixture_run(
        "stash_mofos",
        "gallery.url",
        json!({"url": "https://www.mofos.com/scene/789/sample-scene"}),
        move |url, _| {
            if url == "https://www.mofos.com" {
                return Ok(token_response());
            }
            assert_eq!(url, "https://site-api.project1service.com/v2/releases/789");
            Ok(response(body.clone()))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Sample Scene");
    assert_eq!(result["studio"], "I Know That Girl");
    // The I Know That Girl collection is served from its own domain.
    assert_eq!(
        result["homepage"],
        "https://www.iknowthatgirl.com/scene/789/sample-scene"
    );
}
