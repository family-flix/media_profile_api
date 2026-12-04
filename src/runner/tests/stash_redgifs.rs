use super::*;

/// Returns a JSON-API response that also reports an HTTP status (the Redgifs
/// client inspects `status` for the gif lookup).
fn reply(value: Value, status: u16) -> Value {
    json!({"text": value.to_string(), "headers": [], "status": status})
}

fn gif_payload() -> Value {
    json!({
        "gif": {
            "id": "ColorfulCapitalGermanspaniel",
            "createDate": 1_700_000_000,
            "description": "A sample gif",
            "tags": ["tag one", "tag two"],
            "duration": 12.4,
            "urls": {"poster": "https://media.redgifs.com/ColorfulCapitalGermanspaniel-poster.jpg"}
        },
        "user": {
            "name": "Jane Doe",
            "username": "janedoe",
            "url": "https://www.redgifs.com/users/janedoe",
            "socialUrl1": "https://twitter.com/janedoe",
            "socialUrl2": ""
        }
    })
}

#[test]
fn redgifs_scene_url_reads_gif_and_users() {
    let body = gif_payload();
    let result = fixture_run(
        "stash_redgifs",
        "media.url",
        json!({"url": "https://www.redgifs.com/watch/ColorfulCapitalGermanspaniel"}),
        move |url, options| {
            if url == "https://api.redgifs.com/v2/auth/temporary" {
                return Ok(response(json!({"token": "tok"})));
            }
            if url == "https://api.redgifs.com/v2/gifs/colorfulcapitalgermanspaniel?users=yes" {
                assert_eq!(
                    options.headers.get("Authorization"),
                    Some(&"Bearer tok".to_string())
                );
                return Ok(reply(body.clone(), 200));
            }
            panic!("unexpected URL: {url}");
        },
    )
    .unwrap();
    // No upstream title, so the gif ID is used for display; the record ID falls
    // back to the watch URL because the model carries no catalog number.
    assert_eq!(
        result["id"],
        "https://www.redgifs.com/watch/ColorfulCapitalGermanspaniel"
    );
    assert_eq!(result["source"], "stash_redgifs");
    assert_eq!(result["adult"], true);
    assert_eq!(result["title"], "ColorfulCapitalGermanspaniel");
    assert_eq!(
        result["homepage"],
        "https://www.redgifs.com/watch/ColorfulCapitalGermanspaniel"
    );
    assert_eq!(result["overview"], "A sample gif");
    assert_eq!(result["release_date"], "2023-11-14");
    assert_eq!(result["runtime"], 12);
    assert_eq!(
        result["poster_path"],
        "https://media.redgifs.com/ColorfulCapitalGermanspaniel-poster.jpg"
    );
    assert_eq!(result["genres"][0]["name"], "tag one");
    assert_eq!(result["genres"][1]["name"], "tag two");
    assert_eq!(result["production_companies"][0]["name"], "Jane Doe");
    let cast = result["credits"]["cast"].as_array().unwrap();
    assert_eq!(cast.len(), 2);
    assert_eq!(cast[0]["name"], "Jane Doe");
    assert_eq!(cast[1]["name"], "janedoe");
}

#[test]
fn redgifs_fragment_reads_bracketed_title() {
    let body = gif_payload();
    let result = fixture_run(
        "stash_redgifs",
        "media.fragment",
        json!({"title": "Some Clip [PlainIdentifier]"}),
        move |url, _| {
            if url == "https://api.redgifs.com/v2/auth/temporary" {
                return Ok(response(json!({"token": "tok"})));
            }
            assert_eq!(
                url,
                "https://api.redgifs.com/v2/gifs/plainidentifier?users=yes"
            );
            Ok(reply(body.clone(), 200))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "ColorfulCapitalGermanspaniel");
    assert_eq!(
        result["homepage"],
        "https://www.redgifs.com/watch/ColorfulCapitalGermanspaniel"
    );
}

#[test]
fn redgifs_fragment_falls_back_to_longest_words() {
    let body = gif_payload();
    let result = fixture_run(
        "stash_redgifs",
        "media.fragment",
        json!({"filename": "/downloads/001_Identifier-mobile.mp4"}),
        move |url, _| {
            if url == "https://api.redgifs.com/v2/auth/temporary" {
                return Ok(response(json!({"token": "tok"})));
            }
            // Only the filename's longest word reaches the API.
            assert_eq!(url, "https://api.redgifs.com/v2/gifs/identifier?users=yes");
            Ok(reply(body.clone(), 200))
        },
    )
    .unwrap();
    assert_eq!(result["source"], "stash_redgifs");
    assert_eq!(
        result["homepage"],
        "https://www.redgifs.com/watch/ColorfulCapitalGermanspaniel"
    );
}

#[test]
fn redgifs_image_url_maps_image_details() {
    let body = gif_payload();
    let result = fixture_run(
        "stash_redgifs",
        "image.url",
        json!({"url": "https://redgifs.com/watch/ColorfulCapitalGermanspaniel"}),
        move |url, _| {
            if url == "https://api.redgifs.com/v2/auth/temporary" {
                return Ok(response(json!({"token": "tok"})));
            }
            assert_eq!(
                url,
                "https://api.redgifs.com/v2/gifs/colorfulcapitalgermanspaniel?users=yes"
            );
            Ok(reply(body.clone(), 200))
        },
    )
    .unwrap();
    assert_eq!(result["id"], "ColorfulCapitalGermanspaniel");
    assert_eq!(result["source"], "stash_redgifs");
    assert_eq!(result["adult"], true);
    assert_eq!(result["title"], "ColorfulCapitalGermanspaniel");
    assert_eq!(
        result["homepage"],
        "https://www.redgifs.com/watch/ColorfulCapitalGermanspaniel"
    );
    assert_eq!(result["studio"], "Jane Doe");
    assert_eq!(result["date"], "2023-11-14");
    assert_eq!(result["tags"][0], "tag one");
    assert_eq!(
        result["image"],
        "https://media.redgifs.com/ColorfulCapitalGermanspaniel-poster.jpg"
    );
    let performers = result["performers"].as_array().unwrap();
    assert_eq!(performers.len(), 2);
    assert_eq!(performers[0]["name"], "Jane Doe");
    assert_eq!(performers[1]["name"], "janedoe");
}

#[test]
fn redgifs_search_with_plain_keyword_returns_empty() {
    let result = fixture_run(
        "stash_redgifs",
        "media.search",
        json!({"keyword": "plain words"}),
        move |url, _| {
            if url == "https://api.redgifs.com/v2/auth/temporary" {
                return Ok(response(json!({"token": "tok"})));
            }
            // No parseable ID, so the raw keyword is tried and 404s.
            assert_eq!(
                url,
                "https://api.redgifs.com/v2/gifs/plain%20words?users=yes"
            );
            Ok(reply(json!(""), 404))
        },
    )
    .unwrap();
    assert_eq!(result.as_array().unwrap().len(), 0);
}

#[test]
fn redgifs_missing_gif_is_an_error() {
    let result = fixture_run(
        "stash_redgifs",
        "media.url",
        json!({"url": "https://www.redgifs.com/watch/removedgif"}),
        move |url, _| {
            if url == "https://api.redgifs.com/v2/auth/temporary" {
                return Ok(response(json!({"token": "tok"})));
            }
            assert_eq!(url, "https://api.redgifs.com/v2/gifs/removedgif?users=yes");
            Ok(reply(json!(""), 404))
        },
    );
    assert!(result.is_err());
}
