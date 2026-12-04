use super::*;

/// A page that carries the ModelCentro API identification block. `ah` is stored
/// reversed online, so the client reverses it before calling /sapi/.
fn fox_page(ah: &str, aet: &str) -> Value {
    response(json!(format!(
        r#"<html><script>var _fox_init={{"ah":"{ah}","aet":{aet},"z":"1"}};</script></html>"#
    )))
}

fn content_payload() -> Value {
    json!({
        "status": true,
        "response": {
            "collection": [{
                "title": " Morning Workout ",
                "description": "<p>A sample scene.</p>",
                "tags": {"collection": {"1": {"alias": "Gym"}, "2": {"alias": "Solo"}}},
                "sites": {"collection": {"12345": {"publishDate": "2026-05-01T12:00:00+00:00"}}},
                "_resources": {"primary": [{"url": "https://cdn.danidaniels.com/cover.jpg"}]}
            }]
        }
    })
}

fn performers_payload() -> Value {
    json!({
        "status": true,
        "response": {
            "collection": {
                "0": {"modelId": {"collection": {"0": {"stageName": " Ava Addams "}}}}
            }
        }
    })
}

#[test]
fn modelcentro_scene_url_reads_content() {
    let content = content_payload();
    let performers = performers_payload();
    let result = fixture_run(
        "stash_modelcentroapi",
        "media.url",
        json!({"url": "https://www.danidaniels.com/scene/12345/morning-workout"}),
        move |url, options| {
            if url == "https://www.danidaniels.com/" {
                return Ok(fox_page("321cba", "42"));
            }
            if url.starts_with("https://www.danidaniels.com/sapi/abc123/42/content.load?") {
                assert_eq!(
                    options.headers.get("Referer"),
                    Some(&"https://www.danidaniels.com/".to_string())
                );
                assert_eq!(
                    url,
                    "https://www.danidaniels.com/sapi/abc123/42/content.load?_method=content.load&tz=1&filter%5Bid%5D%5Bfields%5D%5B0%5D=id&filter%5Bid%5D%5Bvalues%5D%5B0%5D=12345&transitParameters%5Bv1%5D=ykYa8ALmUD&transitParameters%5Bpreset%5D=scene"
                );
                return Ok(response(content.clone()));
            }
            if url.contains("/sapi/abc123/42/model.getModelContent?") {
                return Ok(response(performers.clone()));
            }
            panic!("unexpected URL: {url}");
        },
    )
    .unwrap();
    assert_eq!(result["id"], "12345");
    assert_eq!(result["source"], "stash_modelcentroapi");
    assert_eq!(result["adult"], true);
    assert_eq!(result["title"], "Morning Workout");
    assert_eq!(result["overview"], "A sample scene.");
    assert_eq!(result["release_date"], "2026-05-01");
    assert_eq!(
        result["poster_path"],
        "https://cdn.danidaniels.com/cover.jpg"
    );
    assert_eq!(
        result["homepage"],
        "https://www.danidaniels.com/scene/12345/morning-workout"
    );
    assert_eq!(result["production_companies"][0]["name"], "Dani Daniels");
    let genres = result["genres"].as_array().unwrap();
    let names: Vec<_> = genres.iter().map(|g| g["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "Gym",
            "Solo",
            "Brown Hair (Female)",
            "Natural Tits",
            "White Woman"
        ]
    );
    let cast = result["credits"]["cast"].as_array().unwrap();
    assert_eq!(cast.len(), 2);
    assert_eq!(cast[0]["name"], "Ava Addams");
    assert_eq!(cast[1]["name"], "Dani Daniels");
}

#[test]
fn modelcentro_product_url_uses_store_and_listing_date() {
    let content = json!({
        "status": true,
        "response": {"collection": [{"contentProduct": {"collection": {"0": {"contentId": {"collection": {"777": {
            "title": "Store Scene",
            "description": "Store desc",
            "tags": {"collection": {"1": {"alias": "Duo"}}},
            "_resources": {"primary": [{"url": "https://cdn.francescomalcom.com/store.jpg"}]}
        }}}}}}}]}
    });
    let listing = json!({"status": true, "response": {"collection": [{"listedAt": 1700000000}]}});
    let performers = json!({
        "status": true,
        "response": {"collection": {"0": {"modelId": {"collection": {"0": {"stageName": "Mia Malkova"}}}}}}
    });
    let result = fixture_run(
        "stash_modelcentroapi",
        "media.url",
        json!({"url": "https://francescomalcom.com/product/777/film"}),
        move |url, _| {
            if url == "https://francescomalcom.com/" {
                return Ok(fox_page("zyxw", "7"));
            }
            if url.contains("/Store.getProductList?") {
                // The listing lookup sends no fields; the content lookup asks for them.
                if url.contains("fields%5B0%5D") {
                    return Ok(response(content.clone()));
                }
                return Ok(response(listing.clone()));
            }
            if url.contains("/model.getModelContent?") {
                return Ok(response(performers.clone()));
            }
            panic!("unexpected URL: {url}");
        },
    )
    .unwrap();
    assert_eq!(result["id"], "777");
    assert_eq!(result["title"], "Store Scene");
    assert_eq!(result["overview"], "Store desc");
    assert_eq!(result["release_date"], "2023-11-14");
    assert_eq!(
        result["poster_path"],
        "https://cdn.francescomalcom.com/store.jpg"
    );
    assert_eq!(
        result["production_companies"][0]["name"],
        "Francesco Malcom"
    );
    assert_eq!(result["genres"][0]["name"], "Duo");
    let cast = result["credits"]["cast"].as_array().unwrap();
    assert_eq!(cast.len(), 2);
    assert_eq!(cast[0]["name"], "Mia Malkova");
    assert_eq!(cast[1]["name"], "Francesco Malcom");
}

#[test]
fn modelcentro_falls_back_to_page_key_extraction() {
    let content = content_payload();
    let performers = performers_payload();
    let result = fixture_run(
        "stash_modelcentroapi",
        "media.url",
        json!({"url": "https://www.danidaniels.com/scene/12345/morning-workout"}),
        move |url, _| {
            if url == "https://www.danidaniels.com/" {
                return Ok(response(json!("<html>no identification here</html>")));
            }
            if url == "https://www.danidaniels.com/scene/12345/morning-workout" {
                return Ok(fox_page("321cba", "42"));
            }
            if url.contains("/content.load?") {
                return Ok(response(content.clone()));
            }
            if url.contains("/model.getModelContent?") {
                return Ok(response(performers.clone()));
            }
            panic!("unexpected URL: {url}");
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Morning Workout");
}

#[test]
fn modelcentro_splits_blob_tags_for_flagged_site() {
    let content = json!({
        "status": true,
        "response": {"collection": [{
            "title": "Split Me",
            "tags": {"collection": {"1": {"alias": "Big Tits Brown Hair"}}},
            "_resources": {"primary": [{"url": "https://cdn.rexringoxxx.xxx/c.jpg"}]}
        }]}
    });
    let performers = json!({"status": true, "response": {"collection": {}}});
    let result = fixture_run(
        "stash_modelcentroapi",
        "media.url",
        json!({"url": "https://rexringoxxx.xxx/scene/5/split"}),
        move |url, _| {
            if url == "https://rexringoxxx.xxx/" {
                return Ok(fox_page("cba", "9"));
            }
            if url.contains("/content.load?") {
                return Ok(response(content.clone()));
            }
            if url.contains("/model.getModelContent?") {
                return Ok(response(performers.clone()));
            }
            panic!("unexpected URL: {url}");
        },
    )
    .unwrap();
    let genres = result["genres"].as_array().unwrap();
    let names: Vec<_> = genres.iter().map(|g| g["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Big", "Tits", "Brown", "Hair", "Black Male"]);
}

#[test]
fn modelcentro_missing_content_is_an_error() {
    let result = fixture_run(
        "stash_modelcentroapi",
        "media.url",
        json!({"url": "https://www.danidaniels.com/scene/999/nope"}),
        |url, _| {
            if url == "https://www.danidaniels.com/" {
                return Ok(fox_page("321cba", "42"));
            }
            if url.contains("/content.load?") {
                return Ok(response(
                    json!({"status": true, "response": {"collection": []}}),
                ));
            }
            panic!("unexpected URL: {url}");
        },
    );
    assert!(result.is_err());
}

#[test]
fn modelcentro_rejects_foreign_host() {
    let result = fixture_run(
        "stash_modelcentroapi",
        "media.url",
        json!({"url": "https://example.com/scene/1/x"}),
        |_, _| panic!("no fetch expected for a foreign host"),
    );
    assert!(result.is_err());
}
