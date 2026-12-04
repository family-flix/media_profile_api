use super::*;

const HUB_FEED: &str = "https://nastyclub.com/api/feed";
const SCENE_URL: &str = "https://nastyclub.com/video/sample-scene";

fn body(text: impl Into<String>) -> Value {
    json!({"text": text.into(), "headers": [], "status": 200})
}

fn data_row(id: &str, link: &str, title: &str) -> Vec<String> {
    vec![
        id.to_string(),
        link.to_string(),
        title.to_string(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
    ]
}

fn csv<S: AsRef<str>>(rows: Vec<Vec<S>>) -> String {
    let mut out = String::new();
    for fields in rows {
        let encoded = fields
            .iter()
            .map(|field| {
                let field = field.as_ref();
                if field.contains(',') || field.contains('"') || field.contains('\n') {
                    format!("\"{}\"", field.replace('"', "\"\""))
                } else {
                    field.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join(",");
        out.push_str(&encoded);
        out.push('\n');
    }
    out
}

fn serve_feed(url: &str, feeds: &[(String, String)]) -> Value {
    for (endpoint, text) in feeds {
        if url == endpoint {
            return body(text.clone());
        }
    }
    body("")
}

#[test]
fn nastyclub_url_maps_feed_scene() {
    let hub = csv(vec![vec![
        "101",
        "https://bangvan.com/video/sample-scene",
        "Sample Scene Title",
        "A sample description, with comma.",
        "Tag One, Tag Two",
        "Jane Doe, Sara Lee",
        "600",
        "2023-04-05T10:00:00+00:00",
        "https://cdn.example/thumb.jpg",
        "ignored",
    ]]);
    let bangvan = csv(vec![data_row(
        "101",
        "https://bangvan.com/video/sample-scene",
        "Sample Scene Title",
    )]);
    let feeds = [
        (HUB_FEED.to_string(), hub),
        ("https://bangvan.com/api/feed".to_string(), bangvan),
    ];

    let result = fixture_run(
        "stash_nastyclub",
        "media.url",
        json!({"url": SCENE_URL}),
        move |url, _| Ok(serve_feed(url, &feeds)),
    )
    .unwrap();

    assert_eq!(result["source"], "stash_nastyclub");
    assert_eq!(result["adult"], true);
    assert_eq!(result["title"], "Sample Scene Title");
    assert_eq!(result["overview"], "A sample description, with comma.");
    assert_eq!(result["release_date"], "2023-04-05");
    assert_eq!(result["runtime"], 600);
    assert_eq!(result["poster_path"], "https://cdn.example/thumb.jpg");
    // The canonical URL moves to the resolved channel host.
    assert_eq!(result["homepage"], "https://bangvan.com/video/sample-scene");
    assert_eq!(result["production_companies"][0]["name"], "BangVan");
    assert_eq!(result["production_companies"][1]["name"], "Nasty Club");
    assert_eq!(result["genres"][0]["name"], "Tag One");
    assert_eq!(result["genres"][1]["name"], "Tag Two");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
    assert_eq!(result["credits"]["cast"][1]["name"], "Sara Lee");
}

#[test]
fn nastyclub_prefers_input_channel() {
    let row = data_row(
        "202",
        "https://homemade.xxx/video/bang-scene",
        "Preferred Channel Scene",
    );
    let hub = csv(vec![row.clone()]);
    let bangvan = csv(vec![row.clone()]);
    let homemade = csv(vec![row]);
    let feeds = [
        (HUB_FEED.to_string(), hub),
        ("https://bangvan.com/api/feed".to_string(), bangvan),
        ("https://homemade.xxx/api/feed".to_string(), homemade),
    ];

    let result = fixture_run(
        "stash_nastyclub",
        "media.url",
        json!({"url": "https://bangvan.com/video/bang-scene"}),
        move |url, _| Ok(serve_feed(url, &feeds)),
    )
    .unwrap();

    assert_eq!(result["title"], "Preferred Channel Scene");
    assert_eq!(result["production_companies"][0]["name"], "BangVan");
    assert_eq!(result["homepage"], "https://bangvan.com/video/bang-scene");
}

#[test]
fn nastyclub_falls_back_to_scene_page() {
    let page = r##"<html><body>
<div class="tab-title">  Page Scene Title  </div>
<div class="up_description">
  First line.
  Second line.
</div>
<video id="video-player" poster="https://cdn.example/page.jpg"></video>
<div class="up_starring"><a> Jane Doe </a><a> Sara Lee </a></div>
</body></html>"##;
    let page_url = "https://pickup.club/video/page-scene";

    let result = fixture_run(
        "stash_nastyclub",
        "media.url",
        json!({"url": page_url}),
        move |url, _| {
            if url == HUB_FEED {
                return Ok(body(""));
            }
            assert_eq!(url, page_url);
            Ok(body(page))
        },
    )
    .unwrap();

    assert_eq!(result["title"], "Page Scene Title");
    assert_eq!(result["overview"], "First line. Second line.");
    assert_eq!(result["poster_path"], "https://cdn.example/page.jpg");
    assert_eq!(result["production_companies"][0]["name"], "Pickup Club");
    assert_eq!(result["production_companies"][1]["name"], "Nasty Club");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
    assert_eq!(result["credits"]["cast"][1]["name"], "Sara Lee");
}

#[test]
fn nastyclub_search_ranks_by_similarity() {
    let hub = csv(vec![
        vec![
            "1",
            "https://bangvan.com/video/a",
            "Morning Cravings",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
        ],
        vec![
            "2",
            "https://bangvan.com/video/b",
            "Evening Delight",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
        ],
        vec![
            "3",
            "https://bangvan.com/video/c",
            "Morning Cravings Part 2",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
        ],
    ]);
    let bangvan = csv(vec![
        data_row("1", "https://bangvan.com/video/a", "Morning Cravings"),
        data_row("2", "https://bangvan.com/video/b", "Evening Delight"),
        data_row(
            "3",
            "https://bangvan.com/video/c",
            "Morning Cravings Part 2",
        ),
    ]);
    let feeds = [
        (HUB_FEED.to_string(), hub),
        ("https://bangvan.com/api/feed".to_string(), bangvan),
    ];

    let result = fixture_run(
        "stash_nastyclub",
        "media.search",
        json!({"keyword": "Morning Cravings"}),
        move |url, _| Ok(serve_feed(url, &feeds)),
    )
    .unwrap();

    let scenes = result.as_array().unwrap();
    assert_eq!(scenes.len(), 2);
    assert_eq!(scenes[0]["title"], "Morning Cravings");
    assert_eq!(scenes[1]["title"], "Morning Cravings Part 2");
}

#[test]
fn nastyclub_fragment_resolves_by_title() {
    let hub = csv(vec![data_row(
        "1",
        "https://bangvan.com/video/morning-cravings",
        "Morning Cravings",
    )]);
    let bangvan = csv(vec![data_row(
        "1",
        "https://bangvan.com/video/morning-cravings",
        "Morning Cravings",
    )]);
    let feeds = [
        (HUB_FEED.to_string(), hub),
        ("https://bangvan.com/api/feed".to_string(), bangvan),
    ];

    let result = fixture_run(
        "stash_nastyclub",
        "media.fragment",
        json!({"title": "Morning Cravings"}),
        move |url, _| Ok(serve_feed(url, &feeds)),
    )
    .unwrap();

    assert_eq!(result["title"], "Morning Cravings");
    assert_eq!(
        result["homepage"],
        "https://bangvan.com/video/morning-cravings"
    );
    assert_eq!(result["production_companies"][0]["name"], "BangVan");
}

#[test]
fn nastyclub_fragment_no_match_errors() {
    let hub = csv(vec![data_row(
        "1",
        "https://bangvan.com/video/x",
        "Morning Cravings",
    )]);
    let feeds = [(HUB_FEED.to_string(), hub)];

    let error = fixture_run(
        "stash_nastyclub",
        "media.fragment",
        json!({"title": "Totally Different Thing"}),
        move |url, _| Ok(serve_feed(url, &feeds)),
    )
    .unwrap_err();
    assert!(error.to_string().contains("未找到"), "{error}");
}

#[test]
fn nastyclub_rejects_foreign_host() {
    let error = fixture_run(
        "stash_nastyclub",
        "media.url",
        json!({"url": "https://example.com/video/x"}),
        |_, _| panic!("must not fetch"),
    )
    .unwrap_err();
    assert!(error.to_string().contains("站点"), "{error}");
}
