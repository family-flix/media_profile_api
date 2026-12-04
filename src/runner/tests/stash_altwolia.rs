use super::*;

/// Homepage HTML exposing the Algolia app/key via `window.env`.
fn env_html(app: &str, key: &str) -> Value {
    json!({
        "text": format!(
            "<html><script>window.env = {{\"api\":{{\"algolia\":{{\"applicationID\":\"{app}\",\"apiKey\":\"{key}\"}}}}}};</script></html>"
        ),
        "headers": []
    })
}

/// A scene hit in the shape the Altwolia `all_scenes` index returns.
fn scene(id: u64, title: &str, sitename: &str, url_title: &str, available: Value) -> Value {
    json!({
        "clip_id": id,
        "title": title,
        "description": "A <b>sample</b> scene.",
        "url_title": url_title,
        "sitename": sitename,
        "availableOnSite": available,
        "release_date": "2024-01-15",
        "pictures": {"nsfw": {"top": {"full": "/sample.jpg"}}},
        "studio_name": "Sample Studio",
        "length": 1800,
        "categories": [{"name": "Blond"}],
        "content_tags": ["Tag A"],
        "actors": [{
            "name": "Jane Doe",
            "gender": "female",
            "url_name": "jane-doe",
            "actor_id": 42
        }],
        "directors": [{"name": "John Director"}]
    })
}

/// Routes the Algolia query for a single script to a canned body.
fn algolia_body(hits: Vec<Value>) -> Value {
    let nb = hits.len();
    response(json!({"hits": hits, "nbHits": nb}))
}

#[test]
fn altwolia_adulttime_scene_url_rewrites_members_url() {
    let hit = scene(
        123,
        "Sample Scene",
        "girlsway",
        "sample-scene",
        json!(["girlsway"]),
    );
    let result = fixture_run(
        "stash_adulttime",
        "media.url",
        json!({"url": "https://www.girlsway.com/en/video/girlsway/sample-scene/123"}),
        move |url, _| {
            if url == "https://www.girlsway.com" {
                return Ok(env_html("APPID", "KEY"));
            }
            assert_eq!(
                url,
                "https://APPID-dsn.algolia.net/1/indexes/all_scenes/query"
            );
            Ok(algolia_body(vec![hit.clone()]))
        },
    )
    .unwrap();
    assert_eq!(result["id"], "123");
    assert_eq!(result["source"], "stash_adulttime");
    assert_eq!(result["adult"], true);
    assert_eq!(result["title"], "Sample Scene");
    // Public URL is prepended ahead of the rewritten members.adulttime.com URL.
    assert_eq!(
        result["homepage"],
        "https://www.girlsway.com/en/video/girlsway/sample-scene/123"
    );
    assert_eq!(
        result["poster_path"],
        "https://images03-fame.gammacdn.com/movies/sample.jpg"
    );
    assert_eq!(result["production_companies"][0]["name"], "Sample Studio");
}

#[test]
fn altwolia_bskow_appends_scene_number_when_title_matches_movie() {
    let mut hit = scene(
        55,
        "Sample Movie",
        "bskow",
        "sample-movie",
        json!(["bskow"]),
    );
    hit["movie_title"] = json!("Sample Movie");
    hit["clip_path"] = json!("/media/sample_2");
    let result = fixture_run(
        "stash_bskow",
        "media.url",
        json!({"url": "https://www.bskow.com/en/video/bskow/sample-movie/55"}),
        move |url, _| {
            if url == "https://www.bskow.com" {
                return Ok(env_html("APPID", "KEY"));
            }
            assert_eq!(
                url,
                "https://APPID-dsn.algolia.net/1/indexes/all_scenes/query"
            );
            Ok(algolia_body(vec![hit.clone()]))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Sample Movie, Scene 2");
}

#[test]
fn altwolia_wicked_prefers_partner_channel_studio() {
    let mut hit = scene(
        77,
        "Sample Movie",
        "wicked",
        "sample-movie",
        json!(["wicked"]),
    );
    hit["movie_title"] = json!("Sample Movie");
    hit["clip_path"] = json!("/media/sample_3");
    hit["channels"] = json!([{"id": "wkhardx", "name": "HardX", "type": "Partner Channel"}]);
    let result = fixture_run(
        "stash_wicked",
        "media.url",
        json!({"url": "https://www.wicked.com/en/video/wicked/sample-movie/77"}),
        move |url, _| {
            if url == "https://www.wicked.com" {
                return Ok(env_html("APPID", "KEY"));
            }
            assert_eq!(
                url,
                "https://APPID-dsn.algolia.net/1/indexes/all_scenes/query"
            );
            Ok(algolia_body(vec![hit.clone()]))
        },
    )
    .unwrap();
    // Partner channel replaces the indexed studio name.
    assert_eq!(result["production_companies"][0]["name"], "HardX");
    // Wicked appends the scene number with a " - " separator.
    assert_eq!(result["title"], "Sample Movie - Scene 3");
}

#[test]
fn altwolia_openlife_adds_own_site_url_for_retired_site() {
    // `availableOnSite` is empty so the shared client cannot build URLs; the
    // retired-site postprocess falls back to the network's own URL builder.
    let hit = scene(
        123,
        "Sample Scene",
        "ashleyfires",
        "sample-scene",
        json!([]),
    );
    let result = fixture_run(
        "stash_openlife",
        "media.url",
        json!({"url": "https://www.openlife.com/en/video/ashleyfires/sample-scene/123"}),
        move |url, _| {
            if url == "https://www.openlife.com" {
                return Ok(env_html("APPID", "KEY"));
            }
            assert_eq!(
                url,
                "https://APPID-dsn.algolia.net/1/indexes/all_scenes/query"
            );
            Ok(algolia_body(vec![hit.clone()]))
        },
    )
    .unwrap();
    assert_eq!(
        result["homepage"],
        "https://www.openlife.com/en/video/ashleyfires/sample-scene/123"
    );
}

#[test]
fn altwolia_playboytv_builds_title_and_episode_urls() {
    let mut hit = scene(999, "Episode One", "playboytv", "ep-one", json!([]));
    hit["serie_name"] = json!("Playboy");
    hit["movie_title"] = json!("Movie");
    hit["multicontent_data"] = json!({
        "nsfw": [{"name": "contentHero", "file": "abc/hero.jpg"}]
    });
    let result = fixture_run(
        "stash_playboytv",
        "media.url",
        json!({"url": "https://www.playboytv.com/en/episode/playboytv/ep-one/999"}),
        move |url, _| {
            if url == "https://www.playboytv.com" {
                return Ok(env_html("APPID", "KEY"));
            }
            assert_eq!(
                url,
                "https://APPID-dsn.algolia.net/1/indexes/all_scenes/query"
            );
            Ok(algolia_body(vec![hit.clone()]))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Playboy - Movie, Episode One");
    assert_eq!(
        result["homepage"],
        "https://www.playboytv.com/en/episode/playboytv/ep-one/999"
    );
    assert_eq!(
        result["poster_path"],
        "https://transform.gammacdn.com/media/abc/hero.jpg"
    );
}

#[test]
fn altwolia_virtualrealporn_search_reads_shared_index() {
    // Only the VirtualRealPorn index returns a hit; the other network sites are
    // empty, exercising the per-site index fan-out.
    let hit = json!({
        "objectID": "1001",
        "title": "VR Sample",
        "url_slug": "vr-sample",
        "published_at": "2024-02-01T00:00:00Z",
        "duration": 1500,
        "cover_url": "https://cdn.example/cover.jpg",
        "categories": ["Blond"],
        "actors": [{"name": "Jane Doe", "slug": "jane-doe"}]
    });
    let result = fixture_run(
        "stash_virtualrealporn",
        "media.search",
        json!({"keyword": "VR Sample"}),
        move |url, _| {
            if url == "https://virtualrealporn.com" {
                return Ok(json!({
                    "text": "<html data-algolia-app-id=\"VRPAPP\" data-algolia-search-key=\"VRPKEY\"></html>",
                    "headers": []
                }));
            }
            if url.contains("/vrn_virtualrealporn_videos/") {
                return Ok(algolia_body(vec![hit.clone()]));
            }
            // Every other network site shares the app but has its own index.
            assert!(url.starts_with("https://VRPAPP-dsn.algolia.net/1/indexes/vrn_"), "{url}");
            Ok(algolia_body(Vec::new()))
        },
    )
    .unwrap();
    let first = &result[0];
    assert_eq!(first["id"], "1001");
    assert_eq!(first["title"], "VR Sample");
    assert_eq!(
        first["homepage"],
        "https://virtualrealporn.com/vr-porn-video/vr-sample/"
    );
    assert_eq!(first["release_date"], "2024-02-01");
    assert_eq!(first["adult"], true);
    assert_eq!(first["poster_path"], "https://cdn.example/cover.jpg");
}
