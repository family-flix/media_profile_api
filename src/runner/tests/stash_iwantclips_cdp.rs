use super::*;

const SEARCH: &str = r#"<html><body><ul>
    <li class="ais-Hits-item"><div class="clip">
        <div class="clip-thumb-16-9 visible-xs"><a href="/video/one"><img alt="Clip One" data-original="https://cdn.iwantclips.com/one.jpg"></a></div>
        <div class="content-extended">
            <div class="content-description"><p>Overview one.</p></div>
            <div class="content-categories"><span class="subtitle-2">tag1, tag2</span></div>
        </div>
        <div class="content-footer visible-xs"><div class="content-price"><a title="Studio One">$</a></div></div>
    </div></li>
</ul></body></html>"#;

const SCENE: &str = r#"<html><head>
    <link rel="canonical" href="https://iwantclips.com/video/one">
    <meta name="og:image" content="https://cdn.iwantclips.com/123_clip.mp4">
</head><body>
    <h1 class="no-style">Clip One</h1>
    <a class="modelLink">Jane Doe</a>
    <div class="col-xs-12 date fix"><span><em>Published Jan 2, 2024</em></span></div>
    <div class="col-xs-12 description fix"><span>Overview one.</span></div>
    <div class="col-xs-12 hashtags hashtags-grey fix"><span><em>Keywords: tag1, tag2</em></span></div>
    <div class="col-xs-12 category fix"><a>tag3</a></div>
</body></html>"#;

const ARTISTS: &str = r#"<html><body><ul>
    <li class="ais-Hits-item grid-artist-item">
        <div class="featured-store-avatar"><a href="/artist/jane"><img></a></div>
        <div class="roundPic m-b-sm"><img src="https://cdn.iwantclips.com/jane.jpg"></div>
        <h5 class="featured-store-name">Jane Doe</h5>
    </li>
</ul></body></html>"#;

fn pages() -> impl FnMut(&str, &str) -> Result<Value> + 'static {
    move |operation, args| {
        assert_eq!(operation, "source");
        let args: Value = serde_json::from_str(args).unwrap();
        assert_eq!(args["cookies"].as_str(), Some("iwc-new-design=on"));
        let url = args["url"].as_str().unwrap();
        let html = if url.contains("/search/advsearch") {
            SEARCH
        } else if url.contains("/artists") {
            ARTISTS
        } else {
            SCENE
        };
        Ok(json!({ "text": html, "url": url, "title": "" }))
    }
}

#[test]
fn iwantclips_media_search_parses_clips_with_cookie() {
    let result = fixture_browser_run(
        "stash_iwantclips_cdp",
        "media.search",
        json!({ "keyword": "Clip One" }),
        pages(),
    )
    .unwrap();
    let rows = result.as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["title"], "Clip One");
    assert_eq!(rows[0]["homepage"], "https://iwantclips.com/video/one");
    assert_eq!(rows[0]["poster_path"], "https://cdn.iwantclips.com/one.jpg");
}

#[test]
fn iwantclips_media_fragment_resolves_first_clip() {
    let result = fixture_browser_run(
        "stash_iwantclips_cdp",
        "media.fragment",
        json!({ "title": "Clip One" }),
        pages(),
    )
    .unwrap();
    assert_eq!(result["title"], "Clip One");
    assert_eq!(result["homepage"], "https://iwantclips.com/video/one");
    assert_eq!(result["release_date"], "2024-01-02");
    assert_eq!(
        result["poster_path"],
        "https://cdn.iwantclips.com/t_123_clip.jpg"
    );
    assert_eq!(result["production_companies"][0]["name"], "Jane Doe");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
    assert_eq!(result["genres"][0]["name"], "tag1");
    assert_eq!(result["genres"][2]["name"], "tag3");
}

#[test]
fn iwantclips_performer_search_lists_artists_with_cookie() {
    let result = fixture_browser_run(
        "stash_iwantclips_cdp",
        "performer.search",
        json!({ "keyword": "Jane" }),
        pages(),
    )
    .unwrap();
    let rows = result.as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["name"], "Jane Doe");
    assert_eq!(rows[0]["id"], "https://iwantclips.com/artist/jane");
    assert_eq!(rows[0]["image"], "https://cdn.iwantclips.com/jane.jpg");
}
