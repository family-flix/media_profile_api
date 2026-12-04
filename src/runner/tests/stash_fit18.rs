use super::*;

const SCENE_URL: &str = "https://fit18.com/video/sample-scene";
const MODEL_URL: &str = "https://fit18.com/model/jane-doe";
const THICC_SCENE_URL: &str = "https://thicc18.com/videos/abc123";
const THICC_MODEL_URL: &str = "https://thicc18.com/models/jane-doe";

fn options_of(url: &str) -> Value {
    let marker = "?options=";
    let index = url.find(marker).expect("options query is present");
    let decoded = percent_decode(&url[index + marker.len()..]);
    serde_json::from_str(&decoded).expect("options is JSON")
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap();
            out.push(u8::from_str_radix(hex, 16).unwrap());
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

fn fit18_video() -> Value {
    json!({
        "title": "Sample Scene",
        "slug": "sample-scene",
        "release": "2021-05-03T00:00:00.000Z",
        "description": [
            {"children": [{"text": "First "}, {"text": "paragraph"}]},
            {"children": [{"text": "Second paragraph"}]}
        ],
        "length": 1800,
        "poster": {"signedUrls": {"jpeg": [
            {"width": 320, "url": "https://fit18.com/poster-small.jpg"},
            {"width": 1280, "url": "https://fit18.com/poster-large.jpg"}
        ]}},
        "tags": [{"name": "Tag A"}, {"name": "Tag B"}],
        "models": [{"id": "m1", "name": "Jane Doe"}, {"id": "m2", "name": "Sara Lee"}]
    })
}

fn fit18_model() -> Value {
    json!({
        "name": "Jane Doe",
        "slug": "jane-doe",
        "aliases": ["Janie", "JD"],
        "height": 170,
        "weight": 55,
        "cup": "34DD",
        "waist": "23",
        "hips": "32",
        "description": [{"children": [{"text": "Stats"}]}],
        "portrait": {"signedUrls": {"jpeg": [
            {"width": 100, "url": "https://fit18.com/p100.jpg"},
            {"width": 900, "url": "https://fit18.com/p900.jpg"}
        ]}},
        "tags": [{"name": "ignored"}]
    })
}

#[test]
fn fit18_scene_url_maps_api_video() {
    let result = fixture_run(
        "stash_fit18",
        "media.url",
        json!({"url": SCENE_URL}),
        |url, options| {
            assert_eq!(options.method.as_deref().unwrap_or("GET"), "GET");
            assert!(
                url.starts_with("https://fit18.com/api/videos?options="),
                "{url}"
            );
            assert_eq!(
                options_of(url),
                json!({"filters": {"slug": {"$eq": "sample-scene"}}})
            );
            Ok(response(json!({"data": {"data": [fit18_video()]}})))
        },
    )
    .unwrap();
    assert_eq!(result["source"], "stash_fit18");
    assert_eq!(result["adult"], true);
    assert_eq!(result["id"], SCENE_URL);
    assert_eq!(result["title"], "Sample Scene");
    assert_eq!(result["homepage"], SCENE_URL);
    assert_eq!(result["release_date"], "2021-05-03");
    assert_eq!(result["overview"], "First paragraph Second paragraph");
    assert_eq!(result["runtime"], 1800);
    assert_eq!(result["poster_path"], "https://fit18.com/poster-large.jpg");
    assert_eq!(result["genres"][0]["name"], "Tag A");
    assert_eq!(result["genres"][1]["name"], "Tag B");
    assert_eq!(result["production_companies"][0]["name"], "Fit18");
    let cast: Vec<_> = result["credits"]["cast"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(cast, ["Jane Doe", "Sara Lee"]);
}

#[test]
fn fit18_scene_without_a_hit_is_an_error() {
    let result = fixture_run(
        "stash_fit18",
        "media.url",
        json!({"url": SCENE_URL}),
        |_, _| Ok(response(json!({"data": {"data": []}}))),
    );
    assert!(result.is_err());
}

#[test]
fn fit18_performer_url_maps_model() {
    let result = fixture_run(
        "stash_fit18",
        "performer.url",
        json!({"url": MODEL_URL}),
        |url, _| {
            assert!(
                url.starts_with("https://fit18.com/api/models?options="),
                "{url}"
            );
            assert_eq!(
                options_of(url),
                json!({"filters": {"slug": {"$eq": "jane-doe"}}})
            );
            Ok(response(json!({"data": {"data": [fit18_model()]}})))
        },
    )
    .unwrap();
    assert_eq!(result["source"], "stash_fit18");
    assert_eq!(result["adult"], true);
    assert_eq!(result["id"], MODEL_URL);
    assert_eq!(result["name"], "Jane Doe");
    assert_eq!(result["gender"], "female");
    assert_eq!(result["height"], 170);
    assert_eq!(result["weight"], 55);
    assert_eq!(result["measurements"], "34DD-23-32");
    assert_eq!(result["image"], "https://fit18.com/p900.jpg");
    let aliases: Vec<_> = result["aliases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a.as_str().unwrap())
        .collect();
    assert_eq!(aliases, ["Janie", "JD"]);
    let urls: Vec<_> = result["urls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| u.as_str().unwrap())
        .collect();
    assert_eq!(urls, [MODEL_URL]);
}

#[test]
fn fit18_performer_height_falls_back_to_description() {
    let mut model = fit18_model();
    model["height"] = Value::Null;
    model["description"] = json!([{"children": [{"text": "Height: 165 cm"}]}]);
    let result = fixture_run(
        "stash_fit18",
        "performer.url",
        json!({"url": MODEL_URL}),
        move |_, _| Ok(response(json!({"data": {"data": [model]}}))),
    )
    .unwrap();
    assert_eq!(result["height"], 165);
}

#[test]
fn fit18_thicc18_scene_posts_graphql() {
    let result = fixture_run(
        "stash_fit18",
        "media.url",
        json!({"url": THICC_SCENE_URL}),
        |url, options| {
            assert_eq!(url, "https://thicc18.team18media.app/graphql");
            assert_eq!(options.method.as_deref(), Some("POST"));
            assert_eq!(
                options.headers.get("argonath-api-key").map(String::as_str),
                Some("0e36c7e9-8cb7-4fa1-9454-adbc2bad15f0")
            );
            let body: Value = serde_json::from_str(options.body.as_deref().unwrap()).unwrap();
            assert_eq!(body["variables"]["videoId"], "abc123");
            assert!(body["query"].as_str().unwrap().contains("FindVideo"));
            Ok(response(json!({"data": {"video": {"find": {"result": {
                "title": "Thicc Scene",
                "duration": 900,
                "description": {"short": "short", "long": "In 60FPS.  Long   text"},
                "talent": [{"talent": {"name": "Jane Doe"}}]
            }}}}})))
        },
    )
    .unwrap();
    assert_eq!(result["id"], THICC_SCENE_URL);
    assert_eq!(result["title"], "Thicc Scene");
    assert_eq!(result["overview"], "Long text");
    assert_eq!(result["runtime"], 900);
    assert_eq!(result["production_companies"][0]["name"], "Thicc18");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
}

#[test]
fn fit18_thicc18_performer_reads_card() {
    let page = r##"<html><body>
<div class="card info"><h1>Jane Doe</h1>
<div><h3>Height</h3><h4>165cm</h4></div>
<div><h3>Weight</h3><h4>55kg</h4></div>
<div><h3>Measurements</h3><h4>34DD-23-32</h4></div>
</div></body></html>"##;
    let result = fixture_run(
        "stash_fit18",
        "performer.url",
        json!({"url": THICC_MODEL_URL}),
        move |url, _| {
            assert_eq!(url, THICC_MODEL_URL);
            Ok(response(json!(page)))
        },
    )
    .unwrap();
    assert_eq!(result["id"], THICC_MODEL_URL);
    assert_eq!(result["name"], "Jane Doe");
    assert_eq!(result["gender"], "female");
    assert_eq!(result["height"], 165);
    assert_eq!(result["weight"], 55);
    assert_eq!(result["measurements"], "34DD-23-32");
}

#[test]
fn fit18_rejects_foreign_host() {
    let result = fixture_run(
        "stash_fit18",
        "media.url",
        json!({"url": "https://example.com/video/sample-scene"}),
        |_, _| panic!("no fetch expected for a foreign host"),
    );
    assert!(result.is_err());
}
