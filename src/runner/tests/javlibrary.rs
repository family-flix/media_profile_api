//! JAVLibrary stays in the sandbox browser for both navigation and rendered
//! content. A synthetic control API verifies that no upstream fetch is used.
use super::outer_browser::{reply, server};
use super::*;
use crate::outer_browser::OuterBrowser;

const SEARCH_URL: &str = "https://www.javlibrary.com/cn/vl_searchbyid.php?keyword=ABP-123&page=1";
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
const REDIRECT_HTML: &str = r#"<html><head>
    <title>ABP-123 Sample - JAVLibrary</title>
    <meta property="og:url" content="//www.javlibrary.com/cn/javlijqo4e.html">
    <meta property="og:title" content="ABP-123 Sample - JAVLibrary">
    <meta property="og:image" content="//img10.pixhost.org/images/84/cover.jpg">
</head><body>
    <div id="video_title"><h3 class="post-title text"><a href="/cn/javlijqo4e.html" rel="bookmark">ABP-123 Sample</a></h3></div>
</body></html>"#;

fn run_browser(operation: &str, input: Value, base: &str) -> Result<Value> {
    FETCH.with(|mock| {
        *mock.borrow_mut() = Some(Box::new(|_, _| {
            panic!("JAVLibrary must read the sandbox DOM instead of fetching upstream")
        }))
    });
    let result = run_with_context(
        &script("javlibrary"),
        operation,
        input,
        Duration::from_secs(60),
        RunServices {
            outer_browser: Some(Arc::new(
                OuterBrowser::new(base, "test-secret", "sb_test").unwrap(),
            )),
            ..RunServices::default()
        },
    );
    FETCH.with(|mock| *mock.borrow_mut() = None);
    result
}

fn fixture_content_run(
    operation: &str,
    input: Value,
    url: &str,
    final_url: &str,
    page_url: &str,
    html: &str,
) -> Result<Value> {
    let (base, task) = server(vec![
        reply(
            "POST",
            "/sandbox/sb_test/browser/navigate",
            json!({"solver_budget":true,"url":url}),
            // Deliberately return different HTML: the script must read the live
            // rendered DOM through the content endpoint after solving.
            json!({"url":final_url,"flaresolverr":1,"solution":{"html":"unused solver HTML"}}),
        ),
        reply(
            "POST",
            "/sandbox/sb_test/browser/content",
            json!({}),
            json!({"url":page_url,"title":"JAVLibrary","content":html}),
        ),
    ]);
    let result = run_browser(operation, input, &base);
    task.join().unwrap();
    result
}

pub(super) fn fixture_page_run(
    operation: &str,
    input: Value,
    url: &str,
    html: &str,
) -> Result<Value> {
    fixture_content_run(operation, input, url, url, url, html)
}

#[test]
fn details_read_rendered_html_from_the_solved_sandbox_session() {
    let result = fixture_page_run(
        "details",
        json!({"id":"/cn/abp-123.html"}),
        DETAIL_URL,
        DETAIL_HTML,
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
fn search_reads_cards_through_outer_browser_without_http_retries() {
    let result = fixture_page_run(
        "search",
        json!({"keyword":"ABP-123","page":1}),
        SEARCH_URL,
        SEARCH_HTML,
    )
    .unwrap();
    assert_eq!(result.as_array().unwrap().len(), 1);
    assert_eq!(result[0]["id"], "/cn/abp-123.html");
    assert_eq!(result[0]["title"], "Sample JAV Title");
    assert_eq!(result[0]["homepage"], DETAIL_URL);
    assert_eq!(result[0]["poster_path"], "https://images.example/cover.jpg");
}

#[test]
fn search_redirected_to_a_detail_page_returns_one_result() {
    let final_url = "https://www.javlibrary.com/cn/javlijqo4e.html";
    let result = fixture_content_run(
        "search",
        json!({"keyword":"ABP-123","page":1}),
        SEARCH_URL,
        final_url,
        final_url,
        REDIRECT_HTML,
    )
    .unwrap();
    assert_eq!(result.as_array().unwrap().len(), 1);
    assert_eq!(result[0]["id"], "/cn/javlijqo4e.html");
    assert_eq!(result[0]["title"], "ABP-123 Sample");
    assert_eq!(result[0]["homepage"], final_url);
    assert_eq!(
        result[0]["poster_path"],
        "https://img10.pixhost.org/images/84/cover.jpg"
    );
}

#[test]
fn sandbox_failures_are_reported_without_reverting_to_http() {
    let (base, task) = server(vec![reply(
        "POST",
        "/sandbox/sb_test/browser/navigate",
        json!({"solver_budget":true,"url":SEARCH_URL}),
        Value::Null,
    )]);
    let error = run_browser("search", json!({"keyword":"ABP-123","page":1}), &base).unwrap_err();
    task.join().unwrap();
    assert!(format!("{error:#}").contains("sandbox API response has no data"));

    let error = run(
        &script("javlibrary"),
        "search",
        json!({"keyword":"ABP-123","page":1}),
        Duration::from_secs(2),
    )
    .unwrap_err();
    assert!(format!("{error:#}").contains("OuterBrowser is not configured"));
}

#[test]
fn browser_content_rejects_empty_pages_challenges_and_wrong_tabs() {
    let input = json!({"keyword":"ABP-123","page":1});
    for (html, page_url, expected) in [
        ("", SEARCH_URL, "no page HTML"),
        ("<title>Just a moment</title>", SEARCH_URL, "verification"),
        (SEARCH_HTML, DETAIL_URL, "does not match"),
        (SEARCH_HTML, "https://other.test/", "does not match"),
        (
            "<title>Temporary error</title>",
            SEARCH_URL,
            "markup changed",
        ),
    ] {
        let error = fixture_content_run(
            "search",
            input.clone(),
            SEARCH_URL,
            SEARCH_URL,
            page_url,
            html,
        )
        .unwrap_err();
        assert!(format!("{error:#}").contains(expected), "{error:#}");
    }
    let result = fixture_page_run(
        "search",
        input,
        SEARCH_URL,
        "<title>JAVLibrary</title><p>No results found</p>",
    )
    .unwrap();
    assert_eq!(result, json!([]));
}
