use super::*;

const HTML: &str = r#"<html><body>
    <h1>Sample Doujin</h1>
    <div>Artist</div><div><a href="/artists/x">Artist Name</a></div>
    <div>Parody</div><div><a href="/tags/p1">Parody1</a></div>
    <div class="w-full"><a href="/tags/t1">TagOne</a></div>
    <div class="w-full"><a href="/tags/t2">TagTwo</a></div>
    <div class="leading-relaxed"><p>Line one.</p><p>Line two.</p></div>
</body></html>"#;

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

#[test]
fn fakku_gallery_routes_through_browser_and_parses_fields() {
    let url = "https://www.fakku.net/hentai/sample-doujin-english";
    let result = fixture_browser_run(
        "stash_fakku",
        "gallery.url",
        json!({ "url": url }),
        source(url, HTML),
    )
    .unwrap();
    assert_eq!(result["id"], url);
    assert_eq!(result["title"], "Sample Doujin");
    assert_eq!(result["studio"], "Artist Name");
    assert_eq!(result["tags"][0], "TagOne");
    assert_eq!(result["tags"][1], "TagTwo");
    assert_eq!(result["tags"][2], "Parody1");
    assert_eq!(result["overview"], "Line one.\n\nLine two.");
}

#[test]
fn fakku_rejects_foreign_urls_without_fetching() {
    let error = run(
        &script("stash_fakku"),
        "gallery.url",
        json!({ "url": "https://example.invalid/hentai/x" }),
        Duration::from_secs(2),
    )
    .unwrap_err();
    assert!(
        format!("{error:#}").contains("does not belong"),
        "{error:#}"
    );
}
