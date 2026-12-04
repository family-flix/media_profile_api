use super::*;

const TOUR_URL: &str = "https://premiumbukkake.com/tour2/updates/sample-scene.html";
const FREE_URL: &str = "https://free.premiumbukkake.com/updates/sample-scene.html";

fn page(text: &str) -> Value {
    json!({"text": text, "headers": [], "status": 200})
}

fn missing() -> Value {
    json!({"text": "", "headers": [], "status": 404})
}

fn tour_page() -> String {
    r##"<html><body>
<div class="section tour">
  <h2 class="slide_title">Sample Scene Title</h2>
  <p class="slide_text">First part of details.</p>
  <div class="slide_avatar"><img data-src="/tour2/content/002/PB_462_sample/12.jpg"></div>
  <div class="slide_info_row"><span>Posted April 05, 2023</span></div>
  <div class="slide_info_row">Categories: <a href="#">Bukkake</a><a href="#">POV</a></div>
  <div class="slide_info_row">Pornstars: <a href="/pornstars/jane">Jane Doe</a><a href="/pornstars/sara">Sara Lee</a></div>
</div>
</body></html>"##
        .to_string()
}

fn title_only_tour() -> String {
    r#"<html><body>
<div class="section tour"><h2 class="slide_title">Sample Scene Title</h2></div>
</body></html>"#
        .to_string()
}

fn free_ld(details: bool) -> String {
    let description = if details {
        r#""description":"A richer free description.","#
    } else {
        ""
    };
    format!(
        r#"<html><head><script type="application/ld+json">{{{description}"uploadDate":"2022-01-09","thumbnailUrl":"/thumbs/free.jpg","actor":"Jane Doe, Sara Lee, Bukkake"}}</script></head></html>"#
    )
}

#[test]
fn premiumbukkake_tour_url_maps_scene() {
    let tour = tour_page();
    let result = fixture_run(
        "stash_premiumbukkake",
        "media.url",
        json!({"url": TOUR_URL}),
        move |url, options| {
            assert!(options.headers.contains_key("User-Agent"));
            if url == TOUR_URL {
                return Ok(page(&tour));
            }
            assert_eq!(url, FREE_URL);
            Ok(missing())
        },
    )
    .unwrap();

    assert_eq!(result["source"], "stash_premiumbukkake");
    assert_eq!(result["adult"], true);
    assert_eq!(result["title"], "Sample Scene Title");
    assert_eq!(result["catalog_number"], "PB_462");
    assert_eq!(result["release_date"], "2023-04-05");
    assert_eq!(result["overview"], "First part of details.");
    assert_eq!(result["homepage"], TOUR_URL);
    assert_eq!(
        result["poster_path"],
        "https://premiumbukkake.com/tour2/content/002/PB_462_sample/0.jpg"
    );
    assert_eq!(result["production_companies"][0]["name"], "Premium Bukkake");
    assert_eq!(result["genres"][0]["name"], "Bukkake");
    assert_eq!(result["genres"][1]["name"], "POV");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
    assert_eq!(result["credits"]["cast"][1]["name"], "Sara Lee");
}

#[test]
fn premiumbukkake_members_url_derives_sibling_urls() {
    let tour = tour_page();
    let result = fixture_run(
        "stash_premiumbukkake",
        "media.url",
        json!({"url": "https://members.premiumbukkake.com/scenes/sample-scene_vids.html"}),
        move |url, _| {
            if url == TOUR_URL {
                return Ok(page(&tour));
            }
            assert_eq!(url, FREE_URL);
            Ok(missing())
        },
    )
    .unwrap();
    assert_eq!(result["homepage"], TOUR_URL);
    assert_eq!(result["title"], "Sample Scene Title");
}

#[test]
fn premiumbukkake_free_jsonld_fills_missing_fields() {
    let tour = title_only_tour();
    let free = free_ld(true);
    let result = fixture_run(
        "stash_premiumbukkake",
        "media.url",
        json!({"url": TOUR_URL}),
        move |url, _| {
            if url == TOUR_URL {
                return Ok(page(&tour));
            }
            assert_eq!(url, FREE_URL);
            Ok(page(&free))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Sample Scene Title");
    assert_eq!(result["overview"], "A richer free description.");
    assert_eq!(result["release_date"], "2022-01-09");
    assert_eq!(
        result["poster_path"],
        "https://premiumbukkake.com/thumbs/free.jpg"
    );
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
    assert_eq!(result["credits"]["cast"][1]["name"], "Sara Lee");
    assert_eq!(result["genres"][0]["name"], "Bukkake");
}

#[test]
fn premiumbukkake_strips_camera_from_free_url() {
    let tour = tour_page();
    let result = fixture_run(
        "stash_premiumbukkake",
        "media.url",
        json!({"url": "https://premiumbukkake.com/tour2/updates/sample-scene-first-camera.html"}),
        move |url, _| {
            if url == "https://premiumbukkake.com/tour2/updates/sample-scene-first-camera.html" {
                return Ok(page(&tour));
            }
            assert_eq!(
                url,
                "https://free.premiumbukkake.com/updates/sample-scene.html"
            );
            Ok(missing())
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Sample Scene Title");
}

#[test]
fn premiumbukkake_missing_title_errors() {
    let free = free_ld(true);
    let error = fixture_run(
        "stash_premiumbukkake",
        "media.url",
        json!({"url": TOUR_URL}),
        move |url, _| {
            if url == TOUR_URL {
                return Ok(missing());
            }
            Ok(page(&free))
        },
    )
    .unwrap_err();
    assert!(error.to_string().contains("标题"), "{error}");
}

#[test]
fn premiumbukkake_rejects_foreign_host() {
    let error = fixture_run(
        "stash_premiumbukkake",
        "media.url",
        json!({"url": "https://example.com/updates/sample-scene.html"}),
        |_, _| panic!("must not fetch"),
    )
    .unwrap_err();
    assert!(error.to_string().contains("站点"), "{error}");
}
