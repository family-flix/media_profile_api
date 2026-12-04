use super::*;

const SCENE_URL: &str = "https://www.noodledude.io/videos/my-pmv";

// Astro serialises island props as [type, value] pairs; single-quoted attribute keeps
// the embedded JSON readable in the fixture.
const SCENE_PAGE: &str = r##"<html><head>
<meta property="og:title" content="Let Me Keep My Socks On - A PMV | NoodleDude PMVs">
</head><body>
<astro-island component-url="/_astro/Player.abc123.js" props='{"initialVideo":[0,{"name":[0,"Video Name"],"release_date":[0,1700000000000],"length":[0,120],"thumbnail":[0,"https://cdn.example/x.jpg"],"description":[0,"<p>First para.</p><p>Second para.</p>"],"tags":[1,[[0,{"name":[0,"TagA"]}],[0,{"name":[0,"TagB"]}]]],"performers":[1,[[0,{"name":[0,"Jane Doe"],"slug":[0,"jane-doe"],"image":[0,"https://cdn.example/jane.jpg"]}]]]}]}'></astro-island>
</body></html>"##;

const PERFORMER_PAGE: &str = r##"<html><body>
<div class="performer-main-info">
<h1>Jane Doe</h1>
<div class="performer-links"><a href="https://x.example/jane">X</a><a href="https://insta.example/jane">IG</a></div>
<span class="fs-s">Alias One</span><span class="fs-s">Alias Two</span>
<span><span title="1998-05-06">Born</span></span>
</div>
<div class="performer-description"><p>She is great.</p></div>
<img class="performer-image" src="https://cdn.example/jane-p.jpg">
<img class="performer-image" src="https://cdn.example/jane-p2.jpg">
</body></html>"##;

#[test]
fn noodledude_scene_url_decodes_astro_props() {
    let result = fixture_run(
        "stash_noodledude",
        "media.url",
        json!({"url": SCENE_URL}),
        |url, _| {
            assert_eq!(url, SCENE_URL);
            Ok(response(json!(SCENE_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["source"], "stash_noodledude");
    assert_eq!(result["adult"], true);
    assert_eq!(result["title"], "Let Me Keep My Socks On - A PMV");
    assert_eq!(result["overview"], "First para. Second para.");
    assert_eq!(result["release_date"], "2023-11-14");
    assert_eq!(result["runtime"], 120);
    assert_eq!(result["poster_path"], "https://cdn.example/x.jpg");
    let genres: Vec<_> = result["genres"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["name"].as_str().unwrap())
        .collect();
    assert_eq!(genres, ["TagA", "TagB"]);
    assert_eq!(result["production_companies"][0]["name"], "NoodleDudePMV");
    let cast = result["credits"]["cast"].as_array().unwrap();
    assert_eq!(cast[0]["name"], "Jane Doe");
    assert_eq!(cast[0]["profile_path"], "https://cdn.example/jane.jpg");
}

#[test]
fn noodledude_scene_without_island_is_an_error() {
    let result = fixture_run(
        "stash_noodledude",
        "media.url",
        json!({"url": SCENE_URL}),
        |_, _| Ok(response(json!("<html><body>no island</body></html>"))),
    );
    assert!(result.is_err());
}

#[test]
fn noodledude_performer_url_maps_profile() {
    let source = "https://www.noodledude.io/creators/jane-doe";
    let result = fixture_run(
        "stash_noodledude",
        "performer.url",
        json!({"url": source}),
        move |url, _| {
            assert_eq!(url, source);
            Ok(response(json!(PERFORMER_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["id"], source);
    assert_eq!(result["source"], "stash_noodledude");
    assert_eq!(result["name"], "Jane Doe");
    assert_eq!(result["birth_date"], "1998-05-06");
    assert_eq!(result["image"], "https://cdn.example/jane-p.jpg");
    assert_eq!(result["overview"], "She is great.");
    let aliases: Vec<_> = result["aliases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a.as_str().unwrap())
        .collect();
    assert_eq!(aliases, ["Alias One", "Alias Two"]);
    let urls = result["urls"].as_array().unwrap();
    assert_eq!(urls.len(), 3);
    assert_eq!(urls[0], source);
}

#[test]
fn noodledude_rejects_foreign_host() {
    let result = fixture_run(
        "stash_noodledude",
        "media.url",
        json!({"url": "https://example.com/videos/x"}),
        |_, _| panic!("no fetch expected for a foreign host"),
    );
    assert!(result.is_err());
}
