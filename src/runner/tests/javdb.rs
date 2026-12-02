use super::*;

const SEARCH: &str = include_str!("../../../tests/fixtures/javdb_search.html");
const DETAILS: &str = include_str!("../../../tests/fixtures/javdb_details.html");

#[test]
fn community_search_forwards_query_language_page_and_cookie_and_deduplicates_ids() {
    let output = fixture_run(
        "javdb",
        "search",
        json!({"keyword":"合成 & 测试","page":2,"config":{"cookie":"fixture-session=test"}}),
        |url, options| {
            let url = Url::parse(url).unwrap();
            assert_eq!(url.host_str(), Some("javdb.com"));
            assert_eq!(url.path(), "/search");
            let params = url.query_pairs().collect::<BTreeMap<_, _>>();
            assert_eq!(params["q"], "合成 & 测试");
            assert_eq!(params["page"], "2");
            assert_eq!(params["locale"], "zh");
            assert_eq!(params["f"], "all");
            assert_eq!(options.headers["Cookie"], "fixture-session=test");
            Ok(response(json!(SEARCH)))
        },
    )
    .unwrap();
    assert_eq!(output.as_array().unwrap().len(), 2);
    assert_eq!(output[0]["id"], "/v/Fix001");
    assert_eq!(output[0]["homepage"], "https://javdb.com/v/Fix001");
    assert_eq!(output[0]["catalog_number"], "TEST-001");
    assert_eq!(output[0]["source"], "javdb");
    assert_eq!(output[0]["adult"], true);
    assert_eq!(output[0]["media_type"], "movie");
    assert_eq!(
        output[0]["poster_path"],
        "https://images.example/fixture.jpg"
    );
    assert_eq!(output[0]["release_date"], Value::Null);
}

#[test]
fn community_details_map_stash_movie_and_scene_fields_to_tmdb_fields_in_both_languages() {
    for language in ["zh", "en"] {
        let html = if language == "en" {
            DETAILS
                .replace("番號:", "ID:")
                .replace("日期:", "Released Date:")
                .replace("時長:", "Duration:")
                .replace("120 分鐘", "120 min")
                .replace("導演:", "Director:")
                .replace("演員:", "Actor(s):")
                .replace("類別:", "Tags:")
                .replace("片商:", "Maker:")
                .replace("發行:", "Publisher:")
        } else {
            DETAILS.to_owned()
        };
        let output = fixture_run(
            "javdb",
            "details",
            json!({"id":"/v/Fix001","config":{"language":language}}),
            move |url, _| {
                let parsed = Url::parse(url).unwrap();
                assert_eq!(parsed.path(), "/v/Fix001");
                assert!(
                    parsed
                        .query_pairs()
                        .any(|(key, value)| key == "locale" && value == language)
                );
                Ok(response(json!(html)))
            },
        )
        .unwrap();
        assert_eq!(output["title"], "合成测试影片");
        assert_eq!(output["original_title"], "Synthetic original title");
        assert_eq!(output["catalog_number"], "TEST-001");
        assert_eq!(output["release_date"], "2024-02-29");
        assert_eq!(output["runtime"], 120);
        assert_eq!(output["credits"]["cast"].as_array().unwrap().len(), 2);
        assert_eq!(output["credits"]["cast"][1]["order"], 1);
        assert_eq!(output["credits"]["crew"][0]["job"], "Director");
        assert_eq!(output["production_companies"][0]["name"], "Fixture Studio");
        assert_eq!(output["production_companies"][1]["id"], Value::Null);
        assert_eq!(output["genres"][0]["id"], Value::Null);
        assert_eq!(output["vote_average"], Value::Null);
        assert!(output.get("seasons").is_none());
    }
}

#[test]
fn missing_metadata_remains_unknown_and_search_ids_are_accepted_by_details() {
    let results = fixture_run(
        "javdb",
        "search",
        json!({"keyword":"synthetic","page":1}),
        |_, _| Ok(response(json!(SEARCH))),
    )
    .unwrap();
    let output = fixture_run("javdb", "details", json!({"id":results[0]["id"]}), |_,_| {
        Ok(response(json!(r#"<link rel="canonical" href="https://javdb.com/v/Fix001"><strong class="current-title">Synthetic title</strong>"#)))
    }).unwrap();
    assert_eq!(output["runtime"], Value::Null);
    assert_eq!(output["catalog_number"], Value::Null);
    assert_eq!(output["release_date"], Value::Null);
    assert_eq!(output["overview"], Value::Null);
    assert_eq!(output["poster_path"], Value::Null);
    assert_eq!(output["production_companies"], json!([]));
    assert_eq!(output["credits"], json!({"cast":[],"crew":[]}));
}

#[test]
fn empty_results_are_explicit_and_verification_login_and_unknown_markup_are_errors() {
    let result = fixture_run(
        "javdb",
        "search",
        json!({"keyword":"synthetic","page":1}),
        |_, _| Ok(response(json!("<div class='empty-message'>沒有資料</div>"))),
    )
    .unwrap();
    assert_eq!(result, json!([]));
    for html in [
        "<title>Just a moment</title>",
        "<form action='/login'></form>",
        "<div class='movie-list'></div>",
        "<title>New markup</title>",
    ] {
        assert!(
            fixture_run(
                "javdb",
                "search",
                json!({"keyword":"synthetic","page":1}),
                move |_, _| Ok(response(json!(html)))
            )
            .is_err()
        );
    }
    assert!(
        fixture_run(
            "javdb",
            "search",
            json!({"keyword":"synthetic","page":1}),
            |_, _| anyhow::bail!("upstream returned HTTP 403")
        )
        .is_err()
    );
}

#[test]
fn unsafe_ids_foreign_links_and_mismatched_canonical_urls_are_rejected() {
    for id in [
        "https://evil.example/v/Fix001",
        "/v/Fix001/../../admin",
        "/v/Fix001?token=secret",
        "javascript:alert(1)",
        "/v/Fix001#fragment",
    ] {
        assert!(
            fixture_run("javdb", "details", json!({"id":id}), |_, _| panic!(
                "unsafe ID reached HTTP"
            ))
            .is_err()
        );
    }
    let html = SEARCH.replace(
        "href=\"/v/Fix001\"",
        "href=\"https://evil.example/v/Fix001\"",
    );
    assert!(
        fixture_run(
            "javdb",
            "search",
            json!({"keyword":"synthetic","page":1}),
            move |_, _| Ok(response(json!(html)))
        )
        .is_err()
    );
    let html = DETAILS.replace("https://javdb.com/v/Fix001", "https://javdb.com/v/Other001");
    assert!(
        fixture_run(
            "javdb",
            "details",
            json!({"id":"/v/Fix001"}),
            move |_, _| Ok(response(json!(html)))
        )
        .is_err()
    );
}

#[test]
fn malformed_dates_durations_and_invalid_config_are_not_silently_accepted() {
    for html in [
        DETAILS.replace("2024-02-29", "2026-02-29"),
        DETAILS.replace("120 分鐘", "two hours"),
        DETAILS.replace("120 分鐘", "120.5 min"),
    ] {
        assert!(
            fixture_run(
                "javdb",
                "details",
                json!({"id":"/v/Fix001"}),
                move |_, _| Ok(response(json!(html)))
            )
            .is_err()
        );
    }
    assert!(
        fixture_run(
            "javdb",
            "search",
            json!({"keyword":"synthetic","page":1,"config":{"language":"unsupported"}}),
            |_, _| panic!("invalid config reached HTTP")
        )
        .is_err()
    );
}
