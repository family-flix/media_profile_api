use super::*;

fn response_status(value: Value, status: u16) -> Value {
    let text = if let Some(text) = value.as_str() {
        text.into()
    } else {
        value.to_string()
    };
    json!({ "text": text, "headers": [], "status": status })
}

fn video() -> Value {
    json!({
        "id": 12345,
        "title": "Blind Date Fun",
        "posted_on": 1680688800,
        "description": "  A sample description.  ",
        "image": "https://cdn.bellesa.co/img/cover.jpg",
        "duration": 1800,
        "tags": "penetration,hot guy,brunnette,blonde",
        "access": { "plus": 1, "bellesa": 0 },
        "content_provider": [{ "name": "Bellesa Films", "handle": "bellesa-films" }],
        "performers": [{ "name": "Jane Doe" }, { "name": "John Smith" }]
    })
}

#[test]
fn bellesa_scene_url_maps_metadata() {
    let result = fixture_run(
        "stash_bellesaplus",
        "media.url",
        json!({ "url": "https://www.bellesa.co/videos/12345" }),
        |url, _| {
            assert_eq!(url, "https://www.bellesa.co/api/rest/v1/videos/12345");
            Ok(response_status(json!({ "value": video() }), 200))
        },
    )
    .unwrap();

    assert_eq!(result["source"], "stash_bellesaplus");
    assert_eq!(result["adult"], true);
    assert_eq!(result["id"], "12345");
    assert_eq!(result["catalog_number"], "12345");
    assert_eq!(result["title"], "Blind Date Fun");
    assert_eq!(result["release_date"], "2023-04-05");
    assert_eq!(result["overview"], "A sample description.");
    assert_eq!(
        result["poster_path"],
        "https://cdn.bellesa.co/img/cover.jpg"
    );
    assert_eq!(result["runtime"], 1800);
    assert_eq!(result["production_companies"][0]["name"], "Bellesa Films");
    assert_eq!(result["production_companies"][1]["name"], "Bellesa");
    assert_eq!(result["genres"][0]["name"], "Vaginal Penetration");
    assert_eq!(result["genres"][1]["name"], "Brown Hair");
    assert_eq!(result["genres"][2]["name"], "blonde");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
    assert_eq!(result["credits"]["cast"][1]["name"], "John Smith");
}

#[test]
fn bellesa_premium_402_still_returns_metadata() {
    let result = fixture_run(
        "stash_bellesaplus",
        "media.url",
        json!({ "url": "https://www.bellesaplus.co/videos/12345" }),
        |_, _| Ok(response_status(json!({ "value": video() }), 402)),
    )
    .unwrap();

    assert_eq!(result["title"], "Blind Date Fun");
    assert_eq!(result["catalog_number"], "12345");
}

#[test]
fn bellesa_rejects_free_video() {
    let mut free = video();
    free["access"] = json!({ "plus": 1, "bellesa": 1 });
    let error = fixture_run(
        "stash_bellesaplus",
        "media.url",
        json!({ "url": "https://www.bellesa.co/videos/12345" }),
        move |_, _| Ok(response_status(json!({ "value": free.clone() }), 200)),
    )
    .unwrap_err();
    assert!(error.to_string().contains("免费"), "{error}");
}

#[test]
fn bellesa_rejects_non_original_studio() {
    let mut other = video();
    other["content_provider"] = json!([{ "name": "Other Studio", "handle": "other-studio" }]);
    let error = fixture_run(
        "stash_bellesaplus",
        "media.url",
        json!({ "url": "https://www.bellesa.co/videos/12345" }),
        move |_, _| Ok(response_status(json!({ "value": other.clone() }), 200)),
    )
    .unwrap_err();
    assert!(error.to_string().contains("原创"), "{error}");
}

#[test]
fn bellesa_rejects_url_without_id() {
    let error = fixture_run(
        "stash_bellesaplus",
        "media.url",
        json!({ "url": "https://www.bellesa.co/studio-preview/foo" }),
        |_, _| panic!("must not fetch"),
    )
    .unwrap_err();
    assert!(error.to_string().contains("视频 ID"), "{error}");
}

#[test]
fn bellesa_rejects_foreign_host() {
    let error = fixture_run(
        "stash_bellesaplus",
        "media.url",
        json!({ "url": "https://example.com/videos/12345" }),
        |_, _| panic!("must not fetch"),
    )
    .unwrap_err();
    assert!(error.to_string().contains("站点"), "{error}");
}
