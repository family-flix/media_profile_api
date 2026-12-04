use super::*;

const SCENE_URL: &str = "https://auntjudys.com/tour/scene/1";

const SCENE_PAGE: &str = r#"<html><body>
<div class="scene">
  <span class="title_bar_hilite">Jane's First Scene</span>
  <div class="update_date">05/02/2023</div>
  <span class="update_description">A quiet afternoon shoot.</span>
  <p><span class="update_models"><a href="/tour/model/jane">Jane Doe</a></span></p>
  <span class="update_tags"><a>Tag One</a><a>Tag Two</a></span>
</div>
</body></html>"#;

const MODEL_PAGE: &str = r#"<html><body>
<div data-setid="42517">
  <a href="https://auntjudys.com/tour/scene/1"><img src0_4x="/images/jane-4x.jpg"></a>
</div>
</body></html>"#;

#[test]
fn auntjudys_scene_url_maps_details_and_gallery_image() {
    let mut calls = 0;
    let result = fixture_run(
        "stash_auntjudys",
        "media.url",
        json!({"url": SCENE_URL}),
        move |url, options| {
            calls += 1;
            assert_eq!(options.headers.get("User-Agent").map(String::as_str), Some(
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/114.0.0.0 Safari/537.36"
            ));
            match calls {
                1 => {
                    assert_eq!(url, SCENE_URL);
                    Ok(response(json!(SCENE_PAGE)))
                }
                2 => {
                    assert_eq!(url, "https://auntjudys.com/tour/model/jane");
                    Ok(response(json!(MODEL_PAGE)))
                }
                other => panic!("unexpected fetch #{other}: {url}"),
            }
        },
    )
    .unwrap();
    assert_eq!(result["source"], "stash_auntjudys");
    assert_eq!(result["adult"], true);
    assert_eq!(result["title"], "Jane's First Scene");
    assert_eq!(result["overview"], "A quiet afternoon shoot.");
    assert_eq!(result["release_date"], "2023-05-02");
    assert_eq!(result["homepage"], SCENE_URL);
    assert_eq!(result["catalog_number"], "42517");
    // The model-gallery cover is rewritten from -4x to -full.
    assert_eq!(
        result["poster_path"],
        "https://auntjudys.com/images/jane-full.jpg"
    );
    assert_eq!(result["production_companies"][0]["name"], "Aunt Judy's");
    let genres: Vec<_> = result["genres"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["name"].as_str().unwrap())
        .collect();
    assert_eq!(genres, ["Tag One", "Tag Two"]);
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
    assert_eq!(result["credits"]["cast"][0]["order"], 0);
}

#[test]
fn auntjudys_gallery_pagination_finds_the_match() {
    let first_model = r#"<html><body>
<a class="pagenav" href="model/jane-p2"><span>&gt;</span></a>
</body></html>"#;
    let second_model = r#"<html><body>
<div data-setid="9001">
  <a href="https://auntjudys.com/tour/scene/1"><img src0_4x="/images/late-4x.jpg"></a>
</div>
</body></html>"#;
    let mut model_calls = 0;
    let result = fixture_run(
        "stash_auntjudys",
        "media.url",
        json!({"url": SCENE_URL}),
        move |url, _| match url {
            u if u == SCENE_URL => Ok(response(json!(SCENE_PAGE))),
            "https://auntjudys.com/tour/model/jane" => {
                model_calls += 1;
                Ok(response(json!(first_model)))
            }
            "https://auntjudys.com/tour/model/jane-p2" => {
                model_calls += 1;
                assert_eq!(model_calls, 2);
                Ok(response(json!(second_model)))
            }
            other => panic!("unexpected fetch: {other}"),
        },
    )
    .unwrap();
    assert_eq!(result["catalog_number"], "9001");
    assert_eq!(
        result["poster_path"],
        "https://auntjudys.com/images/late-full.jpg"
    );
}

#[test]
fn auntjudys_xxx_host_uses_xxx_studio() {
    let url = "https://auntjudysxxx.com/tour/scene/2";
    let page = r#"<html><body>
      <span class="title_bar_hilite">XXX Scene</span>
      <div class="update_date">12/31/2021</div>
      <p><span class="update_models"><a href="/tour/model/x">Bea</a></span></p>
    </body></html>"#;
    let result = fixture_run(
        "stash_auntjudys",
        "media.url",
        json!({"url": url}),
        move |request, _| match request {
            u if u == url => Ok(response(json!(page))),
            _ => anyhow::bail!("gallery hop is not expected to succeed here"),
        },
    )
    .unwrap();
    assert_eq!(result["production_companies"][0]["name"], "Aunt Judy's XXX");
    assert_eq!(result["release_date"], "2021-12-31");
}

#[test]
fn auntjudys_gallery_failure_still_returns_scene_metadata() {
    let result = fixture_run(
        "stash_auntjudys",
        "media.url",
        json!({"url": SCENE_URL}),
        move |url, _| {
            if url == SCENE_URL {
                Ok(response(json!(SCENE_PAGE)))
            } else {
                anyhow::bail!("upstream returned HTTP 503")
            }
        },
    )
    .unwrap();
    // The swallowed discovery leaves the catalog number and cover empty.
    assert!(result.get("catalog_number").is_none_or(Value::is_null));
    assert!(result.get("poster_path").is_none_or(Value::is_null));
    assert_eq!(result["title"], "Jane's First Scene");
}

#[test]
fn auntjudys_without_a_title_is_an_error() {
    let page = r#"<html><body><p>no metadata here</p></body></html>"#;
    let result = fixture_run(
        "stash_auntjudys",
        "media.url",
        json!({"url": SCENE_URL}),
        move |_, _| Ok(response(json!(page))),
    );
    assert!(result.is_err());
}

#[test]
fn auntjudys_rejects_foreign_host() {
    let result = fixture_run(
        "stash_auntjudys",
        "media.url",
        json!({"url": "https://example.com/tour/scene/1"}),
        |_, _| panic!("no fetch expected for a foreign host"),
    );
    assert!(result.is_err());
}
