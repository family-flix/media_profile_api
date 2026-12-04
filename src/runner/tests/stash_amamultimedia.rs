use super::*;

#[test]
fn ama_scene_url_maps_details() {
    let payload = json!({
        "title": "Anal Scene",
        "cachedSlug": "Some-Scene",
        "releasedAt": "2024-03-05T00:00:00.000Z",
        "description": "  Desc here  ",
        "posterUrl": "https://cdn.anal4k.com/poster.jpg?token=x",
        "thumbUrl": null,
        "thumbUrls": ["https://cdn.anal4k.com/t.jpg"],
        "tags": ["big_tits", "Anal"],
        "actors": [{"name": "Ava", "gender": "girl"}],
        "site": {"slug": "anal-4k"},
        "sponsor": {"name": "Fuck You Cash", "cachedSlug": "anal4k"},
    });
    let result = fixture_run(
        "stash_amamultimedia",
        "media.url",
        json!({"url": "https://anal4k.com/video/some-scene"}),
        move |url, options| {
            assert_eq!(url, "https://anal4k.com/api/releases/some-scene");
            assert_eq!(
                options.headers.get("x-site"),
                Some(&"anal4k.com".to_string())
            );
            Ok(response(payload.clone()))
        },
    )
    .unwrap();
    assert_eq!(result["id"], "Some-Scene");
    assert_eq!(result["source"], "stash_amamultimedia");
    assert_eq!(result["adult"], true);
    assert_eq!(result["title"], "Anal Scene");
    assert_eq!(result["overview"], "Desc here");
    assert_eq!(result["release_date"], "2024-03-05");
    assert_eq!(result["poster_path"], "https://cdn.anal4k.com/poster.jpg");
    assert_eq!(result["homepage"], "https://anal4k.com/video/Some-Scene");
    assert_eq!(result["production_companies"][0]["name"], "Anal 4K");
    let genres = result["genres"].as_array().unwrap();
    let names: Vec<_> = genres.iter().map(|g| g["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["big tits", "Anal"]);
    assert_eq!(result["credits"]["cast"][0]["name"], "Ava");
}

#[test]
fn ama_cross_listed_gay_room_uses_network_url() {
    let payload = json!({
        "title": "Bait Scene",
        "cachedSlug": "bait-scene",
        "releasedAt": "2022-07-01",
        "tags": [],
        "actors": [],
        "site": {"slug": "bathhousebait"},
        "sponsor": {"name": "Gay Room", "cachedSlug": "gayroom"},
    });
    let result = fixture_run(
        "stash_amamultimedia",
        "media.url",
        json!({"url": "https://bathhousebait.com/video/bait-scene"}),
        move |url, _| {
            assert_eq!(url, "https://bathhousebait.com/api/releases/bait-scene");
            Ok(response(payload.clone()))
        },
    )
    .unwrap();
    // Gay Room cross-posts under the network host first.
    assert_eq!(result["homepage"], "https://gayroom.com/video/bait-scene");
    assert_eq!(result["production_companies"][0]["name"], "Bath House Bait");
}

#[test]
fn ama_sponsor_fallback_and_image_selection() {
    let payload = json!({
        "title": "Sponsored",
        "cachedSlug": "sponsored",
        "releasedAt": "2021-01-02T03:04:05Z",
        "posterUrl": "https://cdn.example.com",
        "thumbUrl": null,
        "thumbUrls": ["https://cdn.example.com/a.jpg?x=1"],
        "tags": ["Solo"],
        "actors": [{"name": "Bea", "gender": "girl"}],
        "site": {"slug": "unknown-site"},
        "sponsor": {"name": "Porn Pros", "cachedSlug": "pornpros"},
    });
    let result = fixture_run(
        "stash_amamultimedia",
        "media.url",
        json!({"url": "https://povd.com/video/sponsored"}),
        move |url, _| {
            assert_eq!(url, "https://povd.com/api/releases/sponsored");
            Ok(response(payload.clone()))
        },
    )
    .unwrap();
    // The bare CDN host is skipped in favour of the thumbnail.
    assert_eq!(result["poster_path"], "https://cdn.example.com/a.jpg");
    assert_eq!(result["homepage"], "https://pornpros.com/video/sponsored");
    assert_eq!(result["production_companies"][0]["name"], "Porn Pros");
}

#[test]
fn ama_missing_title_is_an_error() {
    let payload = json!({"title": null, "cachedSlug": "x", "site": {"slug": "anal-4k"}});
    let result = fixture_run(
        "stash_amamultimedia",
        "media.url",
        json!({"url": "https://anal4k.com/video/x"}),
        move |url, _| {
            assert_eq!(url, "https://anal4k.com/api/releases/x");
            Ok(response(payload.clone()))
        },
    );
    assert!(result.is_err());
}

#[test]
fn ama_rejects_foreign_host() {
    let result = fixture_run(
        "stash_amamultimedia",
        "media.url",
        json!({"url": "https://example.com/video/1/x"}),
        |_, _| panic!("no fetch expected for a foreign host"),
    );
    assert!(result.is_err());
}
