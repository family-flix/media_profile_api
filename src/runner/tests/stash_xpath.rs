use super::*;

fn page(content: &str) -> String {
    content.to_string()
}

#[test]
fn strapon_dreamer_maps_fixed_studio_and_attribute_image() {
    let html = page(include_str!(
        "../../../tests/fixtures/stash_strapon_dreamer.html"
    ));
    let input = "https://strapondreamer.com/videos/sample-1";
    let result = fixture_run(
        "stash_strapon_dreamer",
        "media.url",
        json!({"url": input}),
        move |url, _| {
            assert_eq!(url, input);
            Ok(response(json!(html)))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Strapon Sample Scene");
    assert_eq!(result["overview"], "A sample strapon description.");
    assert_eq!(
        result["poster_path"],
        "https://cdn.strapondreamer.com/covers/sample.jpg"
    );
    assert_eq!(result["production_companies"][0]["name"], "Strapon Dreamer");
    assert_eq!(result["homepage"], input);
    assert_eq!(result["id"], input);
    assert_eq!(result["media_type"], "movie");
    assert_eq!(result["source"], "stash_strapon_dreamer");
    assert_eq!(result["adult"], true);
}

#[test]
fn thefullenglish_concatenates_paragraphs_and_reads_studio_alt_text() {
    let html = page(include_str!(
        "../../../tests/fixtures/stash_thefullenglish.html"
    ));
    let input = "https://thefullenglish.net/updates/sample";
    let result = fixture_run(
        "stash_thefullenglish",
        "media.url",
        json!({"url": input}),
        move |url, _| {
            assert_eq!(url, input);
            Ok(response(json!(html)))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "The Full English Scene");
    assert_eq!(result["overview"], "First paragraph. Second paragraph.");
    assert_eq!(
        result["poster_path"],
        "https://cdn.thefullenglish.net/poster.jpg"
    );
    assert_eq!(
        result["production_companies"][0]["name"],
        "The Full English"
    );
}

#[test]
fn harmonyvision_extracts_poster_from_style_attribute() {
    let html = page(include_str!(
        "../../../tests/fixtures/stash_harmonyvision.html"
    ));
    let input = "https://harmonyvision.com/watch/sample";
    let result = fixture_run(
        "stash_harmonyvision",
        "media.url",
        json!({"url": input}),
        move |url, _| {
            assert_eq!(url, input);
            Ok(response(json!(html)))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Harmony Scene Title");
    assert_eq!(result["overview"], "Harmony subtitle details.");
    assert_eq!(
        result["poster_path"],
        "https://cdn.harmonyvision.com/poster.jpg"
    );
    assert_eq!(result["production_companies"][0]["name"], "HarmonyVision");
}

#[test]
fn kinkyfamily_extracts_text_nodes_and_rewrites_script_image() {
    let html = page(include_str!(
        "../../../tests/fixtures/stash_kinkyfamily.html"
    ));
    let input = "https://kinkyfamily.com/index.php/main/view_movie/1";
    let result = fixture_run(
        "stash_kinkyfamily",
        "media.url",
        json!({"url": input}),
        move |url, _| {
            assert_eq!(url, input);
            Ok(response(json!(html)))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Kinky Title");
    assert_eq!(result["overview"], "Kinky description text.");
    assert_eq!(
        result["poster_path"],
        "https://kinkyfamily.com/covers/kinky_sample.jpg"
    );
    assert_eq!(result["production_companies"][0]["name"], "kinkyfamily");
}

#[test]
fn watchmygf_uses_common_variables_for_studio_tags_and_performers() {
    let html = page(include_str!("../../../tests/fixtures/stash_watchmygf.html"));
    let input = "https://watchmygf.me/video/abc";
    let result = fixture_run(
        "stash_watchmygf",
        "media.url",
        json!({"url": input}),
        move |url, _| {
            assert_eq!(url, input);
            Ok(response(json!(html)))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Watch My Title");
    assert_eq!(result["poster_path"], "https://cdn.watchmygf.me/poster.jpg");
    assert_eq!(
        result["homepage"],
        "https://watchmygf.me/video/canonical-id"
    );
    assert_eq!(result["production_companies"][0]["name"], "Studio Name");
    let tags: Vec<_> = result["genres"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["name"].as_str().unwrap())
        .collect();
    assert_eq!(tags, vec!["Tag One", "Tag Two"]);
    let cast: Vec<_> = result["credits"]["cast"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["name"].as_str().unwrap())
        .collect();
    assert_eq!(cast, vec!["Performer One", "Performer Two"]);
    assert_eq!(result["credits"]["cast"][1]["order"], 1);
}

#[test]
fn boundhoneys_reads_canonical_url_tags_and_performers() {
    let html = page(include_str!(
        "../../../tests/fixtures/stash_boundhoneys.html"
    ));
    let input = "https://boundhoneys.com/video/123";
    let result = fixture_run(
        "stash_boundhoneys",
        "media.url",
        json!({"url": input}),
        move |url, _| {
            assert_eq!(url, input);
            Ok(response(json!(html)))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Boundhoneys Title");
    assert_eq!(result["overview"], "Bound description.");
    assert_eq!(
        result["poster_path"],
        "https://cdn.boundhoneys.com/poster.jpg"
    );
    assert_eq!(
        result["homepage"],
        "https://boundhoneys.com/bondage-video/123"
    );
    assert_eq!(result["production_companies"][0]["name"], "BoundHoneys");
    assert_eq!(result["genres"][0]["name"], "Tag A");
    assert_eq!(result["genres"][1]["name"], "Tag B");
    assert_eq!(result["credits"]["cast"][0]["name"], "Model One");
    assert_eq!(result["credits"]["cast"][1]["name"], "Model Two");
}

#[test]
fn frankfurt_maps_tags_to_director_crew_and_studio() {
    let html = page(include_str!(
        "../../../tests/fixtures/stash_frankfurtsexstories.html"
    ));
    let input = "https://frankfurtsexstories.com/video/1";
    let result = fixture_run(
        "stash_frankfurtsexstories",
        "media.url",
        json!({"url": input}),
        move |url, _| {
            assert_eq!(url, input);
            Ok(response(json!(html)))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Frankfurt Scene");
    assert_eq!(result["overview"], "Intro. Body.");
    assert_eq!(result["release_date"], "2019-03-04");
    assert_eq!(result["poster_path"], "https://cdn.example/poster.jpg");
    assert_eq!(result["production_companies"][0]["name"], "Studio X");
    let tags: Vec<_> = result["genres"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["name"].as_str().unwrap())
        .collect();
    assert_eq!(tags, vec!["Gay", "Rough"]);
    assert_eq!(result["credits"]["crew"][0]["name"], "Jane Doe");
    assert_eq!(result["credits"]["crew"][0]["job"], "Director");
    let cast: Vec<_> = result["credits"]["cast"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["name"].as_str().unwrap())
        .collect();
    assert_eq!(cast, vec!["Actor One", "Actor Two"]);
}

#[test]
fn dlsite_fragment_builds_query_url_from_title_and_parses_dates() {
    let html = page(include_str!("../../../tests/fixtures/stash_dlsite.html"));
    let expected = "https://www.dlsite.com/maniax/work/=/product_id/RJ123456.html";
    let result = fixture_run(
        "stash_dlsite",
        "media.fragment",
        json!({"title": "RJ123456"}),
        move |url, _| {
            assert_eq!(url, expected);
            Ok(response(json!(html)))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "RJ123456 Sample Work");
    assert_eq!(result["overview"], "Intro. Body.");
    assert_eq!(result["release_date"], "2020-03-04");
    assert_eq!(
        result["poster_path"],
        "https://cdn.example/dlsite-cover.jpg"
    );
    assert_eq!(result["production_companies"][0]["name"], "Maker X");
    assert_eq!(result["homepage"], expected);
    let tags: Vec<_> = result["genres"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["name"].as_str().unwrap())
        .collect();
    assert_eq!(tags, vec!["Genre A", "Genre B"]);
    assert_eq!(result["credits"]["cast"][0]["name"], "Voice One");
    assert_eq!(result["id"], "RJ123456");
}

#[test]
fn nebulacms_dispatches_urls_to_the_matching_scraper() {
    let html = page(include_str!("../../../tests/fixtures/stash_nebulacms.html"));
    let two = "https://twotgirls.com/videos/sample";
    let playtime = "https://tgirlplaytime.com/videos/sample";

    let first = {
        let html = html.clone();
        fixture_run(
            "stash_nebulacms",
            "media.url",
            json!({ "url": two }),
            move |url, _| {
                assert_eq!(url, two);
                Ok(response(json!(html)))
            },
        )
        .unwrap()
    };
    assert_eq!(first["title"], "Nebula Sample Scene");
    assert_eq!(first["production_companies"][0]["name"], "Two Tgirls");
    assert!(first["release_date"].is_null());

    let second = {
        let html = html.clone();
        fixture_run(
            "stash_nebulacms",
            "media.url",
            json!({ "url": playtime }),
            move |url, _| {
                assert_eq!(url, playtime);
                Ok(response(json!(html)))
            },
        )
        .unwrap()
    };
    assert_eq!(second["title"], "Nebula Sample Scene");
    assert_eq!(second["production_companies"][0]["name"], "TGirl Playtime");
    assert_eq!(second["release_date"], "2020-01-05");
}

#[test]
fn firstanalquest_follows_sub_scraper_to_recover_the_release_date() {
    let main = include_str!("../../../tests/fixtures/stash_firstanalquest.html");
    let search = include_str!("../../../tests/fixtures/stash_firstanalquest_search.html");
    let input = "https://firstanalquest.com/videos/sample-1";
    let search_url = "https://www.firstanalquest.com/search/?q=Sample-";
    let result = fixture_run(
        "stash_firstanalquest",
        "media.url",
        json!({"url": input}),
        move |url, _| {
            if url == search_url {
                return Ok(response(json!(search)));
            }
            assert_eq!(url, input);
            Ok(response(json!(main)))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Sample-Title");
    assert_eq!(result["overview"], "A sample firstanalquest description.");
    // The date is not on the scene page: the value is rewritten into a search
    // URL, followed by the subScraper, and only then parsed.
    assert_eq!(result["release_date"], "2020-01-05");
    assert_eq!(
        result["poster_path"],
        "https://cdn.firstanalquest.com/cover.jpg"
    );
    assert_eq!(result["homepage"], input);
    assert_eq!(result["id"], input);
    assert_eq!(
        result["production_companies"][0]["name"],
        "First Anal Quest"
    );
    let tags: Vec<_> = result["genres"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["name"].as_str().unwrap())
        .collect();
    assert_eq!(tags, vec!["Tag X", "Tag Y"]);
    let cast: Vec<_> = result["credits"]["cast"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["name"].as_str().unwrap())
        .collect();
    assert_eq!(cast, vec!["Actor One", "Actor Two"]);
}

#[test]
fn sheer_javascript_normalises_the_date_before_parsing() {
    let html = page(include_str!("../../../tests/fixtures/stash_sheer.html"));
    let input = "https://sheer.com/videos/sample";
    let result = fixture_run(
        "stash_sheer",
        "media.url",
        json!({"url": input}),
        move |url, _| {
            assert_eq!(url, input);
            Ok(response(json!(html)))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Sheer Sample Scene");
    assert_eq!(result["overview"], "Sheer description text.");
    // The inline javascript step runs before parseDate; a fully dated value is
    // passed through unchanged and then normalised to YYYY-MM-DD.
    assert_eq!(result["release_date"], "2019-03-04");
    assert_eq!(result["poster_path"], "https://cdn.sheer.com/poster.jpg");
    assert_eq!(result["homepage"], "https://sheer.com/videos/sample");
    assert_eq!(result["id"], input);
    assert_eq!(result["production_companies"][0]["name"], "Sheer Studio");
    let tags: Vec<_> = result["genres"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["name"].as_str().unwrap())
        .collect();
    assert_eq!(tags, vec!["Tag A", "Tag B"]);
    let cast: Vec<_> = result["credits"]["cast"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["name"].as_str().unwrap())
        .collect();
    assert_eq!(cast, vec!["Model One", "Model Two"]);
}

#[test]
fn converted_xpath_sources_reject_foreign_urls_and_missing_titles() {
    assert!(
        fixture_run(
            "stash_strapon_dreamer",
            "media.url",
            json!({"url":"https://other.test/videos/1"}),
            |_, _| panic!("foreign URL reached upstream")
        )
        .is_err()
    );
    assert!(
        fixture_run(
            "stash_strapon_dreamer",
            "media.url",
            json!({"url":"https://strapondreamer.com/videos/sample-1"}),
            |_, _| Ok(response(json!("<html><body><h1></h1></body></html>")))
        )
        .is_err()
    );
}
