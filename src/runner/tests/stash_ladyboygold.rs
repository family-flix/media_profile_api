use super::*;

const GOLD: &str = "cd9a5600-5cda-4ed0-b356-f62af1887d96";
const TSRAW: &str = "cc6bd0ac-a417-47d1-9868-7855b25986e5";

fn servers() -> Value {
    json!({"servers":{"srv":{"settings":{"url":"https://cdn.example.com"}}}})
}

fn page() -> Value {
    json!({"blocks":[{"settings":{"type":"set_list"},"cms_block_id":"live-block"}]})
}

fn scene_sets() -> Value {
    json!({"total_count":1,"sets":[{
        "cms_set_id":"set-123",
        "title":"Sample Scene 4K",
        "description":"Overview text.",
        "slug":"sample-scene",
        "added_nice":"2024-01-02T10:00:00+00:00",
        "preview_formatted":{"thumb":{"500-16x9":[{
            "cms_content_server_id":"srv","fileuri":"/images/thumb.jpg","signature":"sig"
        }]}},
        "data_types":[
            {"data_type":"Models","data_values":[{"name":"Alice"}]},
            {"data_type":"Category","data_values":[{"name":"Tag One"}]},
            {"data_type":"Tags","data_values":[{"name":"Tag Two"}]},
            {"data_type":"MainWebsite","data_values":[{"name":"ladyboygold.com","slug":"ladyboygold"}]}
        ]
    }]})
}

fn gallery_sets() -> Value {
    json!({"total_count":1,"sets":[{
        "cms_set_id":"photo-7",
        "title":"Gallery Set",
        "description":"Gallery overview.",
        "slug":"gallery-set",
        "added_nice":"2023-05-06T10:00:00+00:00",
        "preview_formatted":{"thumb":{"800-4x3":[{
            "cms_content_server_id":"srv","fileuri":"/images/cover.jpg","signature":"gsig"
        }]}},
        "data_types":[
            {"data_type":"Models","data_values":[{"name":"Alice"}]},
            {"data_type":"Category","data_values":[{"name":"Photos"}]},
            {"data_type":"MainWebsite","data_values":[{"name":"ladyboygold.com","slug":"ladyboygold"}]}
        ]
    }]})
}

fn model_rows() -> Value {
    json!({"total_count":1,"data_values":[{
        "name":"Jane",
        "slug":"jane",
        "description":"Bio.",
        "cms_set_id":["set-99"],
        "data_detail_values":{
            "1":{"value":"June 2"},
            "2":{"value":"30"},
            "3":{"value":"170 cm"},
            "4":{"value":"54 kg"},
            "5":{"value":"Trans"},
            "6":{"value":"34-28-36"},
            "7":{"value":"Asian"},
            "8":{"value":"Thailand"},
            "13":{"value":"Black"},
            "14":{"value":"Brown"},
            "preview":{"11":{"500-3x4":[{
                "cms_content_server_id":"srv","fileuri":"/p/jane.jpg","signature":"psig"
            }]}}
        }
    }]})
}

fn tsraw_rows() -> Value {
    json!({"total_count":1,"data_values":[{
        "name":"Mia",
        "slug":"jane",
        "data_detail_values":{
            "3":{"value":"165 cm"},
            "6":{"value":"33-26-35"}
        }
    }]})
}

fn birth_sets() -> Value {
    json!({"total_count":1,"sets":[{"added_nice":"2020-06-15T10:00:00+00:00"}]})
}

fn catalogue(url: &str, area: &str, target: &str) -> Value {
    if area != target {
        return json!({});
    }
    if url.contains("/content/config") {
        return servers();
    }
    if url.contains("/content/page") {
        return page();
    }
    if url.contains("/content/data-values") {
        return match target {
            GOLD => model_rows(),
            TSRAW => tsraw_rows(),
            _ => json!({}),
        };
    }
    if url.contains("/content/sets") {
        if url.contains("content_type=video") {
            return scene_sets();
        }
        if url.contains("content_type=image") {
            return gallery_sets();
        }
        if url.contains("cms_set_ids") {
            return birth_sets();
        }
        return json!({});
    }
    json!({})
}

fn catalogue_mock(
    target: &'static str,
) -> impl FnMut(&str, &FetchOptions) -> Result<Value> + 'static {
    move |url, options| {
        let area = options
            .headers
            .get("x-nats-cms-area-id")
            .map(String::as_str)
            .unwrap_or("");
        Ok(response(catalogue(url, area, target)))
    }
}

fn no_browser(_: &str, _: &str) -> Result<Value> {
    panic!("rendered page must not be requested")
}

fn no_fetch(_: &str, _: &FetchOptions) -> Result<Value> {
    panic!("catalogue must not be requested for a rendered page")
}

#[test]
fn ladyboygold_scene_search_maps_nats_set() {
    let result = fixture_fetch_browser_run(
        "stash_ladyboygold",
        "search",
        json!({ "keyword": "Sample" }),
        catalogue_mock(GOLD),
        no_browser,
    )
    .unwrap();
    let rows = result.as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["id"], "set-123");
    assert_eq!(rows[0]["title"], "Sample Scene");
    assert_eq!(rows[0]["media_type"], "movie");
    assert_eq!(rows[0]["catalog_number"], "set-123");
    assert_eq!(rows[0]["release_date"], "2024-01-02");
    assert_eq!(
        rows[0]["homepage"],
        "https://members.ladyboygold.com/video/sample-scene"
    );
    assert_eq!(
        rows[0]["poster_path"],
        "https://cdn.example.com/images/thumb.jpg?sig"
    );
}

#[test]
fn ladyboygold_scene_url_resolves_slug_and_rewrites_urls() {
    let result = fixture_fetch_browser_run(
        "stash_ladyboygold",
        "media.url",
        json!({ "url": "https://members.ladyboygold.com/video/sample-scene" }),
        catalogue_mock(GOLD),
        no_browser,
    )
    .unwrap();
    assert_eq!(result["id"], "set-123");
    assert_eq!(result["title"], "Sample Scene");
    assert_eq!(
        result["homepage"],
        "https://www.ladyboygold.com/video/sample-scene"
    );
    assert_eq!(result["production_companies"][0]["name"], "Ladyboy Gold");
    assert_eq!(result["genres"][0]["name"], "Tag One");
    assert_eq!(result["genres"][1]["name"], "Tag Two");
    assert_eq!(result["credits"]["cast"][0]["name"], "Alice");
}

#[test]
fn ladyboygold_show_video_page_maps_scene() {
    let html = r##"<html><body>
      <div class="show_video">
        <h2>Sample Scene 4K</h2>
        <img style="background: url(tour/media.php?gal=456&file=foo.jpg); background-repeat: no-repeat">
        <h3>Ladyboy Alice, Bob</h3>
      </div>
      <div class="setDescription"><p class="d-none">Details text.</p><p class="d-none">Second line.</p></div>
      <div class="tags"><a>Tag A</a><a>Tag B</a></div>
    </body></html>"##;
    let result = fixture_fetch_browser_run(
        "stash_ladyboygold",
        "media.url",
        json!({ "url": "https://ladyboygold.com/tour/show_video.php?galid=123" }),
        no_fetch,
        move |operation, args| {
            assert_eq!(operation, "source");
            let args: Value = serde_json::from_str(args).unwrap();
            assert_eq!(
                args["url"],
                "https://ladyboygold.com/tour/show_video.php?galid=123"
            );
            Ok(json!({ "text": html, "url": args["url"], "title": "" }))
        },
    )
    .unwrap();
    assert_eq!(result["id"], "456");
    assert_eq!(result["title"], "Sample Scene");
    assert_eq!(result["overview"], "Details text. Second line.");
    assert_eq!(
        result["poster_path"],
        "https://ladyboygold.com/tour/media.php?gal=456&file=foo.jpg"
    );
    assert_eq!(result["production_companies"][0]["name"], "LadyboyGold");
    assert_eq!(result["genres"][0]["name"], "Tag A");
    assert_eq!(result["credits"]["cast"][0]["name"], "Alice");
    assert_eq!(result["credits"]["cast"][1]["name"], "Bob");
}

#[test]
fn ladyboygold_gallery_url_maps_nats_photo() {
    let result = fixture_fetch_browser_run(
        "stash_ladyboygold",
        "gallery.url",
        json!({ "url": "https://members.ladyboygold.com/photo/gallery-set" }),
        catalogue_mock(GOLD),
        no_browser,
    )
    .unwrap();
    assert_eq!(result["id"], "photo-7");
    assert_eq!(result["title"], "Gallery Set");
    assert_eq!(
        result["homepage"],
        "https://www.ladyboygold.com/photo/gallery-set"
    );
    assert_eq!(result["studio"], "Ladyboy Gold");
    assert_eq!(result["tags"][0], "Photos");
    assert_eq!(result["date"], "2023-05-06");
    assert_eq!(
        result["image"],
        "https://cdn.example.com/images/cover.jpg?gsig"
    );
    assert_eq!(result["overview"], "Gallery overview.");
    assert_eq!(result["performers"][0]["name"], "Alice");
}

#[test]
fn ladyboygold_performer_search_maps_model() {
    let result = fixture_fetch_browser_run(
        "stash_ladyboygold",
        "performer.search",
        json!({ "keyword": "Jane" }),
        catalogue_mock(GOLD),
        no_browser,
    )
    .unwrap();
    let rows = result.as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["name"], "Jane");
    assert_eq!(rows[0]["id"], "https://www.ladyboygold.com/model/jane");
    assert_eq!(rows[0]["urls"][0], "https://www.ladyboygold.com/model/jane");
    assert_eq!(rows[0]["image"], "https://cdn.example.com/p/jane.jpg?psig");
    assert_eq!(rows[0]["gender"], "transgender_female");
    assert_eq!(rows[0]["height"], 170);
    assert_eq!(rows[0]["weight"], 54);
    assert_eq!(rows[0]["measurements"], "34-28-36");
    assert_eq!(rows[0]["country"], "Thailand");
    assert_eq!(rows[0]["ethnicity"], "Asian");
    assert_eq!(rows[0]["birth_date"], "1990-06-02");
}

#[test]
fn ladyboygold_performer_url_resolves_api_slug() {
    let result = fixture_fetch_browser_run(
        "stash_ladyboygold",
        "performer.url",
        json!({ "url": "https://members.tsraw.com/model/jane" }),
        catalogue_mock(TSRAW),
        no_browser,
    )
    .unwrap();
    assert_eq!(result["name"], "Mia");
    assert_eq!(result["urls"][0], "https://members.tsraw.com/model/jane");
    assert_eq!(result["height"], 165);
    assert_eq!(result["measurements"], "33-26-35");
}

#[test]
fn ladyboygold_performer_page_maps_xpath() {
    let html = r#"<html><body>
      <div class="modelInfo"><div class="profileModel">Ladyboy Jane</div></div>
      <div class="modelStats"><ul>
        <li>Age: 25</li>
        <li>Birthday: January 2</li>
        <li>Height: 5'8" (173cm)</li>
        <li>Weight: 130 lbs (59kg)</li>
        <li>Measurements: 34-28-36</li>
      </ul></div>
      <div class="photoUpdate-image col-lg-3 col-md-3 col-sm-6"><a><img class="img-responsive" src="/images/jane.jpg"></a></div>
      <div class="profileBio">Jane bio line.</div>
    </body></html>"#;
    let result = fixture_fetch_browser_run(
        "stash_ladyboygold",
        "performer.url",
        json!({ "url": "https://ladyboygold.com/tour/index.php?model=jane" }),
        no_fetch,
        move |operation, args| {
            assert_eq!(operation, "source");
            let args: Value = serde_json::from_str(args).unwrap();
            assert_eq!(
                args["url"],
                "https://ladyboygold.com/tour/index.php?model=jane"
            );
            Ok(json!({ "text": html, "url": args["url"], "title": "" }))
        },
    )
    .unwrap();
    assert_eq!(result["name"], "Jane");
    assert_eq!(result["gender"], "transgender_female");
    assert_eq!(result["height"], 173);
    assert_eq!(result["weight"], 59);
    assert_eq!(result["measurements"], "34-28-36");
    assert_eq!(
        result["image"],
        "https://www.ladyboygold.com/images/jane.jpg"
    );
    assert_eq!(result["overview"], "Jane bio line.");
}

#[test]
fn ladyboygold_rejects_foreign_urls() {
    let error = run(
        &script("stash_ladyboygold"),
        "media.url",
        json!({ "url": "https://example.invalid/video/sample-scene" }),
        Duration::from_secs(2),
    )
    .unwrap_err();
    assert!(
        format!("{error:#}").contains("does not belong"),
        "{error:#}"
    );
}
