use super::*;

fn empty_page(id: &str) -> &'static str {
    match id {
        "eporner" => {
            r#"<div id="vidresults"><div id="error"><p><strong>No results found</strong></p></div></div>"#
        }
        "pornhub" => {
            r#"<title>Page Not Found</title><div class="container video-search-page"><div><h1>Error <span>Page Not Found</span></h1></div></div>"#
        }
        _ => unreachable!(),
    }
}

#[test]
fn source_specific_empty_search_pages_are_empty_even_if_http_status_is_404() {
    for id in ["eporner", "pornhub"] {
        for status in [200, 404] {
            let result = fixture_run(
                id,
                "search",
                json!({"keyword":"synthetic-no-match","page":2}),
                move |url, options| {
                    assert!(url.contains("synthetic-no-match"));
                    assert!(options.allow_not_found);
                    Ok(json!({"text":empty_page(id),"headers":[],"status":status}))
                },
            )
            .unwrap();
            assert_eq!(result, json!([]), "{id}, HTTP {status}");
        }
    }
}

#[test]
fn missing_routes_and_challenge_pages_remain_errors() {
    for id in ["eporner", "pornhub"] {
        // A real missing route has the same heading but no search-page container.
        for html in [
            "<title>Page Not Found</title><h1>Error Page Not Found</h1>",
            "<div id='vidresults'><div id='error'>Temporary service failure</div></div>",
            "<div class='video-search-page'><h1>Upstream unavailable</h1></div>",
        ] {
            let error = fixture_run(
                id,
                "search",
                json!({"keyword":"sample","page":1}),
                move |_, _| Ok(json!({"text":html,"headers":[],"status":404})),
            )
            .unwrap_err();
            assert!(format!("{error:#}").contains("HTTP 404"), "{id}");
        }
        let html = format!("<title>Just a moment</title>{}", empty_page(id));
        let error = fixture_run(
            id,
            "search",
            json!({"keyword":"sample","page":1}),
            move |_, _| Ok(json!({"text":html,"headers":[],"status":404})),
        )
        .unwrap_err();
        assert!(format!("{error:#}").contains("verification"), "{id}");
        let error = fixture_run(
            id,
            "search",
            json!({"keyword":"sample","page":1}),
            |_, _| anyhow::bail!("upstream returned HTTP 403"),
        )
        .unwrap_err();
        assert!(format!("{error:#}").contains("HTTP 403"), "{id}");
    }
}

#[test]
fn empty_search_pages_never_return_recommended_cards_and_details_do_not_allow_404() {
    let fixtures: Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/adult_search.json")).unwrap();
    for id in ["eporner", "pornhub"] {
        let fixture = fixtures
            .as_array()
            .unwrap()
            .iter()
            .find(|fixture| fixture["source"] == id)
            .unwrap();
        let html = format!("{}{}", empty_page(id), fixture["html"].as_str().unwrap());
        let result = fixture_run(
            id,
            "search",
            json!({"keyword":"sample","page":1}),
            move |_, _| Ok(json!({"text":html,"headers":[],"status":404})),
        )
        .unwrap();
        assert_eq!(result, json!([]));
        let result = fixture_run(id, "search", json!({"keyword":"sample","page":1}), {
            let html = fixture["html"].clone();
            move |_, _| Ok(response(html.clone()))
        })
        .unwrap();
        let error = fixture_run(
            id,
            "details",
            json!({"id":result[0]["id"]}),
            |_, options| {
                assert!(!options.allow_not_found);
                anyhow::bail!("upstream returned HTTP 404")
            },
        )
        .unwrap_err();
        assert!(format!("{error:#}").contains("HTTP 404"));
    }
}

#[test]
fn other_sources_keep_strict_http_status_handling() {
    let error = fixture_run(
        "javbus",
        "search",
        json!({"keyword":"sample","page":1}),
        |_, options| {
            assert!(!options.allow_not_found);
            anyhow::bail!("upstream returned HTTP 404")
        },
    )
    .unwrap_err();
    assert!(format!("{error:#}").contains("HTTP 404"));
}
