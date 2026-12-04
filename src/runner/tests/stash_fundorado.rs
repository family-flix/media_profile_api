use super::*;

fn detail_payload(video: Value) -> Value {
    json!({ "video": video })
}

#[test]
fn fundorado_scene_url_maps_details() {
    let payload = detail_payload(json!({
        "id": 12345,
        "slug": "some-slug",
        "title": {"en": "English Title"},
        "description": {"en": "A sample scene."},
        "publication_date": "2023-05-01T22:00:00Z",
        "actors": [{"name": "Ava Addams"}, {"name": "Dani Daniels"}],
        "genres": [{"title": {"en": "Anal"}}, {"title": {"de": "Teen"}}],
        "labels": [{"name": "TryTeens.com"}],
        "artwork": {"original": "/media/cover.jpg", "large": null},
    }));
    let result = fixture_run(
        "stash_fundorado",
        "media.url",
        json!({"url": "https://www.tryteens.com/video/12345/some-slug"}),
        move |url, _| {
            assert_eq!(url, "https://api.fundorado.com/api/videodetail/12345");
            Ok(response(payload.clone()))
        },
    )
    .unwrap();
    assert_eq!(result["id"], "12345");
    assert_eq!(result["source"], "stash_fundorado");
    assert_eq!(result["adult"], true);
    assert_eq!(result["title"], "English Title");
    assert_eq!(result["overview"], "A sample scene.");
    assert_eq!(result["catalog_number"], "12345");
    // Midnight Amsterdam shifted +2h lands on the next UTC day.
    assert_eq!(result["release_date"], "2023-05-02");
    assert_eq!(
        result["poster_path"],
        "https://s01.uni73d.net/media/cover.jpg"
    );
    assert_eq!(
        result["homepage"],
        "https://tryteens.com/video/12345/some-slug"
    );
    assert_eq!(result["production_companies"][0]["name"], "Try Teens");
    let genres = result["genres"].as_array().unwrap();
    let names: Vec<_> = genres.iter().map(|g| g["name"].as_str().unwrap()).collect();
    // "te" falls back to the first localized value.
    assert_eq!(names, ["Anal", "Teen"]);
    let cast = result["credits"]["cast"].as_array().unwrap();
    assert_eq!(cast.len(), 2);
    assert_eq!(cast[0]["name"], "Ava Addams");
    assert_eq!(cast[1]["name"], "Dani Daniels");
}

#[test]
fn fundorado_collection_id_uses_teencoreclub_host() {
    let payload = detail_payload(json!({
        "id": 9,
        "slug": "scene",
        "title": {"en": "Collection Scene"},
        "collection_id": 2,
        "labels": [],
        "cover": {"original": "https://cdn.example/cover.jpg"},
    }));
    let result = fixture_run(
        "stash_fundorado",
        "media.url",
        json!({"url": "https://www.defiled18.com/video/9/scene"}),
        move |url, _| {
            assert_eq!(url, "https://api.fundorado.com/api/videodetail/9");
            Ok(response(payload.clone()))
        },
    )
    .unwrap();
    assert_eq!(result["homepage"], "https://teencoreclub.com/video/9/scene");
    assert_eq!(result["production_companies"][0]["name"], "Defiled 18");
    assert_eq!(result["poster_path"], "https://cdn.example/cover.jpg");
}

#[test]
fn fundorado_studio_id_fallback_queries_api() {
    let detail = detail_payload(json!({
        "id": 55,
        "slug": "club",
        "title": {"en": "Night Club"},
        "studio_id": 77,
        "studio": {"name": "Night Club Studio"},
    }));
    let studios = json!([{"id": 77, "name": "Night Club Studio"}]);
    let result = fixture_run(
        "stash_fundorado",
        "media.url",
        json!({"url": "https://nightclub.eu/video/55/club"}),
        move |url, _| {
            if url == "https://api.fundorado.com/api/videodetail/55" {
                return Ok(response(detail.clone()));
            }
            if url == "https://api.fundorado.com/api/meta/studiobyids?ss=77" {
                return Ok(response(studios.clone()));
            }
            panic!("unexpected URL: {url}");
        },
    )
    .unwrap();
    assert_eq!(
        result["production_companies"][0]["name"],
        "Night Club Studio"
    );
    // The host is not in OWN_SITES, so the video is not treated as bulk-migrated.
    assert!(result["release_date"].is_null());
}

#[test]
fn fundorado_bulk_migrated_omits_year_only_date() {
    let payload = detail_payload(json!({
        "id": 3,
        "slug": "old",
        "title": {"en": "Old Scene"},
        "publication_date": "2019-08-01T10:00:00Z",
        "studio": {"name": "Some Other Studio"},
        "meta": {"year": 2019},
        "labels": [],
    }));
    let result = fixture_run(
        "stash_fundorado",
        "media.url",
        json!({"url": "https://taworship.com/video/3/old"}),
        move |url, _| {
            assert_eq!(url, "https://api.fundorado.com/api/videodetail/3");
            Ok(response(payload.clone()))
        },
    )
    .unwrap();
    assert_eq!(result["production_companies"][0]["name"], "TA Worship");
    // The only reliable date is a bare year, which the media model cannot carry.
    assert!(result["release_date"].is_null());
}

#[test]
fn fundorado_missing_video_is_an_error() {
    let result = fixture_run(
        "stash_fundorado",
        "media.url",
        json!({"url": "https://tryteens.com/video/999/nope"}),
        |url, _| {
            assert_eq!(url, "https://api.fundorado.com/api/videodetail/999");
            Ok(response(json!({"video": null})))
        },
    );
    assert!(result.is_err());
}

#[test]
fn fundorado_rejects_foreign_host() {
    let result = fixture_run(
        "stash_fundorado",
        "media.url",
        json!({"url": "https://example.com/video/1/x"}),
        |_, _| panic!("no fetch expected for a foreign host"),
    );
    assert!(result.is_err());
}
