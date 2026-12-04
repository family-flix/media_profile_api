//! The 12 declarative `driver.useCDP: true` rules fetch their page through the
//! browser bridge instead of `__fetch`. Each test installs a browser mock and
//! asserts the operation/URL, then checks the metadata the XPath fields derive.

use super::*;

/// Browser mock for `source` operations: asserts the operation and URL, and
/// returns the supplied HTML as the rendered page text.
fn source(expected: &str, html: &str) -> impl FnMut(&str, &str) -> Result<Value> + 'static {
    let expected = expected.to_string();
    let html = html.to_string();
    move |operation, args| {
        assert_eq!(operation, "source");
        let args: Value = serde_json::from_str(args).unwrap();
        assert_eq!(args["url"].as_str(), Some(expected.as_str()));
        Ok(json!({ "text": html, "url": expected, "title": "" }))
    }
}

fn run_source(id: &str, url: &str, html: &str) -> Value {
    fixture_browser_run(id, "media.url", json!({ "url": url }), source(url, html)).unwrap()
}

#[test]
fn aussiefelatioqueens_routes_scene_through_browser() {
    let url = "https://aussiefellatioqueens.com/video/1";
    let html = r#"<html><body>
        <h2 class="video-title fleft text-color-3"><span>Studio</span><span>Aussie Scene</span></h2>
    </body></html>"#;
    let result = run_source("stash_aussiefelatioqueens", url, html);
    assert_eq!(result["title"], "Aussie Scene");
    assert_eq!(result["homepage"], url);
}

#[test]
fn caribbeancom_forwards_driver_cookies_and_parses_date() {
    let url = "https://www.caribbeancom.com/moviepages/010224-001/index.html";
    let html = r##"<html><body>
        <div id="moviepages"><div class="heading"><h1>Caribbean Scene</h1></div></div>
        <a href="https://www.caribbeancom.com/member/movies/010224-001/stuff">x</a>
        <ul class="footer-copyright"><li>&copy; caribbeancom.com</li></ul>
    </body></html>"##;
    let expected = url.to_string();
    let result = fixture_browser_run(
        "stash_caribbeancom_jp",
        "media.url",
        json!({ "url": url }),
        move |operation, args| {
            assert_eq!(operation, "source");
            let args: Value = serde_json::from_str(args).unwrap();
            assert_eq!(args["url"].as_str(), Some(expected.as_str()));
            assert_eq!(args["cookies"].as_str(), Some("cebsp_=3; cebs=1; _gat=1"));
            Ok(json!({ "text": html, "url": expected, "title": "" }))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Caribbean Scene");
    assert_eq!(result["catalog_number"], "010224-001");
    assert_eq!(result["release_date"], "2024-01-02");
    assert_eq!(result["production_companies"][0]["name"], "Caribbeancom");
}

#[test]
fn dirtyflix_drops_empty_placeholder_headers() {
    let url = "https://members.dirtyflix.com/en/watch/123";
    let html = r#"<html><body>
        <div class="entry-container"><div class="title"><h3>Dirty Scene</h3></div></div>
        <div class="movie-info"><div class="text"><div class="date">Added: Jan 2, 2024</div></div></div>
    </body></html>"#;
    let expected = url.to_string();
    let result = fixture_browser_run(
        "stash_dirtyflix",
        "media.url",
        json!({ "url": url }),
        move |operation, args| {
            assert_eq!(operation, "source");
            let args: Value = serde_json::from_str(args).unwrap();
            // The upstream driver lists blank User-Agent/Cookie placeholders;
            // they must not shadow the per-user config, so neither is sent.
            assert!(args.get("cookies").is_none());
            assert!(args.get("user_agent").is_none());
            assert!(args["headers"].get("User-Agent").is_none());
            assert!(args["headers"].get("Cookie").is_none());
            Ok(json!({ "text": html, "url": expected, "title": "" }))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Dirty Scene");
    assert_eq!(result["release_date"], "2024-01-02");
}

#[test]
fn frolicme_fetches_rendered_page_and_strips_title_suffix() {
    let url = "https://frolicme.com/films/1";
    let html = r#"<html><body>
        <div class="entry-title">Some Film - Film</div>
        <script type="application/ld+json">{"datePublished":"2024-01-02"}</script>
    </body></html>"#;
    let result = run_source("stash_frolicme", url, html);
    assert_eq!(result["title"], "Some Film");
    assert_eq!(result["release_date"], "2024-01-02");
}

#[test]
fn houseofgord_forwards_cookie_and_user_agent() {
    let url = "https://houseofgord.com/d/123";
    let html = r#"<html><body>
        <div id="main_content">
            <div class="text-2xl">Gord Scene</div>
            <div class="text-lg md:text-xl">Video 2 Jan 2024</div>
        </div>
    </body></html>"#;
    let expected = url.to_string();
    let result = fixture_browser_run(
        "stash_houseofgord",
        "media.url",
        json!({ "url": url }),
        move |operation, args| {
            assert_eq!(operation, "source");
            let args: Value = serde_json::from_str(args).unwrap();
            assert_eq!(args["cookies"].as_str(), Some("legal_accepted2=true"));
            assert_eq!(args["user_agent"].as_str(), Some("stash-scraper/1.0"));
            Ok(json!({ "text": html, "url": expected, "title": "" }))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Gord Scene");
    assert_eq!(result["release_date"], "2024-01-02");
}

#[test]
fn irmaosdotados_rewrites_template_and_reads_meta() {
    let url = "https://irmaosdotados.com.br/video/123";
    let expected = "https://irmaosdotados.com.br/idioma.php?lgn=en&pg=/video/123";
    let html = r#"<html><head>
        <meta property="og:title" content="Irmaos Scene">
        <meta property="og:site_name" content="Irmaos Dotados">
    </head><body></body></html>"#;
    let result = fixture_browser_run(
        "stash_irmaosdotados",
        "media.url",
        json!({ "url": url }),
        source(expected, html),
    )
    .unwrap();
    assert_eq!(result["title"], "Irmaos Scene");
    assert_eq!(result["production_companies"][0]["name"], "Irmaos Dotados");
}

#[test]
fn lordaardvark_reads_scene_meta_and_date() {
    let url = "https://lordaardvark.com/films/x";
    let html = r#"<html><head>
        <meta property="video:release_date" content="2024-01-02">
    </head><body>
        <div class="player-overlay-title"><h1>Aardvark Scene</h1></div>
    </body></html>"#;
    let result = run_source("stash_lordaardvark", url, html);
    assert_eq!(result["title"], "Aardvark Scene");
    assert_eq!(result["release_date"], "2024-01-02");
}

#[test]
fn milovana_strips_brackets_and_forwards_user_agent() {
    let url = "https://milovana.com/forum/viewtopic.php?t=1";
    let html = r#"<html><body>
        <div id="page-body"><h2 class="topic-title"><a href="./viewtopic.php?t=1&amp;sid=abc">[1] Some Title</a></h2></div>
        <div class="postbody"><h3 class="first">First</h3>
            <p class="author"><time datetime="2024-01-02T10:00:00">Jan 2</time><a class="username">Author</a></p>
        </div>
    </body></html>"#;
    let expected = url.to_string();
    let result = fixture_browser_run(
        "stash_milovana",
        "media.url",
        json!({ "url": url }),
        move |operation, args| {
            assert_eq!(operation, "source");
            let args: Value = serde_json::from_str(args).unwrap();
            assert_eq!(args["user_agent"].as_str(), Some("stash-scraper/1.0.0"));
            Ok(json!({ "text": html, "url": expected, "title": "" }))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Some Title");
    assert_eq!(result["release_date"], "2024-01-02");
}

#[test]
fn mycherrycrush_forwards_user_agent_and_parses_date() {
    let url = "https://mycherrycrush.com/123";
    let html = r#"<html><head>
        <link rel="canonical" href="https://mycherrycrush.com/123">
    </head><body>
        <h1 class="entry-title">Cherry Scene</h1>
        <span class="entry-date">January 2, 2024</span>
    </body></html>"#;
    let expected = url.to_string();
    let result = fixture_browser_run(
        "stash_mycherrycrush",
        "media.url",
        json!({ "url": url }),
        move |operation, args| {
            assert_eq!(operation, "source");
            let args: Value = serde_json::from_str(args).unwrap();
            assert_eq!(args["user_agent"].as_str(), Some("stash/1.0.0"));
            Ok(json!({ "text": html, "url": expected, "title": "" }))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Cherry Scene");
    assert_eq!(result["release_date"], "2024-01-02");
}

#[test]
fn nvgnetwork_reads_title_and_date() {
    let url = "https://vip.netvideogirls.com/members/video/1";
    let html = r#"<html><head><title>Site / The Scene / X</title></head><body>
        <div class="tool_inform"><i class="icon-calendar"></i><span>Jan 2, 2024</span></div>
    </body></html>"#;
    let result = run_source("stash_nvgnetwork", url, html);
    assert_eq!(result["title"], "The Scene");
    assert_eq!(result["release_date"], "2024-01-02");
}

#[test]
fn realitystudio_reads_gallery_name_title_and_date() {
    let url = "https://cumcountdown.com/gallery.html?1";
    let html = r#"<html><head><title>Cum Countdown</title></head><body>
        <div id="galleryname">01/02/24 Scene Name</div>
    </body></html>"#;
    let result = run_source("stash_realitystudio", url, html);
    assert_eq!(result["title"], "Scene Name");
    assert_eq!(result["release_date"], "2024-01-02");
    assert_eq!(result["production_companies"][0]["name"], "Cum Countdown");
}

#[test]
fn strokies_reads_title_and_date() {
    let url = "https://strokies.com/video/1";
    let html = r#"<html><body>
        <h1 class="video-title">Strokies Scene</h1>
        <div><p>Added on: Jan 2, 2024</p></div>
    </body></html>"#;
    let result = run_source("stash_strokies", url, html);
    assert_eq!(result["title"], "Strokies Scene");
    assert_eq!(result["release_date"], "2024-01-02");
}

#[test]
fn cdp_scripts_reject_foreign_urls_without_fetching() {
    let ids = [
        "stash_aussiefelatioqueens",
        "stash_caribbeancom_jp",
        "stash_dirtyflix",
        "stash_frolicme",
        "stash_houseofgord",
        "stash_irmaosdotados",
        "stash_lordaardvark",
        "stash_milovana",
        "stash_mycherrycrush",
        "stash_nvgnetwork",
        "stash_realitystudio",
        "stash_strokies",
    ];
    for id in ids {
        let error = run(
            &script(id),
            "media.url",
            json!({ "url": "https://example.invalid/video/1" }),
            Duration::from_secs(2),
        )
        .unwrap_err();
        assert!(
            format!("{error:#}").contains("does not belong"),
            "{id}: {error:#}"
        );
    }
}
