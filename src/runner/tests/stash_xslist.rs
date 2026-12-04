use super::*;

const PROFILE: &str = r#"<html><head>
    <meta property="og:url" content="https://xslist.org/en/model/abc">
</head><body>
    <span itemprop="name">Yui Hatano</span>
    <span itemprop="additionalName">Hatano Yui</span>
    <span itemprop="height">165 cm</span>
    <div id="layout"><div>
        <h2>Yui Hatano Profile</h2>
        <p>Born: January 2, 1990<br>Measurements: B90 / W60 / H88|Cup Size: F</p>
    </div></div>
    <a class="gallery-item gallery-jpg" data-height="800" data-width="600" href="/images/x.jpg">x</a>
</body></html>"#;

const SEARCH: &str = r#"<html><body><ul>
    <li class="clearfix"><h3><a href="/en/model/abc" title="Yui Hatano">Yui Hatano</a></h3></li>
    <li class="clearfix"><h3><a href="/en/model/def" title="Yui A">Yui A</a></h3></li>
</ul></body></html>"#;

fn pages() -> impl FnMut(&str, &str) -> Result<Value> + 'static {
    move |operation, args| {
        assert_eq!(operation, "source");
        let args: Value = serde_json::from_str(args).unwrap();
        let url = args["url"].as_str().unwrap();
        let html = if url.starts_with("https://xslist.org/search?") {
            SEARCH
        } else {
            PROFILE
        };
        Ok(json!({ "text": html, "url": url, "title": "" }))
    }
}

#[test]
fn xslist_performer_url_parses_profile() {
    let url = "https://xslist.org/en/model/abc";
    let result = fixture_browser_run(
        "stash_xslist",
        "performer.url",
        json!({ "url": url }),
        pages(),
    )
    .unwrap();
    assert_eq!(result["id"], url);
    assert_eq!(result["name"], "Yui Hatano");
    assert_eq!(result["gender"], "female");
    assert_eq!(result["ethnicity"], "asian");
    assert_eq!(result["country"], "Japan");
    assert_eq!(result["birth_date"], "1990-01-02");
    assert_eq!(result["height"], 165);
    assert_eq!(result["image"], "https://xslist.org/images/x.jpg");
    assert_eq!(result["urls"][0], url);
}

#[test]
fn xslist_performer_search_lists_matches() {
    let result = fixture_browser_run(
        "stash_xslist",
        "performer.search",
        json!({ "keyword": "Yui" }),
        move |operation, args| {
            assert_eq!(operation, "source");
            let args: Value = serde_json::from_str(args).unwrap();
            assert_eq!(args["url"], "https://xslist.org/search?query=Yui&lg=en");
            Ok(json!({ "text": SEARCH, "url": args["url"], "title": "" }))
        },
    )
    .unwrap();
    let rows = result.as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["name"], "Yui Hatano");
    assert_eq!(rows[0]["id"], "https://xslist.org/en/model/abc");
    assert_eq!(rows[0]["urls"][0], "https://xslist.org/en/model/abc");
    assert_eq!(rows[1]["name"], "Yui A");
}

#[test]
fn xslist_rejects_foreign_urls_without_fetching() {
    let error = run(
        &script("stash_xslist"),
        "performer.url",
        json!({ "url": "https://example.invalid/en/model/abc" }),
        Duration::from_secs(2),
    )
    .unwrap_err();
    assert!(
        format!("{error:#}").contains("does not belong"),
        "{error:#}"
    );
}
