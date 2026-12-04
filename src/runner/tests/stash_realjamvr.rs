use super::*;

const SCENE_URL: &str = "https://realjamvr.com/scene/1/sample";

const SCENE_PAGE: &str = r##"<html><head>
<title>Scene &amp; Title | RealJamVR</title>
<script type="application/ld+json">{"@type":"VideoObject","uploadDate":"2024-05-06T12:00:00Z","actor":[{"name":"Jane Doe"},{"name":"Ann Lee"}]}</script>
</head><body>
<h1>Scene &amp; Title</h1>
<img src="/img/address.png" alt="realjamvr">
<a class="btn btn-m1" href="https://porncornvr.com/scene/999?next=/scene/scene-slug">watch</a>
<div class="collapse-content-wrapper"><div class="collapse-content">The details text.</div></div>
<div id="video-player"><img poster="/img/cover.jpg"></div>
<a href="/scenes/tag1" class="tag">Tag One</a>
<div><div class="specs-icon">00:30:00</div></div>
</body></html>"##;

const PERFORMER_PAGE: &str = r##"<html><body>
<h1>Jane Doe</h1>
<div class="actor-view"><img src="/actor.jpg"></div>
<div><span>Gender:</span> Female</div>
<div><span>Birth Place:</span> Los Angeles, California, USA</div>
<div><span>Date of Birth:</span> Jan. 2, 1990</div>
<div><span>Height:</span> 5' 7" (170 cm)</div>
<div><span>Weight:</span> 121 lbs (55 kg)</div>
<div><span>Hair color:</span> Brown</div>
<div><span>Eyes color:</span> Hazel</div>
<div><span>Tags:</span> <a href="#">TagA</a><a href="#">TagB</a></div>
<div><span>Tattoo:</span> Star on arm</div>
<div><span>Piercing:</span> Ears</div>
</body></html>"##;

fn names(value: &Value, key: &str) -> Vec<String> {
    value[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["name"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn realjamvr_scene_url_maps_details_and_canonical_homepage() {
    let result = fixture_run(
        "stash_realjamvr",
        "media.url",
        json!({"url": SCENE_URL}),
        |url, _| {
            assert_eq!(url, SCENE_URL);
            Ok(response(json!(SCENE_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["source"], "stash_realjamvr");
    assert_eq!(result["adult"], true);
    assert_eq!(result["title"], "Scene & Title");
    assert_eq!(result["overview"], "The details text.");
    assert_eq!(result["release_date"], "2024-05-06");
    assert_eq!(result["homepage"], "https://realjamvr.com/scene/scene-slug");
    assert_eq!(result["poster_path"], "https://realjamvr.com/img/cover.jpg");
    assert_eq!(names(&result, "genres"), ["Tag One", "Virtual Reality"]);
    assert_eq!(result["production_companies"][0]["name"], "RealJamVR");
    let cast: Vec<_> = result["credits"]["cast"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(cast, ["Jane Doe", "Ann Lee"]);
}

#[test]
fn realjamvr_scene_without_a_title_is_an_error() {
    let result = fixture_run(
        "stash_realjamvr",
        "media.url",
        json!({"url": SCENE_URL}),
        |_, _| Ok(response(json!("<html><body></body></html>"))),
    );
    assert!(result.is_err());
}

#[test]
fn realjamvr_gallery_url_maps_gallery_from_scene_page() {
    let result = fixture_run(
        "stash_realjamvr",
        "gallery.url",
        json!({"url": SCENE_URL}),
        |_, _| Ok(response(json!(SCENE_PAGE))),
    )
    .unwrap();
    assert_eq!(result["source"], "stash_realjamvr");
    assert_eq!(result["title"], "Scene & Title");
    assert_eq!(result["overview"], "The details text.");
    assert_eq!(result["date"], "2024-05-06");
    assert_eq!(result["studio"], "RealJamVR");
    assert_eq!(result["image"], Value::Null);
    assert_eq!(result["homepage"], "https://realjamvr.com/scene/scene-slug");
    let tags: Vec<_> = result["tags"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tag| tag.as_str().unwrap())
        .collect();
    assert_eq!(tags, ["Tag One", "Virtual Reality"]);
    let performers: Vec<_> = result["performers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert_eq!(performers, ["Jane Doe", "Ann Lee"]);
}

#[test]
fn realjamvr_performer_url_maps_profile() {
    let source = "https://realjamvr.com/actor/jane-doe";
    let result = fixture_run(
        "stash_realjamvr",
        "performer.url",
        json!({"url": source}),
        move |url, _| {
            assert_eq!(url, source);
            Ok(response(json!(PERFORMER_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["id"], source);
    assert_eq!(result["source"], "stash_realjamvr");
    assert_eq!(result["name"], "Jane Doe");
    assert_eq!(result["gender"], "female");
    assert_eq!(result["birth_date"], "1990-01-02");
    assert_eq!(result["country"], "USA");
    assert_eq!(result["height"], 170);
    assert_eq!(result["weight"], 55);
    assert_eq!(result["hair_color"], "Brown");
    assert_eq!(result["eye_color"], "Hazel");
    assert_eq!(result["tattoos"], "Star on arm");
    assert_eq!(result["piercings"], "Ears");
    assert_eq!(result["image"], "https://realjamvr.com/actor.jpg");
    assert_eq!(result["urls"][0], source);
}

#[test]
fn realjamvr_search_posts_form_and_lists_scenes() {
    let result = fixture_run(
        "stash_realjamvr",
        "media.search",
        json!({"keyword": "Sample Scene"}),
        |url, options| {
            assert_eq!(url, "https://realjamvr.com/search/");
            assert_eq!(options.method.as_deref(), Some("POST"));
            assert_eq!(
                options
                    .headers
                    .get("Content-Type")
                    .map(String::as_str),
                Some("application/x-www-form-urlencoded")
            );
            assert_eq!(options.body.as_deref(), Some("search=Sample%20Scene"));
            Ok(response(json!({
                "scenes": [
                    {"name": "Scene A", "static_url": "scene-a", "image": "https://cdn.example/x.jpg"},
                    {"name": "", "static_url": "bad"}
                ]
            })))
        },
    )
    .unwrap();
    let rows = result.as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["title"], "Scene A");
    assert_eq!(rows[0]["homepage"], "https://realjamvr.com/scene/scene-a");
    assert_eq!(rows[0]["poster_path"], "https://cdn.example/x.jpg");
}

#[test]
fn realjamvr_rejects_foreign_host() {
    let result = fixture_run(
        "stash_realjamvr",
        "media.url",
        json!({"url": "https://example.com/scene/1/x"}),
        |_, _| panic!("no fetch expected for a foreign host"),
    );
    assert!(result.is_err());
}
