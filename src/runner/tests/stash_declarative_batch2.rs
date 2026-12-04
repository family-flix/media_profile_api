use super::*;

const DORCEL_URL: &str = "https://dorcelclub.com/en/scene/12345";
const DORCEL_PAGE: &str = r##"<html><head>
<meta property="og:title" content="Scene Title">
<meta property="og:description" content="A description">
</head><body>
<img class="thumbnail lazyload" data-src="https://cdn.dorcelclub.com/foo_1_2_3_crop_abc.jpg">
<span class="publish_date">March 05, 2021</span>
<div class="actress"><a>Jane Doe</a><a>Roe John</a></div>
<div class="left"><span class="movie"><a>Movie Group</a></span><span class="director">Director: Dir X</span></div>
</body></html>"##;

const RIMMING_URL: &str = "https://girlsrimming.com/video/abc";
const RIMMING_PAGE: &str = r##"<html><head>
<link rel="canonical" href="https://girlsrimming.com/video/abc">
</head><body>
<section class="wlgr-video-details">
  <h1>Rimming Title</h1>
  <time datetime="2022-04-01T09:30:00"></time>
  <div class="wlgr-description"><p>First para</p><p>Second para</p></div>
  <div class="wlgr-models"><a>Jane Doe</a><a>Ann Other</a></div>
  <div class="wlgr-tags"><a>Tag One</a><a>Tag Two</a></div>
</section>
<video id="bs-video" poster="https://cdn.girlsrimming.com/poster.jpg"></video>
</body></html>"##;

const LETHAL_URL: &str = "https://lethalpass.com/scene/999";
const LETHAL_PAGE: &str = r##"<html><body>
<div class="title"><h1>Lethal Title</h1></div>
<div class="views"><span>Added 5 January 2020</span></div>
<div class="description"><p>Lethal description</p></div>
<a class="noplayer"><img src="https://cdn.lethalpass.com/p.jpg"></a>
<a class="model">Jane Doe</a><a class="model">Ann Other</a>
<a class="cat">Tag X</a>
<div class="pdSRC"><img alt="Lethal Pass"></div>
</body></html>"##;

#[test]
fn dorcelclub_scene_maps_and_ignores_groups() {
    let result = fixture_run(
        "stash_dorcelclub",
        "media.url",
        json!({"url": DORCEL_URL}),
        |url, _| {
            assert_eq!(url, DORCEL_URL);
            Ok(response(json!(DORCEL_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["source"], "stash_dorcelclub");
    assert_eq!(result["adult"], true);
    assert_eq!(result["id"], DORCEL_URL);
    assert_eq!(result["title"], "Scene Title");
    assert_eq!(result["overview"], "A description");
    assert_eq!(result["release_date"], "2021-03-05");
    assert_eq!(result["poster_path"], "https://cdn.dorcelclub.com/foo.jpg");
    assert_eq!(result["production_companies"][0]["name"], "Dorcel Club");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
    assert_eq!(result["credits"]["cast"][1]["name"], "Roe John");
    assert_eq!(result["credits"]["crew"][0]["name"], "Dir X");
    assert_eq!(result["credits"]["crew"][0]["job"], "Director");
}

#[test]
fn girlsrimming_scene_maps_with_variables() {
    let result = fixture_run(
        "stash_girlsrimming",
        "media.url",
        json!({"url": RIMMING_URL}),
        |url, _| {
            assert_eq!(url, RIMMING_URL);
            Ok(response(json!(RIMMING_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["id"], RIMMING_URL);
    assert_eq!(result["homepage"], RIMMING_URL);
    assert_eq!(result["title"], "Rimming Title");
    assert_eq!(result["overview"], "First para Second para");
    assert_eq!(result["release_date"], "2022-04-01");
    assert_eq!(
        result["poster_path"],
        "https://cdn.girlsrimming.com/poster.jpg"
    );
    assert_eq!(result["production_companies"][0]["name"], "Girls Rimming");
    assert_eq!(result["genres"][0]["name"], "Tag One");
    assert_eq!(result["genres"][1]["name"], "Tag Two");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
    assert_eq!(result["credits"]["cast"][1]["name"], "Ann Other");
}

#[test]
fn lethalpass_scene_maps_source_studio_and_date() {
    let result = fixture_run(
        "stash_lethalpass",
        "media.url",
        json!({"url": LETHAL_URL}),
        |url, _| {
            assert_eq!(url, LETHAL_URL);
            Ok(response(json!(LETHAL_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["id"], LETHAL_URL);
    assert_eq!(result["title"], "Lethal Title");
    assert_eq!(result["overview"], "Lethal description");
    assert_eq!(result["release_date"], "2020-01-05");
    assert_eq!(result["poster_path"], "https://cdn.lethalpass.com/p.jpg");
    assert_eq!(result["production_companies"][0]["name"], "Lethal Pass");
    assert_eq!(result["genres"][0]["name"], "Tag X");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
    assert_eq!(result["credits"]["cast"][1]["name"], "Ann Other");
}
