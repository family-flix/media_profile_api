use super::*;

const SCENE_URL: &str = "https://peterskingdom.com/video/scene-title";
const API_URL: &str = "https://peterskingdom.com/wp-json/wp/v2/videos/123";

const SCENE_PAGE: &str = r##"<html><head>
<link rel="https://api.w.org/" type="application/json" href="https://peterskingdom.com/wp-json/wp/v2/videos/123">
</head><body>
<span>Starring <a href="https://peterskingdom.com/performers/jane-doe">Jane Doe</a></span>
<li class="single-video__cast-list-item" data-balloon="Ann Lee"><a href="/performers/ann-lee"></a></li>
</body></html>"##;

fn video() -> Value {
    json!({
        "title": {"rendered": "Scene &amp; Title"},
        "link": SCENE_URL,
        "date": "2023-11-05T10:00:00",
        "content": {"rendered": "<p>Hello <b>world</b></p>"},
        "_embedded": {
            "wp:featuredmedia": [{"source_url": "https://peterskingdom.com/wp-content/cover.jpg"}],
            "wp:term": [
                [{"taxonomy": "video-category", "name": "MILF"}],
                [{"taxonomy": "post_tag", "name": "ignored"}]
            ]
        }
    })
}

#[test]
fn peterskingdom_scene_url_maps_details_and_performers() {
    let scene_page = SCENE_PAGE;
    let payload = video();
    let embed_url = format!("{API_URL}?_embed=1");
    let result = fixture_run(
        "stash_peterskingdom",
        "media.url",
        json!({"url": SCENE_URL}),
        move |url, _| match url {
            u if u == SCENE_URL => Ok(response(json!(scene_page))),
            u if u == embed_url.as_str() => Ok(response(payload.clone())),
            "https://peterskingdom.com/wp-json" => Ok(response(json!({"name": "Peter's Kingdom"}))),
            other => panic!("unexpected fetch: {other}"),
        },
    )
    .unwrap();
    assert_eq!(result["source"], "stash_peterskingdom");
    assert_eq!(result["adult"], true);
    assert_eq!(result["title"], "Scene & Title");
    assert_eq!(result["overview"], "Hello world");
    assert_eq!(result["release_date"], "2023-11-05");
    assert_eq!(result["homepage"], SCENE_URL);
    assert_eq!(
        result["poster_path"],
        "https://peterskingdom.com/wp-content/cover.jpg"
    );
    let genres: Vec<_> = result["genres"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["name"].as_str().unwrap())
        .collect();
    assert_eq!(genres, ["MILF"]);
    assert_eq!(result["production_companies"][0]["name"], "Peter's Kingdom");
    let cast: Vec<_> = result["credits"]["cast"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(cast, ["Jane Doe", "Ann Lee"]);
}

#[test]
fn peterskingdom_without_a_wordpress_link_is_an_error() {
    let result = fixture_run(
        "stash_peterskingdom",
        "media.url",
        json!({"url": SCENE_URL}),
        |_, _| Ok(response(json!("<html><body>no link</body></html>"))),
    );
    assert!(result.is_err());
}

#[test]
fn peterskingdom_rejects_foreign_host() {
    let result = fixture_run(
        "stash_peterskingdom",
        "media.url",
        json!({"url": "https://example.com/video/x"}),
        |_, _| panic!("no fetch expected for a foreign host"),
    );
    assert!(result.is_err());
}
