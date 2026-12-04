use super::*;

fn scene_payload() -> Value {
    json!({
        "movieId": "ABC123",
        "movieFanHao": "ABC-123",
        "title_en": "Sample Movie",
        "title_ja": "サンプル",
        "description": "A sample scene.",
        "releaseDate": "2024-03-05",
        "length": 120,
        "posterLarge": "https://jp.netcdn.space/digital/video/abc/abcpl.jpg",
        "studio": {"studioId": "s1", "studioName": "Studio One"},
        "director": {"directorId": "d1", "directorName": "Dir Person"},
        "genre": [
            {"genreId": "g1", "genreName": "Drama"},
            {"genreId": "g2", "genreName": ""}
        ],
        "star": [
            {
                "starId": "p1",
                "starName_en": "Jane Doe",
                "starName_ja": "ジェーン",
                "hasAvatar": true,
                "avatarUrl": "https://jp.netcdn.space/mono/actjpgs/jane.jpg"
            },
            {"starId": "p2", "starName_en": "", "hasAvatar": false}
        ]
    })
}

#[test]
fn avmoo_scene_url_posts_movie_and_maps_details() {
    let payload = scene_payload();
    let result = fixture_run(
        "stash_avmoo",
        "media.url",
        json!({"url": "https://avmoo.shop/en/movies/ABC123"}),
        move |url, options| {
            assert_eq!(url, "https://avmoo.shop/jav/data/api/getMovie");
            assert_eq!(options.method.as_deref(), Some("POST"));
            assert_eq!(
                options.headers.get("Content-Type").map(String::as_str),
                Some("application/json")
            );
            assert_eq!(options.body.as_deref(), Some(r#"{"movieId":"ABC123"}"#));
            Ok(response(json!({"code": 200, "data": payload.clone()})))
        },
    )
    .unwrap();
    assert_eq!(result["id"], "ABC123");
    assert_eq!(result["source"], "stash_avmoo");
    assert_eq!(result["adult"], true);
    assert_eq!(result["title"], "Sample Movie");
    assert_eq!(result["catalog_number"], "ABC-123");
    assert_eq!(result["release_date"], "2024-03-05");
    assert_eq!(result["runtime"], 7200);
    assert_eq!(result["overview"], "A sample scene.");
    assert_eq!(
        result["poster_path"],
        "https://pics.dmm.co.jp/digital/video/abc/abcpl.jpg"
    );
    assert_eq!(result["homepage"], "https://avmoo.shop/en/movies/ABC123");
    assert_eq!(result["production_companies"][0]["name"], "Studio One");
    let genres = result["genres"].as_array().unwrap();
    assert_eq!(genres.len(), 1);
    assert_eq!(genres[0]["name"], "Drama");
    assert_eq!(result["credits"]["crew"][0]["name"], "Dir Person");
    assert_eq!(result["credits"]["crew"][0]["job"], "Director");
    let cast = result["credits"]["cast"].as_array().unwrap();
    assert_eq!(cast.len(), 1);
    assert_eq!(cast[0]["name"], "Jane Doe");
    assert_eq!(
        cast[0]["profile_path"],
        "https://pics.dmm.co.jp/mono/actjpgs/jane.jpg"
    );
}

#[test]
fn avmoo_locale_fallback_and_nowprinting_image() {
    let payload = json!({
        "movieId": "XYZ9",
        "title_en": "Fallback Title",
        "description": "Desc",
        "length": 1,
        "posterLarge": "https://jp.netcdn.space/nowprinting/pl.jpg",
        "star": []
    });
    let result = fixture_run(
        "stash_avmoo",
        "media.url",
        json!({"url": "https://www.avsox.click/zh/movies/XYZ9"}),
        move |url, _| {
            assert_eq!(url, "https://avsox.click/javu/data/api/getMovie");
            Ok(response(json!({"code": 200, "data": payload.clone()})))
        },
    )
    .unwrap();
    // zh locale misses, so it falls back to the English key.
    assert_eq!(result["title"], "Fallback Title");
    // A runtime of 1 minute is an "unknown" sentinel upstream, so no runtime.
    assert_eq!(result["runtime"], Value::Null);
    // Posters marked "nowprinting" are dropped.
    assert_eq!(result["poster_path"], Value::Null);
    assert!(result["credits"]["cast"].as_array().unwrap().is_empty());
}

#[test]
fn avmoo_performer_url_posts_star_and_maps_model() {
    let payload = json!({
        "starId": "p1",
        "starName_en": "Jane Doe",
        "starName_ja": "ジェーン",
        "birthday": "1990-01-02",
        "hasAvatar": true,
        "avatarUrl": "https://jp.netcdn.space/mono/actjpgs/jane.jpg",
        "size": {"T": 160, "B": 88, "W": 60, "H": 90, "C": "D"}
    });
    let result = fixture_run(
        "stash_avmoo",
        "performer.url",
        json!({"url": "https://avmoo.shop/en/actresses/p1"}),
        move |url, options| {
            assert_eq!(url, "https://avmoo.shop/jav/data/api/getStar");
            assert_eq!(options.method.as_deref(), Some("POST"));
            assert_eq!(options.body.as_deref(), Some(r#"{"starId":"p1"}"#));
            Ok(response(json!({"code": 200, "data": payload.clone()})))
        },
    )
    .unwrap();
    assert_eq!(result["source"], "stash_avmoo");
    assert_eq!(result["adult"], true);
    assert_eq!(result["id"], "https://avmoo.shop/en/actresses/p1");
    assert_eq!(result["name"], "Jane Doe");
    assert_eq!(result["aliases"][0], "ジェーン");
    assert_eq!(result["urls"][0], "https://avmoo.shop/en/actresses/p1");
    assert_eq!(result["birth_date"], "1990-01-02");
    assert_eq!(result["height"], 160);
    assert_eq!(result["measurements"], "88D-60-90");
    assert_eq!(
        result["image"],
        "https://pics.dmm.co.jp/mono/actjpgs/jane.jpg"
    );
    assert_eq!(result["gender"], Value::Null);
}

#[test]
fn avmoo_performer_without_avatar_or_measurements_stays_unknown() {
    let payload = json!({
        "starId": "p2",
        "starName_en": "Solo Star",
        "hasAvatar": false,
        "size": {"T": 0, "B": 80}
    });
    let result = fixture_run(
        "stash_avmoo",
        "performer.url",
        json!({"url": "https://avheat.shop/ja/actresses/p2"}),
        move |url, _| {
            assert_eq!(url, "https://avheat.shop/wav/data/api/getStar");
            Ok(response(json!({"code": 200, "data": payload.clone()})))
        },
    )
    .unwrap();
    assert_eq!(result["name"], "Solo Star");
    assert!(result["aliases"].as_array().unwrap().is_empty());
    assert_eq!(result["image"], Value::Null);
    assert_eq!(result["height"], Value::Null);
    assert_eq!(result["measurements"], Value::Null);
    assert_eq!(result["birth_date"], Value::Null);
}

#[test]
fn avmoo_api_error_code_is_not_an_empty_success() {
    let result = fixture_run(
        "stash_avmoo",
        "media.url",
        json!({"url": "https://avmoo.shop/en/movies/MISSING"}),
        |_, _| Ok(response(json!({"code": 500, "message": "not found"}))),
    );
    assert!(result.is_err());
}

#[test]
fn avmoo_missing_performer_data_is_an_error() {
    let result = fixture_run(
        "stash_avmoo",
        "performer.url",
        json!({"url": "https://avmoo.shop/en/actresses/none"}),
        |_, _| Ok(response(json!({"code": 200, "data": null}))),
    );
    assert!(result.is_err());
}

#[test]
fn avmoo_rejects_foreign_host_and_wrong_kind() {
    let wrong_kind = fixture_run(
        "stash_avmoo",
        "media.url",
        json!({"url": "https://avmoo.shop/en/actresses/p1"}),
        |_, _| panic!("no fetch expected for a mismatched URL kind"),
    );
    assert!(wrong_kind.is_err());
    let foreign = fixture_run(
        "stash_avmoo",
        "media.url",
        json!({"url": "https://example.com/en/movies/ABC123"}),
        |_, _| panic!("no fetch expected for an unknown host"),
    );
    assert!(foreign.is_err());
}
