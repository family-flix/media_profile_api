//! JAVLibrary answers Cloudflare with a 403 for plain HTTP. The script then opens
//! the page in a real browser, reads the solved cookies plus the User-Agent that
//! bound `cf_clearance`, and replays both on a single retry.

use super::*;

const DETAIL_URL: &str = "https://www.javlibrary.com/cn/abp-123.html";
const DETAIL_HTML: &str = r#"<html><head>
    <title>ABP-123 Sample</title>
    <meta property="og:title" content="Sample JAV Title">
    <meta property="og:image" content="https://images.example/cover.jpg">
    <meta name="description" content="Sample description">
</head><body>
    <span id="video_date"><span class="text">2020-01-02</span></span>
</body></html>"#;

const SEARCH_HTML: &str = r#"<html><head><title>JAVLibrary Search</title></head><body>
    <div class="videothumblist">
        <div class="video">
            <a href="/cn/abp-123.html" title="Sample JAV Title"><div class="title">Sample JAV Title</div></a>
            <img src="https://images.example/cover.jpg">
        </div>
    </div>
</body></html>"#;

/// An exact code (`vl_searchbyid.php?keyword=ABP-123`) 302-redirects to a single
/// detail page with no result cards. This page carries everything needed to
/// synthesize a one-element result.
const REDIRECT_HTML: &str = r#"<html><head>
    <title>ABP-123 Sample - JAVLibrary</title>
    <meta property="og:url" content="//www.javlibrary.com/cn/javlijqo4e.html">
    <meta property="og:title" content="ABP-123 Sample - JAVLibrary">
    <meta property="og:image" content="//img10.pixhost.org/images/84/cover.jpg">
</head><body>
    <div id="video_title"><h3 class="post-title text"><a href="/cn/javlijqo4e.html" rel="bookmark">ABP-123 Sample</a></h3></div>
</body></html>"#;

const BROWSER_UA: &str = "Mozilla/5.0 Test Chrome/152.0.0";

/// Browser mock for the 403 bootstrap: the `solve` op returns the challenge
/// cookies and the User-Agent that bound them.
fn bootstrap(expected_url: &str) -> impl FnMut(&str, &str) -> Result<Value> + 'static {
    let expected = expected_url.to_string();
    move |operation, args| {
        assert_eq!(operation, "solve");
        let args: Value = serde_json::from_str(args).unwrap();
        assert_eq!(args["url"].as_str(), Some(expected.as_str()));
        // Nameless and duplicate entries must not leak into the header.
        Ok(json!({
            "url": expected,
            "user_agent": BROWSER_UA,
            "cookies": [
                {"name": "cf_clearance", "value": "token123", "domain": ".javlibrary.com", "path": "/"},
                {"name": "dm", "value": "javlibrary", "domain": ".javlibrary.com", "path": "/"},
                {"name": "", "value": "skip"},
                {"name": "cf_clearance", "value": "duplicate"}
            ]
        }))
    }
}

#[test]
fn details_retry_replays_solved_cookies_and_user_agent_after_a_403() {
    let mut calls = 0;
    let result = fixture_fetch_browser_run(
        "javlibrary",
        "details",
        json!({"id": "/cn/abp-123.html"}),
        move |url, options| {
            calls += 1;
            assert_eq!(url, DETAIL_URL);
            if calls == 1 {
                assert!(!options.headers.contains_key("Cookie"));
                anyhow::bail!("upstream returned HTTP 403");
            }
            assert_eq!(
                options.headers.get("Cookie").map(String::as_str),
                Some("cf_clearance=token123; dm=javlibrary")
            );
            assert_eq!(
                options.headers.get("User-Agent").map(String::as_str),
                Some(BROWSER_UA)
            );
            Ok(response(json!(DETAIL_HTML)))
        },
        bootstrap(DETAIL_URL),
    )
    .unwrap();
    assert_eq!(result["id"], "/cn/abp-123.html");
    assert_eq!(result["title"], "Sample JAV Title");
    assert_eq!(result["release_date"], "2020-01-02");
    assert_eq!(result["overview"], "Sample description");
    assert_eq!(result["poster_path"], "https://images.example/cover.jpg");
    assert_eq!(result["media_type"], "movie");
}

#[test]
fn search_retry_after_a_403_returns_cards() {
    let mut calls = 0;
    let search_url = "https://www.javlibrary.com/cn/vl_searchbyid.php?keyword=ABP-123&page=1";
    let result = fixture_fetch_browser_run(
        "javlibrary",
        "search",
        json!({"keyword": "ABP-123", "page": 1}),
        move |url, options| {
            calls += 1;
            let parsed = Url::parse(url).unwrap();
            assert_eq!(parsed.path(), "/cn/vl_searchbyid.php");
            let params = parsed.query_pairs().collect::<BTreeMap<_, _>>();
            assert_eq!(params["keyword"], "ABP-123");
            assert_eq!(params["page"], "1");
            if calls == 1 {
                anyhow::bail!("upstream returned HTTP 403");
            }
            assert_eq!(
                options.headers.get("Cookie").map(String::as_str),
                Some("cf_clearance=token123; dm=javlibrary")
            );
            assert_eq!(
                options.headers.get("User-Agent").map(String::as_str),
                Some(BROWSER_UA)
            );
            Ok(json!({"text": SEARCH_HTML, "headers": [], "status": 200}))
        },
        bootstrap(search_url),
    )
    .unwrap();
    assert_eq!(result.as_array().unwrap().len(), 1);
    assert_eq!(result[0]["id"], "/cn/abp-123.html");
    assert_eq!(result[0]["title"], "Sample JAV Title");
    assert_eq!(
        result[0]["homepage"],
        "https://www.javlibrary.com/cn/abp-123.html"
    );
    assert_eq!(result[0]["poster_path"], "https://images.example/cover.jpg");
}

#[test]
fn search_redirected_to_a_detail_page_returns_one_result() {
    let mut calls = 0;
    let search_url = "https://www.javlibrary.com/cn/vl_searchbyid.php?keyword=ABP-123&page=1";
    let result = fixture_fetch_browser_run(
        "javlibrary",
        "search",
        json!({"keyword": "ABP-123", "page": 1}),
        move |url, options| {
            calls += 1;
            assert_eq!(url, search_url);
            if calls == 1 {
                anyhow::bail!("upstream returned HTTP 403");
            }
            assert_eq!(
                options.headers.get("Cookie").map(String::as_str),
                Some("cf_clearance=token123; dm=javlibrary")
            );
            assert_eq!(
                options.headers.get("User-Agent").map(String::as_str),
                Some(BROWSER_UA)
            );
            Ok(json!({"text": REDIRECT_HTML, "headers": [], "status": 200}))
        },
        bootstrap(search_url),
    )
    .unwrap();
    assert_eq!(result.as_array().unwrap().len(), 1);
    assert_eq!(result[0]["id"], "/cn/javlijqo4e.html");
    assert_eq!(result[0]["title"], "ABP-123 Sample");
    assert_eq!(
        result[0]["homepage"],
        "https://www.javlibrary.com/cn/javlijqo4e.html"
    );
    assert_eq!(
        result[0]["poster_path"],
        "https://img10.pixhost.org/images/84/cover.jpg"
    );
    assert_eq!(result[0]["media_type"], "movie");
}

#[test]
fn non_403_errors_do_not_open_the_browser() {
    let result = fixture_fetch_browser_run(
        "javlibrary",
        "details",
        json!({"id": "/cn/abp-123.html"}),
        |_, _| anyhow::bail!("upstream returned HTTP 500"),
        |operation, _| panic!("browser must not be opened for a non-403 error: {operation}"),
    );
    assert!(result.is_err());
    let message = format!("{:#}", result.unwrap_err());
    assert!(message.contains("HTTP 500"), "{message}");
}

#[test]
fn a_403_without_a_browser_bridge_surfaces_the_original_error() {
    let result = fixture_fetch_browser_run(
        "javlibrary",
        "details",
        json!({"id": "/cn/abp-123.html"}),
        |_, _| anyhow::bail!("upstream returned HTTP 403"),
        |_, _| anyhow::bail!("browser is not configured"),
    );
    assert!(result.is_err());
    let message = format!("{:#}", result.unwrap_err());
    assert!(message.contains("HTTP 403"), "{message}");
    assert!(!message.contains("browser is not configured"), "{message}");
}
