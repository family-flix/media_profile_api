use super::*;

fn next_data(post: Value) -> String {
    format!(
        "<html><body><script id=\"__NEXT_DATA__\" type=\"application/json\">{}</script></body></html>",
        json!({"props": {"pageProps": {"post": post}}})
    )
}

#[test]
fn fetishkitsch_scene_url_reads_next_data() {
    let page = next_data(json!({
        "title": "Sample_Post",
        "_id": "abc123",
        "publishDate": "Oct 9, 2017",
        "shootDate": "Sep 1, 2017",
        "shootCode": 42,
        "videoLength": 1234,
        "videoThumbnail": "https://cdn.example/thumb.jpg",
        "tags": ["Tag_One", "Tag_Two"],
        "people": ["Jane_Doe"]
    }));
    let result = fixture_run(
        "stash_fetishkitsch",
        "media.url",
        json!({"url": "https://fetishkitsch.com/post/abc123"}),
        move |url, _| {
            assert_eq!(url, "https://fetishkitsch.com/post/abc123");
            Ok(response(json!(page)))
        },
    )
    .unwrap();
    assert_eq!(result["id"], "https://fetishkitsch.com/post/abc123");
    assert_eq!(result["source"], "stash_fetishkitsch");
    assert_eq!(result["adult"], true);
    assert_eq!(result["title"], "Sample Post");
    assert_eq!(result["catalog_number"], "42");
    assert_eq!(result["release_date"], "2017-10-09");
    assert_eq!(result["runtime"], 1234);
    assert_eq!(result["poster_path"], "https://cdn.example/thumb.jpg");
    assert_eq!(result["homepage"], "https://fetishkitsch.com/post/abc123");
    assert_eq!(result["genres"][0]["name"], "Tag One");
    assert_eq!(result["genres"][1]["name"], "Tag Two");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
    assert_eq!(result["production_companies"][0]["name"], "FetishKitsch");
}

#[test]
fn fetishkitsch_missing_payload_is_not_a_fake_success() {
    let result = fixture_run(
        "stash_fetishkitsch",
        "media.url",
        json!({"url": "https://fetishkitsch.com/post/none"}),
        |_, _| Ok(response(json!("<html><body>no payload</body></html>"))),
    );
    assert!(result.is_err());
}

fn set_data(payload: Value) -> Value {
    json!({"data": payload})
}

#[test]
fn williamhiggins_scene_url_reads_json_and_model_popup() {
    let data = set_data(json!({
        "id": 555,
        "setid": 1234,
        "name": "Sample Scene",
        "category_name": "CFNM",
        "public_date": "09/10/2017",
        "info": "Some &amp; info",
        "main_image": "/img/x.jpg",
        "videoduration_min": 5,
        "videoduration_sec": 30
    }));
    let popup = concat!(
        "<div><span>Model Name:</span> <a href='/model/jane' class='m'>Jane &amp; Co</a></div>",
        "<div><span>Model Name:</span> <a href='/model/jane2' class='m'>Jane &amp; Co</a></div>",
        "<div><span>Model Name:</span> <a href='/model/john'>John Doe</a></div>"
    );
    let result = fixture_run(
        "stash_williamhiggins",
        "media.url",
        json!({"url": "https://www.cfnmeu.com/set/detail/1234"}),
        move |url, _| {
            if url == "https://www.cfnmeu.com/api/set/data?setid=1234" {
                return Ok(response(data.clone()));
            }
            if url == "https://www.cfnmeu.com/api/set/more-info?id=555" {
                return Ok(response(json!(popup)));
            }
            panic!("unexpected URL: {url}");
        },
    )
    .unwrap();
    assert_eq!(result["id"], "1234");
    assert_eq!(result["source"], "stash_williamhiggins");
    assert_eq!(result["adult"], true);
    assert_eq!(result["title"], "CFNM: Sample Scene");
    assert_eq!(result["catalog_number"], "1234");
    assert_eq!(result["homepage"], "https://www.cfnmeu.com/set/detail/1234");
    assert_eq!(result["release_date"], "2017-10-09");
    assert_eq!(result["overview"], "Some & info");
    assert_eq!(result["poster_path"], "https://www.cfnmeu.com/img/x.jpg");
    assert_eq!(result["runtime"], 330);
    assert_eq!(result["genres"][0]["name"], "CFNM");
    assert_eq!(result["production_companies"][0]["name"], "CFNM EU");
    // Duplicate model links collapse to one performer, in first-seen order.
    let cast = result["credits"]["cast"].as_array().unwrap();
    assert_eq!(cast.len(), 2);
    assert_eq!(cast[0]["name"], "Jane & Co");
    assert_eq!(cast[1]["name"], "John Doe");
}

#[test]
fn williamhiggins_rejects_foreign_host() {
    let result = fixture_run(
        "stash_williamhiggins",
        "media.url",
        json!({"url": "https://www.example.com/set/detail/1234"}),
        |_, _| panic!("must not fetch"),
    );
    assert!(result.is_err());
}
