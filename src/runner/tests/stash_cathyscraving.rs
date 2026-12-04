use super::*;

const SCENE_URL: &str = "https://www.cathyscraving.com/members/scene.php?id=5";

const SCENE: &str = r##"<html><body>
<a href="/index.html">SCENE INDEX</a>
<iframe src="/members/iframe-42.html"></iframe>
<span class="description">A sample description.</span>
<span class="keywords"><a href="/categories/1.html">Tag A</a><a href="/categories/2.html">Tag B</a></span>
<a href="/members/girls+guys/cathy.html">Cathy</a>
<a href="/members/girls+guys/dick.html">Dick</a>
<a href="/members/girls+guys/girls.html">All girls</a>
</body></html>"##;

const FRAME: &str = r#"<html><body><span class="scene">Scene 123</span><span class="title">Sample Title</span></body></html>"#;

fn index(added: &str) -> String {
    format!(
        r#"<html><body><table>
<tr><td><span>Added - <b>{added}</b></span></td></tr>
<tr><td><a href="{SCENE_URL}">View Scene</a></td></tr>
</table></body></html>"#
    )
}

#[test]
fn cathyscraving_scene_url_maps_metadata() {
    let index_html = index("04-05-2023");
    let result = fixture_run(
        "stash_cathyscraving",
        "media.url",
        json!({ "url": SCENE_URL, "config": { "cookie": "member=1" } }),
        move |url, options| {
            assert_eq!(options.headers.get("Cookie"), Some(&"member=1".to_string()));
            if url.ends_with("/members/iframe-42.html") {
                Ok(response(FRAME.into()))
            } else if url.ends_with("/index.html") {
                Ok(response(index_html.clone().into()))
            } else if url == SCENE_URL {
                Ok(response(SCENE.into()))
            } else {
                panic!("unexpected url {url}")
            }
        },
    )
    .unwrap();

    assert_eq!(result["source"], "stash_cathyscraving");
    assert_eq!(result["adult"], true);
    assert_eq!(result["id"], "123");
    assert_eq!(result["catalog_number"], "123");
    assert_eq!(result["title"], "Scene 123: Sample Title");
    assert_eq!(result["release_date"], "2023-04-05");
    assert_eq!(result["overview"], "A sample description.");
    assert_eq!(result["production_companies"][0]["name"], "Cathy's Craving");
    assert_eq!(result["genres"][0]["name"], "Tag A");
    assert_eq!(result["genres"][1]["name"], "Tag B");
    assert_eq!(result["credits"]["cast"][0]["name"], "Cathy Craving");
    assert_eq!(result["credits"]["cast"][1]["name"], "Dick James");
    assert_eq!(result["credits"]["cast"].as_array().unwrap().len(), 2);
}

#[test]
fn cathyscraving_month_only_date_is_omitted() {
    let index_html = index("April 2023").replace("Added - ", "When - ");
    let result = fixture_run(
        "stash_cathyscraving",
        "media.url",
        json!({ "url": SCENE_URL, "config": { "cookie": "member=1" } }),
        move |url, _| {
            if url.ends_with("/members/iframe-42.html") {
                Ok(response(FRAME.into()))
            } else if url.ends_with("/index.html") {
                Ok(response(index_html.clone().into()))
            } else {
                Ok(response(SCENE.into()))
            }
        },
    )
    .unwrap();

    assert_eq!(result["title"], "Scene 123: Sample Title");
    assert!(result["release_date"].is_null());
}

#[test]
fn cathyscraving_missing_index_keeps_scene() {
    let result = fixture_run(
        "stash_cathyscraving",
        "media.url",
        json!({ "url": SCENE_URL, "config": { "cookie": "member=1" } }),
        |url, _| {
            if url.ends_with("/members/iframe-42.html") {
                Ok(response(FRAME.into()))
            } else if url.ends_with("/index.html") {
                Err(anyhow::anyhow!("upstream returned HTTP 500"))
            } else {
                Ok(response(SCENE.into()))
            }
        },
    )
    .unwrap();

    assert_eq!(result["title"], "Scene 123: Sample Title");
    assert!(result["release_date"].is_null());
}

#[test]
fn cathyscraving_requires_cookie_config() {
    let error = fixture_run(
        "stash_cathyscraving",
        "media.url",
        json!({ "url": SCENE_URL }),
        |_, _| panic!("must not fetch"),
    )
    .unwrap_err();
    assert!(error.to_string().contains("Cookie"), "{error}");
}

#[test]
fn cathyscraving_rejects_missing_title() {
    let error = fixture_run(
        "stash_cathyscraving",
        "media.url",
        json!({ "url": SCENE_URL, "config": { "cookie": "member=1" } }),
        |_, _| {
            Ok(response(
                "<html><body><p>No iframe here</p></body></html>".into(),
            ))
        },
    )
    .unwrap_err();
    assert!(error.to_string().contains("未找到"), "{error}");
}

#[test]
fn cathyscraving_rejects_foreign_host() {
    let error = fixture_run(
        "stash_cathyscraving",
        "media.url",
        json!({ "url": "https://example.com/members/scene.php?id=5" }),
        |_, _| panic!("must not fetch"),
    )
    .unwrap_err();
    assert!(error.to_string().contains("站点"), "{error}");
}
