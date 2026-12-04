use super::*;

const SCENE_URL: &str = "https://realitylovers.com/vd/12345/morning-craving";

fn scene_payload() -> Value {
    json!({
        "contentId": 12345,
        "title": "Morning Craving VR",
        "releaseDate": "2024-05-06",
        "description": "<p>A sample scene.</p><p>Second paragraph.</p>",
        "categories": [{"name": "Romantic"}, {"name": "Outdoor"}],
        "mainImages": [{
            "perspective": "POV",
            "imgSrcSet": "https://cdn.realitylovers.com/scenes/12345/main_small.jpg 400w, https://cdn.realitylovers.com/scenes/12345/main_large.jpg 1200w"
        }],
        "starring": [{"name": "Liv Lauren", "uri": "girl/liv-lauren/678"}]
    })
}

fn performer_payload() -> Value {
    json!({
        "name": "Liv Lauren",
        "birthDay": "1995-07-04",
        "country": "USA",
        "cupSize": "34C",
        "height": 170,
        "weight": 55,
        "biography": "<p>Bio here.</p>",
        "screenshots": [{
            "galleryImgSrcSet": "https://cdn.realitylovers.com/models/678/avatar_small.jpg 300w, https://cdn.realitylovers.com/models/678/avatar_large.jpg 900w"
        }],
        "twitterLink": "https://twitter.com/liv",
        "instagramLink": ""
    })
}

#[test]
fn realitylovers_scene_url_maps_record() {
    let body = scene_payload();
    let result = fixture_run(
        "stash_realitylovers",
        "media.url",
        json!({"url": SCENE_URL}),
        move |url, options| {
            assert_eq!(
                url,
                "https://engine.realitylovers.com/content/videoDetail?contentId=12345"
            );
            assert_eq!(
                options.headers.get("Referer"),
                Some(&"https://realitylovers.com/".to_string())
            );
            assert_eq!(
                options.headers.get("Cookie"),
                Some(&"agreedToDisclaimer=true".to_string())
            );
            Ok(response(body.clone()))
        },
    )
    .unwrap();

    assert_eq!(result["source"], "stash_realitylovers");
    assert_eq!(result["adult"], true);
    assert_eq!(result["id"], "12345");
    assert_eq!(result["title"], "Morning Craving");
    assert_eq!(result["catalog_number"], "12345");
    assert_eq!(result["release_date"], "2024-05-06");
    assert_eq!(result["overview"], "A sample scene. Second paragraph.");
    assert_eq!(result["homepage"], SCENE_URL);
    assert_eq!(
        result["poster_path"],
        "https://cdn.realitylovers.com/scenes/12345/00_Main_photo_Large.jpg"
    );
    assert_eq!(result["production_companies"][0]["name"], "Reality Lovers");
    assert_eq!(result["genres"][0]["name"], "Romantic");
    assert_eq!(result["genres"][1]["name"], "Outdoor");
    assert_eq!(result["genres"][2]["name"], "Virtual Reality");
    assert_eq!(result["credits"]["cast"][0]["name"], "Liv Lauren");
}

#[test]
fn realitylovers_voyeur_perspective_adds_tags() {
    let mut body = scene_payload();
    body["mainImages"][0]["perspective"] = json!("VOYEUR");
    let result = fixture_run(
        "stash_realitylovers",
        "media.url",
        json!({"url": SCENE_URL}),
        move |_, _| Ok(response(body.clone())),
    )
    .unwrap();
    let names: Vec<&str> = result["genres"]
        .as_array()
        .unwrap()
        .iter()
        .map(|genre| genre["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"Non-POV"), "{names:?}");
    assert!(names.contains(&"Voyeur"), "{names:?}");
}

#[test]
fn realitylovers_play_girl_stories_rewrites_studio_and_urls() {
    let mut body = scene_payload();
    body["title"] = json!("Play Girl Stories VR");
    let result = fixture_run(
        "stash_realitylovers",
        "media.url",
        json!({"url": "https://realitylovers.com/vd/12345/play-girl-stories-x"}),
        move |_, _| Ok(response(body.clone())),
    )
    .unwrap();
    assert_eq!(
        result["production_companies"][0]["name"],
        "Play Girl Stories"
    );
    assert_eq!(
        result["homepage"],
        "https://playgirlstories.com/vd/12345/play-girl-stories-x"
    );
}

#[test]
fn realitylovers_search_queries_every_site() {
    let result = fixture_run(
        "stash_realitylovers",
        "media.search",
        json!({"keyword": "Morning"}),
        |url, _| {
            if url.contains("engine.realitylovers.com/content/search?") {
                return Ok(response(json!({
                    "contents": [{
                        "title": "Morning Craving",
                        "videoUri": "vd/12345/morning-craving",
                        "released": "Oct 15th 2026",
                        "actors": [{"name": "Liv Lauren", "uri": "girl/liv-lauren/678"}],
                        "mainImageSrcset": "https://cdn.realitylovers.com/a.jpg 400w, https://cdn.realitylovers.com/b.jpg 1200w",
                        "description": "<p>Scene text.</p>"
                    }]
                })));
            }
            assert!(
                url.starts_with("https://engine.")
                    && url.contains("/content/search?max=100000&page=0&pornstar=0&category=0&perspective=&sort=&s=Morning"),
                "{url}"
            );
            Ok(response(json!({"contents": []})))
        },
    )
    .unwrap();

    let scenes = result.as_array().unwrap();
    assert_eq!(scenes.len(), 1);
    assert_eq!(scenes[0]["source"], "stash_realitylovers");
    assert_eq!(scenes[0]["title"], "Morning Craving");
    assert_eq!(scenes[0]["release_date"], "2026-10-15");
    assert_eq!(
        scenes[0]["homepage"],
        "https://realitylovers.com/vd/12345/morning-craving"
    );
    assert_eq!(
        scenes[0]["poster_path"],
        "https://cdn.realitylovers.com/b.jpg"
    );
    // Search rows serialize as summaries, which drop detail-only fields (credits).
}

#[test]
fn realitylovers_fragment_resolves_by_title() {
    let body = scene_payload();
    let result = fixture_run(
        "stash_realitylovers",
        "media.fragment",
        json!({"title": "Morning Craving"}),
        move |url, _| {
            if url.contains("/content/search?") {
                if url.contains("engine.realitylovers.com") {
                    return Ok(response(json!({
                        "contents": [{
                            "title": "Morning Craving",
                            "videoUri": "vd/12345/morning-craving",
                            "released": "Oct 15th 2026",
                            "actors": []
                        }]
                    })));
                }
                return Ok(response(json!({"contents": []})));
            }
            assert_eq!(
                url,
                "https://engine.realitylovers.com/content/videoDetail?contentId=12345"
            );
            Ok(response(body.clone()))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Morning Craving");
    assert_eq!(result["catalog_number"], "12345");
    assert_eq!(result["homepage"], SCENE_URL);
}

#[test]
fn realitylovers_fragment_without_match_errors() {
    let error = fixture_run(
        "stash_realitylovers",
        "media.fragment",
        json!({"title": "Nothing Here"}),
        |_, _| Ok(response(json!({"contents": []}))),
    )
    .unwrap_err();
    assert!(error.to_string().contains("未找到"), "{error}");
}

#[test]
fn realitylovers_performer_url_maps_profile() {
    let body = performer_payload();
    let result = fixture_run(
        "stash_realitylovers",
        "performer.url",
        json!({"url": "https://realitylovers.com/girl/liv-lauren/678"}),
        move |url, _| {
            assert_eq!(
                url,
                "https://engine.realitylovers.com/content/actor?actorId=678"
            );
            Ok(response(body.clone()))
        },
    )
    .unwrap();
    assert_eq!(result["source"], "stash_realitylovers");
    assert_eq!(
        result["id"],
        "https://realitylovers.com/girl/liv-lauren/678"
    );
    assert_eq!(result["name"], "Liv Lauren");
    assert_eq!(result["gender"], "female");
    assert_eq!(result["birth_date"], "1995-07-04");
    assert_eq!(result["country"], "USA");
    assert_eq!(result["measurements"], "34C");
    assert_eq!(result["height"], 170);
    assert_eq!(result["weight"], 55);
    assert_eq!(result["overview"], "Bio here.");
    assert_eq!(
        result["image"],
        "https://cdn.realitylovers.com/models/678/avatar_large.jpg"
    );
    assert_eq!(result["urls"][0], "https://twitter.com/liv");
}

#[test]
fn realitylovers_ts_site_uses_transgender_gender() {
    let body = performer_payload();
    let result = fixture_run(
        "stash_realitylovers",
        "performer.url",
        json!({"url": "https://tsvirtuallovers.com/girl/x/678"}),
        move |_, _| Ok(response(body.clone())),
    )
    .unwrap();
    assert_eq!(result["gender"], "transgender_female");
}

#[test]
fn realitylovers_rejects_foreign_host() {
    let error = fixture_run(
        "stash_realitylovers",
        "media.url",
        json!({"url": "https://example.com/vd/12345/x"}),
        |_, _| panic!("must not fetch"),
    )
    .unwrap_err();
    assert!(error.to_string().contains("站点"), "{error}");
}

#[test]
fn realitylovers_missing_record_is_an_error() {
    let result = fixture_run(
        "stash_realitylovers",
        "media.url",
        json!({"url": SCENE_URL}),
        |_, _| Ok(response(json!(""))),
    );
    assert!(result.is_err());
}
