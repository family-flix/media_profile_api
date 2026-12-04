use super::*;

const SCENE_URL: &str = "https://www.milfvr.com/scene/sample-scene-1234";
const HOME_URL: &str = "https://milfvr.com";
const SEARCH_URL: &str = "https://www.milfvr.com/search/suggest.json?group=yes&q=Sample%20Scene";

fn scene_page() -> String {
    r##"<html>
<head>
  <link rel="canonical" href="https://www.milfvr.com/scene/sample-scene-1234">
  <meta property="og:image" content="https://cdns-i.milfvr.com/foo/medium.jpg">
</head>
<body>
  <div class="detail__header detail__header-lg"><h1>Sample Scene</h1></div>
  <div class="detail">
    <span class="detail__date">5 April, 2023</span>
    <div class="tag-list__body"><a href="/tag/a">Tag A</a><a href="/tag/b">Tag B</a></div>
  </div>
  <div class="detail__txt detail__txt-show_lg">First part </div>
  <span class="more__body">and more</span>
  <div class="detail__inf detail__inf-align_right">
    <div class="detail__models"><a href="/model/jane">Jane Doe</a></div>
  </div>
</body>
</html>"##
        .to_string()
}

#[test]
fn milfvr_search_maps_movie_hits_and_sends_csrf() {
    let result = fixture_run(
        "stash_milfvr",
        "media.search",
        json!({"keyword": "Sample Scene", "page": 1}),
        |url, options| {
            if url == HOME_URL {
                return Ok(json!({
                    "text": "<html></html>",
                    "headers": [["set-cookie", "csrfst=tok123; Path=/; HttpOnly"]],
                    "status": 200,
                }));
            }
            assert_eq!(url, SEARCH_URL);
            assert_eq!(
                options.headers.get("x-csrf-token"),
                Some(&"tok123".to_string())
            );
            assert_eq!(
                options.headers.get("Cookie"),
                Some(&"csrfst=tok123".to_string())
            );
            Ok(response(json!([
                {"icon": "movie", "label": "Sample Scene", "url": "/scene/sample-scene-1234"},
                {"icon": "tag", "label": "ignored", "url": "/tag/ignored"},
            ])))
        },
    )
    .unwrap();

    let rows = result.as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["source"], "stash_milfvr");
    assert_eq!(rows[0]["adult"], true);
    assert_eq!(rows[0]["media_type"], "video");
    assert_eq!(rows[0]["title"], "Sample Scene");
    // `sceneByName` builds result URLs on the bare host, matching upstream.
    assert_eq!(
        rows[0]["homepage"],
        "https://milfvr.com/scene/sample-scene-1234"
    );
    assert_eq!(
        rows[0]["poster_path"],
        "https://images.povr.com/general/1/1234/1234/cover/large.webp"
    );
}

#[test]
fn milfvr_search_works_without_csrf_cookie() {
    let result = fixture_run(
        "stash_milfvr",
        "media.search",
        json!({"keyword": "Sample Scene"}),
        |url, options| {
            if url == HOME_URL {
                return Ok(json!({"text": "<html></html>", "headers": [], "status": 200}));
            }
            assert_eq!(url, SEARCH_URL);
            assert!(!options.headers.contains_key("x-csrf-token"));
            Ok(response(json!([
                {"icon": "movie", "label": "Sample Scene", "url": "/scene/sample-scene-1234"},
            ])))
        },
    )
    .unwrap();
    assert_eq!(result.as_array().unwrap().len(), 1);
}

#[test]
fn milfvr_search_empty_keyword_returns_empty_without_fetching() {
    let result = fixture_run(
        "stash_milfvr",
        "media.search",
        json!({"keyword": "  "}),
        |_, _| panic!("must not fetch"),
    )
    .unwrap();
    assert!(result.as_array().unwrap().is_empty());
}

#[test]
fn milfvr_scene_url_maps_fields() {
    let page = scene_page();
    let result = fixture_run(
        "stash_milfvr",
        "media.url",
        json!({"url": SCENE_URL}),
        move |url, _| {
            assert_eq!(url, SCENE_URL);
            Ok(response(Value::String(page.clone())))
        },
    )
    .unwrap();

    assert_eq!(result["source"], "stash_milfvr");
    assert_eq!(result["adult"], true);
    assert_eq!(result["title"], "Sample Scene");
    assert_eq!(result["homepage"], SCENE_URL);
    assert_eq!(result["release_date"], "2023-04-05");
    assert_eq!(result["overview"], "First part and more");
    assert_eq!(
        result["poster_path"],
        "https://images.povr.com/mvr/foo/large.jpg"
    );
    assert_eq!(result["production_companies"][0]["name"], "MilfVR");
    assert_eq!(result["genres"][0]["name"], "Tag A");
    assert_eq!(result["genres"][1]["name"], "Tag B");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
}

#[test]
fn milfvr_scene_url_maps_sister_studio() {
    let page = scene_page().replace("www.milfvr.com", "www.wankzvr.com");
    let page = page.replace("cdns-i.milfvr.com", "cdns-i.wankzvr.com");
    let result = fixture_run(
        "stash_milfvr",
        "media.url",
        json!({"url": "https://www.wankzvr.com/scene/sample-scene-1234"}),
        move |_, _| Ok(response(Value::String(page.clone()))),
    )
    .unwrap();
    assert_eq!(result["production_companies"][0]["name"], "WankzVR");
    assert_eq!(
        result["poster_path"],
        "https://images.povr.com/wvr/foo/large.jpg"
    );
}

#[test]
fn milfvr_scene_url_missing_title_errors() {
    let error = fixture_run(
        "stash_milfvr",
        "media.url",
        json!({"url": SCENE_URL}),
        |_, _| {
            Ok(response(Value::String(
                "<html><body>no title</body></html>".to_string(),
            )))
        },
    )
    .unwrap_err();
    assert!(error.to_string().contains("场景标题"), "{error}");
}

#[test]
fn milfvr_rejects_foreign_host() {
    let error = fixture_run(
        "stash_milfvr",
        "media.url",
        json!({"url": "https://example.com/scene/sample"}),
        |_, _| panic!("must not fetch"),
    )
    .unwrap_err();
    assert!(error.to_string().contains("domain"), "{error}");
}
