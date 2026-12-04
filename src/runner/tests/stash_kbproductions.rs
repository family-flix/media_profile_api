use super::*;

fn next_data(page_props: Value) -> Value {
    let document = json!({"props": {"pageProps": page_props}});
    json!(format!(
        r#"<html><head><script id="__NEXT_DATA__" type="application/json">{}</script></head><body></body></html>"#,
        serde_json::to_string(&document).unwrap()
    ))
}

fn content_scene() -> Value {
    json!({
        "id": 1,
        "site_domain": "ad4x.com",
        "title": "Sample Scene",
        "publish_date": "2023/04/05T10:11:12Z",
        "description": "<p>Hello &amp; welcome</p>",
        "seconds_duration": 1830,
        "tags": ["Tag A", "Tag B"],
        "trailer": "https://cdn.ad4x.com/sample.mp4",
        "poster_url": "https://cdn.ad4x.com/sample.jpg",
        "models_thumbs": [
            {"name": "Jane Doe", "slug": "jane-doe", "thumb": "//cdn.ad4x.com/jane.jpg"},
            {"name": "Sara Lee", "slug": "sara-lee", "thumb": "//cdn.ad4x.com/sara.jpg"}
        ]
    })
}

#[test]
fn kbproductions_content_scene_maps_page_props() {
    let result = fixture_run(
        "stash_kbproductions",
        "media.url",
        json!({"url": "https://ad4x.com/videos/sample-scene"}),
        |url, options| {
            assert_eq!(url, "https://ad4x.com/videos/sample-scene");
            assert_eq!(options.method.as_deref().unwrap_or("GET"), "GET");
            Ok(response(next_data(json!({"content": content_scene()}))))
        },
    )
    .unwrap();
    assert_eq!(result["source"], "stash_kbproductions");
    assert_eq!(result["adult"], true);
    assert_eq!(result["title"], "Sample Scene");
    assert_eq!(result["homepage"], "https://ad4x.com/videos/sample-scene");
    assert_eq!(result["release_date"], "2023-04-05");
    assert_eq!(result["overview"], "Hello & welcome");
    assert_eq!(result["runtime"], 1830);
    assert_eq!(result["poster_path"], "https://cdn.ad4x.com/sample.jpg");
    assert_eq!(result["genres"][0]["name"], "Tag A");
    assert_eq!(result["genres"][1]["name"], "Tag B");
    assert_eq!(result["production_companies"][0]["name"], "AD4X");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
    assert_eq!(
        result["credits"]["cast"][0]["profile_path"],
        "https://cdn.ad4x.com/jane.jpg"
    );
}

#[test]
fn kbproductions_tour_host_is_fetched_and_studio_falls_back_to_host() {
    let mut raw = content_scene();
    raw["site_domain"] = json!("madbrosx.com");
    let result = fixture_run(
        "stash_kbproductions",
        "media.url",
        json!({"url": "https://mariskax.com/scenes/x"}),
        move |url, _| {
            // MariskaX only serves the scene from its `tour.` subdomain.
            assert_eq!(url, "https://tour.mariskax.com/scenes/x");
            Ok(response(next_data(json!({"content": raw}))))
        },
    )
    .unwrap();
    assert_eq!(result["homepage"], "https://tour.mariskax.com/scenes/x");
    // madbrosx.com has no entry in the studio map, so the host is the name.
    assert_eq!(result["production_companies"][0]["name"], "madbrosx.com");
}

#[test]
fn kbproductions_related_scene_fragment_selects_playlist_part() {
    let mut related = content_scene();
    related["id"] = json!(999);
    related["title"] = json!("Related Part");
    let result = fixture_run(
        "stash_kbproductions",
        "media.url",
        json!({"url": "https://ad4x.com/videos/sample-scene#999"}),
        move |_, _| {
            Ok(response(next_data(json!({
                "content": {
                    "id": 1,
                    "site_domain": "ad4x.com",
                    "title": "Trailer",
                    "related_scenes": [related]
                }
            }))))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Related Part");
}

#[test]
fn kbproductions_video_scene_maps_thumbnail_host() {
    let result = fixture_run(
        "stash_kbproductions",
        "media.url",
        json!({"url": "https://nyseedxxx.com/video/abc"}),
        |url, _| {
            assert_eq!(url, "https://nyseedxxx.com/video/abc");
            Ok(response(next_data(json!({
                "video": {
                    "title": "Video Scene",
                    "createdAt": "2022-01-02T00:00:00Z",
                    "description": "Plain text",
                    "duration": "1:02:03",
                    "thumbnail": {"url": "https://api.nyseedxxx.com/t.jpg"},
                    "performers": [{"name": "Jane Doe", "avatar": "https://api.nyseedxxx.com/a.jpg"}],
                    "categories": [{"name": "Cat"}]
                }
            }))))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Video Scene");
    assert_eq!(result["release_date"], "2022-01-02");
    assert_eq!(result["runtime"], 3723);
    // The thumbnail CDN host identifies the studio via the shared studio map.
    assert_eq!(result["production_companies"][0]["name"], "NYSeed");
    assert_eq!(
        result["credits"]["cast"][0]["profile_path"],
        "https://api.nyseedxxx.com/a.jpg"
    );
    assert_eq!(result["genres"][0]["name"], "Cat");
}

#[test]
fn kbproductions_performer_reads_model_stats() {
    let result = fixture_run(
        "stash_kbproductions",
        "performer.url",
        json!({"url": "https://ad4x.com/models/jane-doe"}),
        |url, _| {
            assert_eq!(url, "https://ad4x.com/models/jane-doe");
            Ok(response(next_data(json!({
                "model": {
                    "Name": "Jane Doe",
                    "Slug": "jane-doe",
                    "Gender": "Female",
                    "Thumb": "//cdn.ad4x.com/jane.jpg",
                    "Bio": "<b>Bio</b> text",
                    "Birthdate": "1990-05-06",
                    "Measurements": "34|24|35",
                    "Eyes": "Blue",
                    "Ethnicity": "Caucasian",
                    "Height": "5'6\"",
                    "Weight": "130 lbs",
                    "Hair": "Brown",
                    "Born": "Los Angeles, CA",
                    "Twitter": "@jane",
                    "Instagram": "@janeig",
                    "Site_Domain": "ad4x.com"
                }
            }))))
        },
    )
    .unwrap();
    assert_eq!(result["source"], "stash_kbproductions");
    assert_eq!(result["name"], "Jane Doe");
    assert_eq!(result["gender"], "female");
    assert_eq!(result["height"], 168);
    assert_eq!(result["weight"], 59);
    assert_eq!(result["measurements"], "34-24-35");
    assert_eq!(result["eye_color"], "Blue");
    assert_eq!(result["ethnicity"], "Caucasian");
    assert_eq!(result["hair_color"], "Brown");
    assert_eq!(result["birth_date"], "1990-05-06");
    assert_eq!(result["country"], "USA");
    assert_eq!(result["overview"], "Bio text");
    assert_eq!(result["image"], "https://cdn.ad4x.com/jane.jpg");
    let urls: Vec<_> = result["urls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| u.as_str().unwrap())
        .collect();
    assert_eq!(
        urls,
        [
            "https://ad4x.com/models/jane-doe",
            "https://twitter.com/jane",
            "https://www.instagram.com/janeig"
        ]
    );
}

#[test]
fn kbproductions_performer_reads_girl_data_and_girl_path() {
    let result = fixture_run(
        "stash_kbproductions",
        "performer.url",
        json!({"url": "https://jamie-young.com/girls/jane"}),
        |url, _| {
            assert_eq!(url, "https://jamie-young.com/girls/jane");
            Ok(response(next_data(json!({
                "girl": {"data": [{"name": "Jane", "slug": "jane", "site_domain": "jamie-young.com"}]}
            }))))
        },
    )
    .unwrap();
    assert_eq!(result["name"], "Jane");
    // jamie-young.com addresses its models under /girls.
    assert_eq!(result["urls"][0], "https://jamie-young.com/girls/jane");
}

#[test]
fn kbproductions_performer_without_name_is_an_error() {
    let result = fixture_run(
        "stash_kbproductions",
        "performer.url",
        json!({"url": "https://ad4x.com/models/nobody"}),
        |_, _| Ok(response(next_data(json!({"model": {"slug": "nobody"}})))),
    );
    assert!(result.is_err());
}

#[test]
fn kbproductions_rejects_foreign_host() {
    let result = fixture_run(
        "stash_kbproductions",
        "media.url",
        json!({"url": "https://example.com/videos/sample"}),
        |_, _| panic!("no fetch expected for a foreign host"),
    );
    assert!(result.is_err());
}
