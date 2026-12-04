use super::*;

const HTML: &str = r#"<html><head>
    <meta property="og:title" content="素晴らしい作品 - FANZA">
    <meta property="og:description" content="素晴らしい作品の説明">
</head><body>
    <div class="circleInfo rounded"><a href="/makers/x">テストサークル</a></div>
    <table>
        <tr><th>発売日</th><td>2024年1月2日</td></tr>
        <tr><th>出演者</th><td><a href="/a/1">女優A</a><a href="/a/2">女優B</a></td></tr>
        <tr><th>ジャンル</th><td><a href="/g/1">タグ1</a><a href="/g/2">タグ2</a></td></tr>
    </table>
</body></html>"#;

fn source(expected: &str, html: &str) -> impl FnMut(&str, &str) -> Result<Value> + 'static {
    let expected = expected.to_string();
    let html = html.to_string();
    move |operation, args| {
        assert_eq!(operation, "source");
        let args: Value = serde_json::from_str(args).unwrap();
        assert_eq!(args["url"].as_str(), Some(expected.as_str()));
        assert_eq!(args["wait_ms"], 5000);
        Ok(json!({ "text": html, "url": expected, "title": "" }))
    }
}

#[test]
fn dmm_doujin_gallery_routes_through_browser_and_parses_fields() {
    let url = "https://www.dmm.co.jp/dc/doujin/-/detail/=/cid=d_123";
    let result = fixture_browser_run(
        "stash_dmm_doujin",
        "gallery.url",
        json!({ "url": url }),
        source(url, HTML),
    )
    .unwrap();
    assert_eq!(result["id"], url);
    assert_eq!(result["title"], "素晴らしい作品");
    assert_eq!(result["overview"], "素晴らしい作品の説明");
    assert_eq!(result["date"], "2024-01-02");
    assert_eq!(result["studio"], "テストサークル");
    assert_eq!(result["tags"][0], "タグ1");
    assert_eq!(result["tags"][1], "タグ2");
    assert_eq!(result["performers"][0]["name"], "女優A");
    assert_eq!(result["performers"][1]["name"], "女優B");
}

#[test]
fn dmm_doujin_rejects_foreign_urls_without_fetching() {
    let error = run(
        &script("stash_dmm_doujin"),
        "gallery.url",
        json!({ "url": "https://example.invalid/dc/doujin/-/detail/=/cid=1" }),
        Duration::from_secs(2),
    )
    .unwrap_err();
    assert!(
        format!("{error:#}").contains("does not belong"),
        "{error:#}"
    );
}
