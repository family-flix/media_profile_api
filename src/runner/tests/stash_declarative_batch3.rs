use super::*;

const ADULTEMPIRE_URL: &str = "https://adultempire.com/12345/foo.html";
const ADULTEMPIRE_PAGE: &str = r##"<html><head>
<meta name="og:url" content="https://adultempire.com/12345/foo.html">
</head><body>
<div class="title-rating-section"><h1>Adult Empire Title</h1></div>
<div class="synopsis-content">A synopsis Show More</div>
<div><small>Released</small>Jan 05 2021</div>
<a id="front-cover" data-href="https://imgs1cdn.adultempire.com/12345/cover.jpg"><img></a>
<a label="Performer">Jane Doe</a><a label="Performer">John Roe</a>
<div><h2>Categories</h2><a label="Category">Tag One</a><a label="Category">Tag Two</a></div>
<a label="Director">Dir X</a>
<small>Studio</small><a>Studio Z</a>
</body></html>"##;

const STRIPZ_URL: &str = "https://www.stripzvr.com/scene/stripz-one/";
const STRIPZ_API: &str = "https://www.stripzvr.com/wp-json/wp/v2/pages?_embed=up&slug=stripz-one";
const STRIPZ_JSON: &str = r#"[{"yoast_head_json":{"og_title":"Stripz Scene Title","og_description":"A description","og_site_name":"StripzVR","og_image":[{"url":"https://cdn.stripzvr.com/cover.jpg"}]},"date_gmt":"2021-06-07T10:20:30","_embedded":{"up":[{"title":{"rendered":"Jane Doe &amp; John Roe - Tour"}}]}}]"#;

const HSTREAM_FILENAME: &str = "Nozoki Kanojo - 01 [1080p-x265][48fps][hstream.moe].mkv";
const HSTREAM_URL: &str = "https://hstream.moe/hentai/Nozoki-Kanojo-1";
const HSTREAM_PAGE: &str = r##"<html><head>
<meta property="og:image" content="https://cdn.hstream.moe/cover.jpg">
<meta property="og:url" content="https://hstream.moe/hentai/nozoki-kanojo-1">
</head><body>
<h1><a href="/hentai/nozoki-kanojo-1">HStream Title</a></h1>
<h2>Description</h2><p>A description</p>
<div><i class="fa fa-calendar"></i>2020-04-09 Added</div>
<h2>Genres</h2><div><a>Tag A</a><a>Tag B</a></div>
<a href="/studios/foo">Studio S</a>
</body></html>"##;

#[test]
fn adultempire_scene_maps_broad_xpath_fields() {
    let result = fixture_run(
        "stash_adultempire",
        "media.url",
        json!({"url": ADULTEMPIRE_URL}),
        |url, _| {
            assert_eq!(url, ADULTEMPIRE_URL);
            Ok(response(json!(ADULTEMPIRE_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["source"], "stash_adultempire");
    assert_eq!(result["adult"], true);
    assert_eq!(result["id"], ADULTEMPIRE_URL);
    assert_eq!(result["title"], "Adult Empire Title");
    assert_eq!(result["overview"], "A synopsis");
    assert_eq!(result["release_date"], "2021-01-05");
    assert_eq!(
        result["poster_path"],
        "https://imgs1cdn.adultempire.com/12345/cover.jpg"
    );
    assert_eq!(result["genres"][0]["name"], "Tag One");
    assert_eq!(result["genres"][1]["name"], "Tag Two");
    assert_eq!(result["production_companies"][0]["name"], "Studio Z");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
    assert_eq!(result["credits"]["cast"][1]["name"], "John Roe");
    assert_eq!(result["credits"]["crew"][0]["name"], "Dir X");
    assert_eq!(result["credits"]["crew"][0]["job"], "Director");
}

#[test]
fn stripzvr_json_decodes_entities_and_strips_tour_suffix() {
    let result = fixture_run(
        "stash_stripzvr",
        "media.url",
        json!({"url": STRIPZ_URL}),
        |url, _| {
            assert_eq!(url, STRIPZ_API);
            Ok(response(json!(STRIPZ_JSON)))
        },
    )
    .unwrap();
    assert_eq!(result["id"], "stripz-one");
    assert_eq!(result["homepage"], STRIPZ_URL);
    assert_eq!(result["title"], "Stripz Scene Title");
    assert_eq!(result["overview"], "A description");
    assert_eq!(result["release_date"], "2021-06-07");
    assert_eq!(result["poster_path"], "https://cdn.stripzvr.com/cover.jpg");
    assert_eq!(result["production_companies"][0]["name"], "StripzVR");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe & John Roe");
}

#[test]
fn hstream_fragment_resolves_filename_to_page() {
    let result = fixture_run(
        "stash_hstream",
        "media.fragment",
        json!({"filename": HSTREAM_FILENAME}),
        |url, _| {
            assert_eq!(url, HSTREAM_URL);
            Ok(response(json!(HSTREAM_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["id"], "Nozoki-Kanojo-1");
    assert_eq!(
        result["homepage"],
        "https://hstream.moe/hentai/nozoki-kanojo-1"
    );
    assert_eq!(result["title"], "HStream Title");
    assert_eq!(result["overview"], "A description");
    assert_eq!(result["release_date"], "2020-04-09");
    assert_eq!(result["poster_path"], "https://cdn.hstream.moe/cover.jpg");
    assert_eq!(result["genres"][0]["name"], "Tag A___Hentai");
    assert_eq!(result["genres"][1]["name"], "Tag B___Hentai");
    assert_eq!(result["production_companies"][0]["name"], "Studio S");
}
