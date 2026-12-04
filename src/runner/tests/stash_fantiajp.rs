use super::*;

const SCENE_URL: &str = "https://fantia.jp/posts/23922";
const API_URL: &str = "https://fantia.jp/api/v1/posts/23922";

const HOME_PAGE: &str =
    r##"<html><head><meta name="csrf-token" content="tok-123"></head><body></body></html>"##;

const API_BODY: &str = r#"{"post":{
  "title":"  My Post Title  ",
  "comment":"  Some description text  ",
  "thumb_micro":"https://c.fantia.jp/uploads/post/micro_abc.jpg",
  "posted_at":"Wed, 04 Dec 2024 12:00:00 +0900",
  "tags":[{"name":"Tag A"},{"name":"Tag B"}],
  "fanclub":{
    "creator_name":"Creator X",
    "name":"Fan Club Name",
    "id":"42",
    "user":{"image":{"large":"/uploads/user/avatar.jpg"}}
  }
}}"#;

// A homepage response that hands out both the CSRF token (in markup) and a
// session cookie (in headers), mirroring requests.Session persistence.
fn home_response() -> Value {
    json!({
        "text": HOME_PAGE,
        "headers": [["set-cookie", "_session_id=s3cr3t; Path=/; HttpOnly"]],
        "status": 200
    })
}

#[test]
fn fantiajp_url_maps_scene() {
    let result = fixture_run(
        "stash_fantiajp",
        "media.url",
        json!({"url": SCENE_URL}),
        |url, options| {
            if url == "https://fantia.jp/" {
                assert!(options.headers.contains_key("User-Agent"));
                return Ok(home_response());
            }
            assert_eq!(url, API_URL);
            assert_eq!(options.headers.get("X-CSRF-Token").unwrap(), "tok-123");
            assert_eq!(
                options.headers.get("X-Requested-With").unwrap(),
                "XMLHttpRequest"
            );
            assert!(
                options
                    .headers
                    .get("Cookie")
                    .unwrap()
                    .contains("_session_id=s3cr3t")
            );
            Ok(response(json!(API_BODY)))
        },
    )
    .unwrap();
    assert_eq!(result["source"], "stash_fantiajp");
    assert_eq!(result["adult"], true);
    assert_eq!(result["id"], SCENE_URL);
    assert_eq!(result["homepage"], SCENE_URL);
    assert_eq!(result["title"], "My Post Title");
    assert_eq!(result["release_date"], "2024-12-04");
    assert_eq!(result["overview"], "Some description text");
    assert_eq!(
        result["poster_path"],
        "https://c.fantia.jp/uploads/post/abc.jpg"
    );
    assert_eq!(result["production_companies"][0]["name"], "Fan Club Name");
    assert_eq!(result["genres"].as_array().unwrap().len(), 2);
    assert_eq!(result["genres"][0]["name"], "Tag A");
    assert_eq!(result["credits"]["cast"][0]["name"], "Creator X");
    assert_eq!(
        result["credits"]["cast"][0]["profile_path"],
        "https://fantia.jp/uploads/user/avatar.jpg"
    );
}

#[test]
fn fantiajp_gallery_maps_post() {
    let result = fixture_run(
        "stash_fantiajp",
        "gallery.url",
        json!({"url": SCENE_URL}),
        |url, _| {
            if url == "https://fantia.jp/" {
                return Ok(home_response());
            }
            assert_eq!(url, API_URL);
            Ok(response(json!(API_BODY)))
        },
    )
    .unwrap();
    assert_eq!(result["source"], "stash_fantiajp");
    assert_eq!(result["adult"], true);
    assert_eq!(result["id"], SCENE_URL);
    assert_eq!(result["title"], "My Post Title");
    assert_eq!(result["overview"], "Some description text");
    assert_eq!(result["image"], "https://c.fantia.jp/uploads/post/abc.jpg");
    assert_eq!(result["date"], "2024-12-04");
    assert_eq!(result["studio"], "Fan Club Name");
    assert_eq!(result["tags"].as_array().unwrap().len(), 2);
    assert_eq!(result["tags"][0], "Tag A");
    assert_eq!(result["performers"][0]["name"], "Creator X");
    assert_eq!(
        result["performers"][0]["image"],
        "https://fantia.jp/uploads/user/avatar.jpg"
    );
}

#[test]
fn fantiajp_url_without_post_id_errors() {
    let result = fixture_run(
        "stash_fantiajp",
        "media.url",
        json!({"url": "https://fantia.jp/posts/"}),
        |_, _| panic!("no fetch expected without a post id"),
    );
    assert!(result.is_err());
}

#[test]
fn fantiajp_missing_post_payload_errors() {
    let result = fixture_run(
        "stash_fantiajp",
        "media.url",
        json!({"url": SCENE_URL}),
        |url, _| {
            if url == "https://fantia.jp/" {
                return Ok(home_response());
            }
            Ok(response(json!("{}")))
        },
    );
    assert!(result.is_err());
}

#[test]
fn fantiajp_rejects_foreign_host() {
    let result = fixture_run(
        "stash_fantiajp",
        "gallery.url",
        json!({"url": "https://example.com/posts/1"}),
        |_, _| panic!("no fetch expected for a foreign host"),
    );
    assert!(result.is_err());
}
