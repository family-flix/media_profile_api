use super::*;

const SCENE_URL: &str = "https://members.gloryholeswallow.com/members/scenes/ghs123_vids.html";
const COOKIE: &str = "member=1";

const SCENE: &str = r##"<html><head>
<meta property="og:title" content="Gloryhole Scene (VIP1)">
<link rel="canonical" href="https://www.gloryholeswallow.com/members/scenes/ghs123_vids.html">
<base href="https://cdn.example.com">
</head><body>
<div class="objectInfo">
  <h1>fallback heading</h1>
  <p>Released <span>March 1, 2026</span></p>
  <div class="content"><p>First paragraph.</p><p>Second paragraph.</p></div>
  <p>Tags <a href="/members/tags/x">Tag A</a><a href="/members/tags/y">Tag B</a></p>
</div>
<div class="comment"><div class="date">March 3, 2026</div></div>
<script type="text/javascript">var useimage = "/members/assets/ghs123.jpg";</script>
<a title="select save as to download" href="/download/GHS123_hd.mp4">HD</a>
<a title="select save as to download" href="/download/GHS123_sd.mp4">SD</a>
</body></html>"##;

#[test]
fn gloryholeswallowmembers_scene_url_maps_metadata() {
    let result = fixture_run(
        "stash_gloryholeswallowmembers",
        "media.url",
        json!({ "url": SCENE_URL, "config": { "cookie": COOKIE } }),
        |url, options| {
            assert_eq!(url, SCENE_URL);
            assert_eq!(
                options.headers.get("Cookie"),
                Some(&"member=1; warn=true".to_string())
            );
            Ok(response(SCENE.into()))
        },
    )
    .unwrap();

    assert_eq!(result["source"], "stash_gloryholeswallowmembers");
    assert_eq!(result["adult"], true);
    assert_eq!(result["id"], "GHS123");
    assert_eq!(result["catalog_number"], "GHS123");
    assert_eq!(result["title"], "Gloryhole Scene (VIP1)");
    assert_eq!(result["release_date"], "2026-03-01");
    assert_eq!(result["overview"], "First paragraph. Second paragraph.");
    assert_eq!(
        result["poster_path"],
        "https://cdn.example.com/tour/assets/ghs123.jpg"
    );
    assert_eq!(
        result["production_companies"][0]["name"],
        "Gloryhole Swallow"
    );
    assert_eq!(result["genres"][0]["name"], "Tag A");
    assert_eq!(result["genres"][1]["name"], "Tag B");
    assert_eq!(result["genres"][2]["name"], "Bonus Scenes");
    assert_eq!(result["genres"].as_array().unwrap().len(), 3);
    assert_eq!(result["credits"]["cast"].as_array().unwrap().len(), 0);
}

#[test]
fn gloryholeswallowmembers_earlier_comment_date_overrides_release() {
    let scene = SCENE
        .replace(
            "Released <span>March 1, 2026</span>",
            "Released <span>March 10, 2026</span>",
        )
        .replace("(VIP1)", "")
        .replace(
            "<div class=\"date\">March 3, 2026</div>",
            "<div class=\"date\">March 1, 2026</div>",
        );
    let result = fixture_run(
        "stash_gloryholeswallowmembers",
        "media.url",
        json!({ "url": SCENE_URL, "config": { "cookie": COOKIE } }),
        move |_, _| Ok(response(scene.clone().into())),
    )
    .unwrap();

    assert_eq!(result["release_date"], "2026-03-01");
    let genres = result["genres"].as_array().unwrap();
    assert_eq!(genres.len(), 3);
    assert_eq!(genres[2]["name"], "Estimated Date");
}

#[test]
fn gloryholeswallowmembers_missing_release_uses_comment() {
    let scene = SCENE.replace("<p>Released <span>March 1, 2026</span></p>", "");
    let result = fixture_run(
        "stash_gloryholeswallowmembers",
        "media.url",
        json!({ "url": SCENE_URL, "config": { "cookie": COOKIE } }),
        move |_, _| Ok(response(scene.clone().into())),
    )
    .unwrap();

    assert_eq!(result["release_date"], "2026-03-03");
    assert_eq!(result["genres"][2]["name"], "Bonus Scenes");
    assert_eq!(result["genres"][3]["name"], "Estimated Date");
}

#[test]
fn gloryholeswallowmembers_cumpsters_studio_and_image_path() {
    let scene = SCENE.replace(
        "var useimage = \"/members/assets/ghs123.jpg\";",
        "var useimage = \"/members/assets/cump123.jpg\";",
    );
    let result = fixture_run(
        "stash_gloryholeswallowmembers",
        "media.url",
        json!({ "url": "https://members.cumpsters.com/members/scenes/cump123_vids.html", "config": { "cookie": COOKIE } }),
        move |_, _| Ok(response(scene.clone().into())),
    )
    .unwrap();

    assert_eq!(result["production_companies"][0]["name"], "Cumpsters");
    assert_eq!(
        result["poster_path"],
        "https://cdn.example.com/assets/cump123.jpg"
    );
}

#[test]
fn gloryholeswallowmembers_requires_cookie() {
    let error = fixture_run(
        "stash_gloryholeswallowmembers",
        "media.url",
        json!({ "url": SCENE_URL }),
        |_, _| panic!("must not fetch"),
    )
    .unwrap_err();
    assert!(error.to_string().contains("Cookie"), "{error}");
}

#[test]
fn gloryholeswallowmembers_rejects_missing_title() {
    let error = fixture_run(
        "stash_gloryholeswallowmembers",
        "media.url",
        json!({ "url": SCENE_URL, "config": { "cookie": COOKIE } }),
        |_, _| {
            Ok(response(
                "<html><body><p>Nothing here</p></body></html>".into(),
            ))
        },
    )
    .unwrap_err();
    assert!(error.to_string().contains("场景标题"), "{error}");
}

#[test]
fn gloryholeswallowmembers_rejects_foreign_host() {
    let error = fixture_run(
        "stash_gloryholeswallowmembers",
        "media.url",
        json!({ "url": "https://example.com/members/scenes/x_vids.html", "config": { "cookie": COOKIE } }),
        |_, _| panic!("must not fetch"),
    )
    .unwrap_err();
    assert!(error.to_string().contains("站点"), "{error}");
}
