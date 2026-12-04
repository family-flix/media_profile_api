use super::*;

const SCENE_URL: &str = "https://www.analvids.com/watch/12345/sample-scene";
const BUSTY_URL: &str = "https://bustyworld.com/watch/67890/busty-scene";
const MODEL_URL: &str = "https://www.analvids.com/model/jane-doe";

fn scene_page() -> String {
    r#"<html>
<head><title>AB123 - Sample Scene Title - AnalVids</title></head>
<body>
  <h1 class="watch__title"><a href="/model/jane-doe">Jane Doe</a><a href="/model/sara-lee">Sara Lee</a></h1>
  <i class="bi bi-calendar3">2023-04-05</i>
  <div class="text-mob-more">First <span class="dots">...</span>part <span>and more</span></div>
  <div class="genres-list">
    <a href="/studios/sample-studio">Sample Studio</a>
    <a href="/genre/tag-one">Tag One</a>
    <a href="/genre/tag-two">Tag Two</a>
  </div>
  <video data-poster="//cdn.analvids.com/poster.jpg"></video>
</body>
</html>"#
        .to_string()
}

fn busty_page() -> String {
    r#"<html>
<head><title>Busty Scene - BustyPornWorld</title></head>
<body>
  <h1 class="watch__title"><a href="/model/anna">Anna</a></h1>
  <i class="bi bi-calendar3">2022-01-09</i>
  <div class="text-mob-more">Some busty details</div>
  <div class="genres-list"><a href="/genre/big-tits">Big Tits</a></div>
  <video data-poster="https://cdn.bustyworld.com/p.jpg"></video>
</body>
</html>"#
        .to_string()
}

fn model_page() -> String {
    r##"<html>
<head><link rel="canonical" href="https://www.analvids.com/model/jane-doe"></head>
<body>
  <h1>Jane Doe</h1>
  <a href="/models/sex/female/">Female</a>
  <a href="/nationality/usa">USA</a>
  <div class="model__left"><img src="//cdn.analvids.com/jane.jpg"></div>
</body>
</html>"##
        .to_string()
}

#[test]
fn analvids_scene_url_maps_xpath_fields() {
    let page = scene_page();
    let result = fixture_run(
        "stash_analvids",
        "media.url",
        json!({"url": SCENE_URL}),
        move |url, _| {
            assert_eq!(url, SCENE_URL);
            Ok(response(Value::String(page.clone())))
        },
    )
    .unwrap();

    assert_eq!(result["source"], "stash_analvids");
    assert_eq!(result["adult"], true);
    assert_eq!(result["title"], "AB123 - Sample Scene Title");
    assert_eq!(result["homepage"], SCENE_URL);
    assert_eq!(result["release_date"], "2023-04-05");
    assert_eq!(result["overview"], "First part and more");
    assert_eq!(result["poster_path"], "https://cdn.analvids.com/poster.jpg");
    assert_eq!(result["production_companies"][0]["name"], "Sample Studio");
    assert_eq!(result["genres"][0]["name"], "Tag One");
    assert_eq!(result["genres"][1]["name"], "Tag Two");
    let cast = result["credits"]["cast"].as_array().unwrap();
    assert_eq!(cast.len(), 2);
    assert_eq!(cast[0]["name"], "Jane Doe");
    assert_eq!(cast[1]["name"], "Sara Lee");
}

#[test]
fn analvids_bustyworld_uses_fixed_studio() {
    let page = busty_page();
    let result = fixture_run(
        "stash_analvids",
        "media.url",
        json!({"url": BUSTY_URL}),
        move |url, _| {
            assert_eq!(url, BUSTY_URL);
            Ok(response(Value::String(page.clone())))
        },
    )
    .unwrap();

    assert_eq!(result["title"], "Busty Scene");
    assert_eq!(result["production_companies"][0]["name"], "DDF Busty");
    assert_eq!(result["release_date"], "2022-01-09");
}

#[test]
fn analvids_fragment_resolves_via_autocomplete() {
    let lookups = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let page = scene_page();
    let seen = lookups.clone();
    let result = fixture_run(
        "stash_analvids",
        "media.fragment",
        json!({"title": "ab123 - Sample Scene.mp4"}),
        move |url, _| {
            seen.lock().unwrap().push(url.to_string());
            if url == "https://www.analvids.com/api/autocomplete/search?q=ab123" {
                return Ok(response(json!({"terms": [
                    {"type": "scene", "name": "Sample Scene Title", "url": SCENE_URL}
                ]})));
            }
            assert_eq!(url, SCENE_URL);
            Ok(response(Value::String(page.clone())))
        },
    )
    .unwrap();

    assert_eq!(result["homepage"], SCENE_URL);
    assert_eq!(result["title"], "AB123 - Sample Scene Title");
    assert_eq!(
        *lookups.lock().unwrap(),
        vec![
            "https://www.analvids.com/api/autocomplete/search?q=ab123".to_string(),
            SCENE_URL.to_string(),
        ]
    );
}

#[test]
fn analvids_fragment_rejects_non_scene_term() {
    let error = fixture_run(
        "stash_analvids",
        "media.fragment",
        json!({"title": "AB123 - Sample Scene"}),
        |_, _| {
            Ok(response(
                json!({"terms": [{"type": "model", "url": MODEL_URL}]}),
            ))
        },
    )
    .unwrap_err();
    assert!(error.to_string().contains("不是场景"), "{error}");
}

#[test]
fn analvids_fragment_rejects_title_without_code() {
    let error = fixture_run(
        "stash_analvids",
        "media.fragment",
        json!({"title": "plain title without a studio code"}),
        |_, _| panic!("must not fetch"),
    )
    .unwrap_err();
    assert!(error.to_string().contains("场景编号"), "{error}");
}

#[test]
fn analvids_performer_url_maps_page() {
    let page = model_page();
    let result = fixture_run(
        "stash_analvids",
        "performer.url",
        json!({"url": MODEL_URL}),
        move |url, _| {
            assert_eq!(url, MODEL_URL);
            Ok(response(Value::String(page.clone())))
        },
    )
    .unwrap();

    assert_eq!(result["source"], "stash_analvids");
    assert_eq!(result["adult"], true);
    assert_eq!(result["id"], MODEL_URL);
    assert_eq!(result["name"], "Jane Doe");
    assert_eq!(result["gender"], "female");
    assert_eq!(result["country"], "USA");
    assert_eq!(result["urls"][0], MODEL_URL);
    assert_eq!(result["image"], "https://cdn.analvids.com/jane.jpg");
}

#[test]
fn analvids_url_rejects_foreign_host() {
    let error = fixture_run(
        "stash_analvids",
        "media.url",
        json!({"url": "https://example.com/watch/1/x"}),
        |_, _| panic!("must not fetch"),
    )
    .unwrap_err();
    assert!(error.to_string().contains("不是受支持"), "{error}");
}

#[test]
fn analvids_performer_url_rejects_bustyworld() {
    let error = fixture_run(
        "stash_analvids",
        "performer.url",
        json!({"url": "https://bustyworld.com/model/anna"}),
        |_, _| panic!("must not fetch"),
    )
    .unwrap_err();
    assert!(error.to_string().contains("不是受支持"), "{error}");
}
