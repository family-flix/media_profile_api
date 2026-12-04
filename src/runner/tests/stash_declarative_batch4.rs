use super::*;

const BANG_URL: &str = "https://bang.com/video/123/some-title";
const BANG_PAGE: &str = r##"<html><head>
<meta property="og:title" content="Bang Scene Title">
<meta name="description" content="A bang scene">
<meta property="video:release_date" content="2021-02-03">
<meta property="og:image" content="https://cdn.bang.com/cover/c_abc123.jpg">
<meta property="og:url" content="https://bang.com/video/123/some-title">
</head><body>
<p class="capitalize">With: <a href="/pornstar/jane">Jane Doe</a> <a href="/pornstar/john">John Roe</a></p>
<p>Studio: <a href="/studio/bangstudios">BangStudios</a></p>
<a class="genres">Anal</a><a class="genres">Teen</a>
</body></html>"##;

const VRB_FILENAME: &str = "vrbangers_My_Scene_oculus_4k.mp4";
const VRB_URL: &str = "https://vrbangers.com/video/My-Scene";
const VRB_PAGE: &str = r##"<html><head>
<meta name="description" content="A VR scene">
<meta property="og:image" content="https://cdn.vrbangers.com/cover.jpg">
<link rel="canonical" href="https://vrbangers.com/video/My-Scene">
<meta name="dl8-customization-brand-url" content="//vrbangers.com">
<script type="application/ld+json">{"datePublished":"2020-05-06"}</script>
</head><body>
<h1>My Scene</h1>
<div class="single-video-info__starring"><a>Jane Doe</a></div>
<div data-testid="video-categories-list"><a href="/category/vr">VR</a></div>
</body></html>"##;

const PINKO_URL: &str = "https://pinkoclub.com/video/5678/slug";
const PINKO_PAGE: &str = r##"<html><head>
<meta property="og:image" content="https://cdn.pinkoclub.com/scenes/5678/cover.jpg">
<link rel="canonical" href="https://pinkoclub.com/videotrans/slug">
</head><body>
<div class="titolo-video"><h2>Pinko Scene</h2></div>
<div class="caption captionvideo">A scene summary</div>
<div class="video-meta">Added 15/01/2021 by staff</div>
<h4><a>Jane Doe</a></h4>
<div class="tag-cloud"><a>Anal</a><a>Italian</a></div>
</body></html>"##;

const ONLY_URL: &str = "https://onlytarts.com/video/abc";
const ONLY_PAGE: &str = r##"<html><head>
<meta property="og:image" content="https://cdn.onlytarts.com/cover.jpg">
</head><body>
<div class="video-detail__desktop-sidebar">
  <h1>OnlyTarts Title</h1>
  <div class="video-info__time">Duration 10:00 • 5 January, 2020</div>
  <div class="video-info__text"><a href="/model/jane">Jane Doe</a></div>
</div>
<details><p>Only scene description</p></details>
<a href="/signup.php?vid=987">signup</a>
<a class="tags__item">Tag One</a><a class="tags__item">Tag Two</a>
</body></html>"##;

const TREM_URL: &str = "https://analized.com/trailers/scene-title.html";
const TREM_PAGE: &str = r##"<html><head>
<meta property="og:url" content="https://analized.com/trailers/scene-title.html">
<meta property="og:image" content="https://giant.mjedge.net/content/scenes/scene-title/scene-title.jpg?w=1">
</head><body>
<h1 class="trailer_title">Scene Title</h1>
<div class="video-content"><p id="description">A scene description</p><a href="/models/jane">Jane Doe</a><a href="/porn-categories/anal">Anal</a><label>Date Added</label>2020-03-30</div>
</body></html>"##;

#[test]
fn bang_scene_maps_meta_and_series_or_studio_variables() {
    let result = fixture_run(
        "stash_bang",
        "media.url",
        json!({"url": BANG_URL}),
        |url, _| {
            assert_eq!(url, BANG_URL);
            Ok(response(json!(BANG_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["source"], "stash_bang");
    assert_eq!(result["title"], "Bang Scene Title");
    assert_eq!(result["overview"], "A bang scene");
    assert_eq!(result["release_date"], "2021-02-03");
    assert_eq!(
        result["poster_path"],
        "https://cdn.bang.com/cover/abc123.jpg"
    );
    assert_eq!(result["homepage"], BANG_URL);
    assert_eq!(result["genres"][0]["name"], "Anal");
    assert_eq!(result["genres"][1]["name"], "Teen");
    assert_eq!(result["production_companies"][0]["name"], "BangStudios");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
    assert_eq!(result["credits"]["cast"][1]["name"], "John Roe");
}

#[test]
fn vrbangers_fragment_uses_inline_flag_and_named_quality_suffix() {
    let result = fixture_run(
        "stash_vrbangers",
        "media.fragment",
        json!({"filename": VRB_FILENAME}),
        |url, _| {
            assert_eq!(url, VRB_URL);
            Ok(response(json!(VRB_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["id"], VRB_URL);
    assert_eq!(result["title"], "My Scene");
    assert_eq!(result["overview"], "A VR scene");
    assert_eq!(result["release_date"], "2020-05-06");
    assert_eq!(result["poster_path"], "https://cdn.vrbangers.com/cover.jpg");
    assert_eq!(result["homepage"], VRB_URL);
    assert_eq!(result["production_companies"][0]["name"], "VR Bangers");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
    assert_eq!(result["genres"][0]["name"], "VR");
}

#[test]
fn pinkoclub_reorders_date_with_dotall_flag_and_maps_director_away() {
    let result = fixture_run(
        "stash_pinkoclub",
        "media.url",
        json!({"url": PINKO_URL}),
        |url, _| {
            assert_eq!(url, PINKO_URL);
            Ok(response(json!(PINKO_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Pinko Scene");
    assert_eq!(result["overview"], "A scene summary");
    assert_eq!(result["release_date"], "2021-01-15");
    assert_eq!(
        result["poster_path"],
        "https://cdn.pinkoclub.com/scenes/5678/cover.jpg"
    );
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
    assert_eq!(result["genres"][0]["name"], "Anal");
}

#[test]
fn onlytarts_strips_bullet_and_resolves_code_and_cast() {
    let result = fixture_run(
        "stash_onlytarts",
        "media.url",
        json!({"url": ONLY_URL}),
        |url, _| {
            assert_eq!(url, ONLY_URL);
            Ok(response(json!(ONLY_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["id"], "987");
    assert_eq!(result["title"], "OnlyTarts Title");
    assert_eq!(result["overview"], "Only scene description");
    assert_eq!(result["release_date"], "2020-01-05");
    assert_eq!(result["poster_path"], "https://cdn.onlytarts.com/cover.jpg");
    assert_eq!(result["production_companies"][0]["name"], "OnlyTarts");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
    assert_eq!(result["genres"][0]["name"], "Tag One");
    assert_eq!(result["genres"][1]["name"], "Tag Two");
}

#[test]
fn thirdrockent_joins_cross_host_image_with_named_groups() {
    let result = fixture_run(
        "stash_thirdrockent",
        "media.url",
        json!({"url": TREM_URL}),
        |url, _| {
            assert_eq!(url, TREM_URL);
            Ok(response(json!(TREM_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Scene Title");
    assert_eq!(result["overview"], "A scene description");
    assert_eq!(result["release_date"], "2020-03-30");
    assert_eq!(
        result["poster_path"],
        "https://analized.com/content/scenes/scene-title/scene-title-full.jpg"
    );
    assert_eq!(result["homepage"], TREM_URL);
    assert_eq!(result["production_companies"][0]["name"], "Analized");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
    assert_eq!(result["genres"][0]["name"], "Anal");
}

const XCON_URL: &str = "https://xconfessions.com/confession/sample-title";
const XCON_PAGE: &str = r##"<html><body>
<h1>XConfession Title</h1>
<p><span>Performers:</span><a>Jane Doe</a> <a>John Roe</a></p>
<p><span>Director:</span><a>Jane Director</a></p>
<div><a href="/categories/anal">Anal</a><a href="/categories/teen">Teen</a></div>
<script>window.__NUXT={data:"synopsis_clean="FULLBODY" mid short_synopsis_clean="SHORTBODY" release_date:"2021-07-04 " ogImage:"https://cdn.xconfessions.com/cover.jpg"}</script>
</body></html>"##;

#[test]
fn xconfessions_parses_nuxt_script_and_joins_synopses() {
    let result = fixture_run(
        "stash_xconfessions",
        "media.url",
        json!({"url": XCON_URL}),
        |url, _| {
            assert_eq!(url, XCON_URL);
            Ok(response(json!(XCON_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "XConfession Title");
    // The Details replace emits "<short>\n\n<full>\n"; scalar cleaning collapses it.
    assert_eq!(result["overview"], "SHORTBODY FULLBODY");
    assert_eq!(result["release_date"], "2021-07-04");
    assert_eq!(result["homepage"], XCON_URL);
    assert_eq!(result["production_companies"][0]["name"], "XConfessions");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
    assert_eq!(result["credits"]["cast"][1]["name"], "John Roe");
    assert_eq!(result["credits"]["crew"][0]["name"], "Jane Director");
    assert_eq!(result["credits"]["crew"][0]["job"], "Director");
    assert_eq!(result["genres"][0]["name"], "Anal");
    assert_eq!(result["genres"][1]["name"], "Teen");
}

const JAVHD_URL: &str = "https://amateurav.com/en/scene/sample/";
const JAVHD_PAGE: &str = r##"<html><head>
<link rel="canonical" href="https://amateurav.com/en/scene/sample/">
</head><body>
<h1 itemprop="name">JavHD Tour Title</h1>
<div class="set-info__description"><p>A tour description</p></div>
<div class="player-container" style="background: url('https://cdn.javhd.com/sample.jpg') no-repeat"></div>
<div class="set-info__model"><p><a>Jane Doe</a></p></div>
<div class="categories-links"><a>Anal</a><a>Asian</a></div>
<p class="jem-footer__copy">&#169; 2021 HeyMILF</p>
</body></html>"##;

#[test]
fn javhd_tour_branch_maps_style_image_and_studio_map() {
    let result = fixture_run(
        "stash_javhd",
        "media.url",
        json!({"url": JAVHD_URL}),
        |url, _| {
            assert_eq!(url, JAVHD_URL);
            Ok(response(json!(JAVHD_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "JavHD Tour Title");
    assert_eq!(result["overview"], "A tour description");
    assert_eq!(result["poster_path"], "https://cdn.javhd.com/sample.jpg");
    assert_eq!(result["homepage"], JAVHD_URL);
    assert_eq!(result["production_companies"][0]["name"], "Hey Milf");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
    assert_eq!(result["genres"][0]["name"], "Anal");
    assert_eq!(result["genres"][1]["name"], "Asian");
}
