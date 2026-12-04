use super::*;

const SITE_UUID: &str = "E6B595104E3411DF98790800200C9A66";

fn movie_payload() -> Value {
    json!({
        "UUID": "ABC123",
        "name": "Morning Craving",
        "path": "/model/liv-lauren/movie/20260820/MORNING_CRAVING",
        "publishedAt": "2026-08-20T00:00:00Z",
        "description": "<p>A sample scene.</p>",
        "siteUUID": SITE_UUID,
        "runtime": 1234,
        "tags": ["Romantic", "Outdoor"],
        "photographers": [{"name": "John Doe"}],
        "crew": [{"role": "Still Photographer", "names": ["Jane Crew"]}],
        "models": [{
            "name": "Liv Lauren",
            "siteUUID": SITE_UUID,
            "headshotImagePath": "/model/liv.jpg",
            "gender": "female"
        }],
        "splashImagePath": "/movie/cover.jpg"
    })
}

fn model_payload() -> Value {
    json!({
        "name": "Liv Lauren",
        "path": "/model/liv-lauren",
        "gender": "female",
        "ethnicity": "Caucasian",
        "country": {"name": "Ukraine"},
        "height": 170,
        "weight": 55,
        "size": "34-24-35",
        "biography": "Bio here",
        "hair": "blonde",
        "eyes": "blue",
        "siteUUID": SITE_UUID,
        "headshotImagePath": "/model/liv.jpg"
    })
}

#[test]
fn sarj_scene_url_reads_movie_record() {
    let body = movie_payload();
    let result = fixture_run(
        "stash_sarj_llc",
        "media.url",
        json!({"url": "https://www.metart.com/model/liv-lauren/movie/20260820/MORNING_CRAVING"}),
        move |url, _| {
            assert_eq!(
                url,
                "https://www.metart.com/api/movie?name=MORNING_CRAVING&date=20260820"
            );
            Ok(response(body.clone()))
        },
    )
    .unwrap();
    assert_eq!(result["id"], "ABC123");
    assert_eq!(result["source"], "stash_sarj_llc");
    assert_eq!(result["adult"], true);
    assert_eq!(result["title"], "Morning Craving");
    assert_eq!(result["catalog_number"], "ABC123");
    assert_eq!(result["release_date"], "2026-08-20");
    assert_eq!(result["overview"], "A sample scene.");
    assert_eq!(result["runtime"], 1234);
    assert_eq!(
        result["poster_path"],
        "https://cdn.metartnetwork.com/E6B595104E3411DF98790800200C9A66/movie/cover.jpg"
    );
    assert_eq!(
        result["homepage"],
        "https://www.metart.com/model/liv-lauren/movie/20260820/MORNING_CRAVING"
    );
    assert_eq!(result["production_companies"][0]["name"], "MetArt");
    assert_eq!(result["genres"][0]["name"], "Romantic");
    assert_eq!(result["genres"][1]["name"], "Outdoor");
    assert_eq!(result["credits"]["cast"][0]["name"], "Liv Lauren");
    assert_eq!(
        result["credits"]["cast"][0]["profile_path"],
        "https://cdn.metartnetwork.com/E6B595104E3411DF98790800200C9A66/model/liv.jpg"
    );
    let crew = result["credits"]["crew"].as_array().unwrap();
    assert_eq!(crew.len(), 2);
    assert_eq!(crew[0]["name"], "John Doe");
    assert_eq!(crew[1]["name"], "Jane Crew");
    assert_eq!(crew[1]["job"], "Director");
}

#[test]
fn sarj_scene_search_maps_movies() {
    let search = json!({
        "total": 1,
        "items": [{
            "type": "MOVIE",
            "item": {
                "name": "Morning Craving",
                "path": "/model/liv-lauren/movie/20260820/MORNING_CRAVING",
                "publishedAt": "2026-08-20T00:00:00Z",
                "siteUUID": SITE_UUID,
                "thumbnailCoverPath": "/thumb.jpg",
                "models": [{"name": "Liv Lauren"}]
            }
        }]
    });
    let result = fixture_run(
        "stash_sarj_llc",
        "media.search",
        json!({"keyword": "Morning"}),
        move |url, _| {
            assert_eq!(
                url,
                "https://metartnetwork.com/api/search-results?searchPhrase=Morning&pageSize=30&sortBy=relevance&page=1"
            );
            Ok(response(search.clone()))
        },
    )
    .unwrap();
    let scenes = result.as_array().unwrap();
    assert_eq!(scenes.len(), 1);
    assert_eq!(scenes[0]["source"], "stash_sarj_llc");
    assert_eq!(scenes[0]["title"], "Morning Craving");
    assert_eq!(scenes[0]["release_date"], "2026-08-20");
    assert_eq!(
        scenes[0]["homepage"],
        "https://www.metartnetwork.com/model/liv-lauren/movie/20260820/MORNING_CRAVING"
    );
    assert_eq!(scenes[0]["poster_path"], "https://www.metart.com/thumb.jpg");
}

#[test]
fn sarj_gallery_url_reads_gallery_endpoint() {
    let body = movie_payload();
    let result = fixture_run(
        "stash_sarj_llc",
        "gallery.url",
        json!({"url": "https://www.metart.com/model/liv-lauren/movie/20260820/MORNING_CRAVING"}),
        move |url, _| {
            assert_eq!(
                url,
                "https://www.metart.com/api/gallery?name=MORNING_CRAVING&date=20260820"
            );
            Ok(response(body.clone()))
        },
    )
    .unwrap();
    assert_eq!(result["id"], "ABC123");
    assert_eq!(result["source"], "stash_sarj_llc");
    assert_eq!(result["adult"], true);
    assert_eq!(result["title"], "Morning Craving");
    assert_eq!(result["date"], "2026-08-20");
    assert_eq!(result["overview"], "A sample scene.");
    assert_eq!(result["studio"], "MetArt");
    assert_eq!(result["tags"][0], "Romantic");
    assert_eq!(result["tags"][1], "Outdoor");
    assert_eq!(result["performers"][0]["name"], "Liv Lauren");
    assert_eq!(
        result["performers"][0]["image"],
        "https://cdn.metartnetwork.com/E6B595104E3411DF98790800200C9A66/model/liv.jpg"
    );
}

#[test]
fn sarj_gallery_url_falls_back_to_movie_endpoint() {
    let body = movie_payload();
    let result = fixture_run(
        "stash_sarj_llc",
        "gallery.url",
        json!({"url": "https://www.metart.com/model/liv-lauren/movie/20260820/MORNING_CRAVING"}),
        move |url, _| {
            if url.contains("/api/gallery?") {
                // Empty body makes JSON parsing fail, which the client treats as a miss.
                return Ok(response(json!("")));
            }
            assert_eq!(
                url,
                "https://www.metart.com/api/movie?name=MORNING_CRAVING&date=20260820"
            );
            Ok(response(body.clone()))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Morning Craving");
}

#[test]
fn sarj_performer_url_reads_model_record() {
    let body = model_payload();
    let result = fixture_run(
        "stash_sarj_llc",
        "performer.url",
        json!({"url": "https://www.metart.com/model/liv-lauren"}),
        move |url, _| {
            assert_eq!(
                url,
                "https://www.metart.com/api/model?name=Liv%20Lauren&order=DATE&direction=DESC"
            );
            Ok(response(body.clone()))
        },
    )
    .unwrap();
    assert_eq!(result["source"], "stash_sarj_llc");
    assert_eq!(result["adult"], true);
    assert_eq!(result["id"], "https://www.metart.com/model/liv-lauren");
    assert_eq!(result["name"], "Liv Lauren");
    assert_eq!(result["gender"], "female");
    assert_eq!(result["ethnicity"], "Caucasian");
    assert_eq!(result["country"], "Ukraine");
    assert_eq!(result["height"], 170);
    assert_eq!(result["weight"], 55);
    assert_eq!(result["measurements"], "34-24-35");
    assert_eq!(result["overview"], "Bio here");
    assert_eq!(result["hair_color"], "Blonde");
    assert_eq!(result["eye_color"], "Blue");
    assert_eq!(
        result["image"],
        "https://cdn.metartnetwork.com/E6B595104E3411DF98790800200C9A66/model/liv.jpg"
    );
    assert_eq!(result["urls"][0], "https://www.metart.com/model/liv-lauren");
}

#[test]
fn sarj_performer_search_maps_models() {
    let search = json!({
        "total": 1,
        "items": [{
            "type": "model",
            "item": {"name": "Liv Lauren", "path": "/model/liv-lauren"}
        }]
    });
    let result = fixture_run(
        "stash_sarj_llc",
        "performer.search",
        json!({"keyword": "Liv"}),
        move |url, _| {
            assert_eq!(
                url,
                "https://metartnetwork.com/api/search-results?searchPhrase=Liv&pageSize=30&sortBy=relevance&page=1"
            );
            Ok(response(search.clone()))
        },
    )
    .unwrap();
    let performers = result.as_array().unwrap();
    assert_eq!(performers.len(), 1);
    assert_eq!(performers[0]["source"], "stash_sarj_llc");
    assert_eq!(performers[0]["name"], "Liv Lauren");
    assert_eq!(
        performers[0]["urls"][0],
        "https://www.metartnetwork.com/model/liv-lauren"
    );
}

#[test]
fn sarj_missing_movie_is_an_error() {
    let result = fixture_run(
        "stash_sarj_llc",
        "media.url",
        json!({"url": "https://www.metart.com/model/x/movie/20260820/MISSING"}),
        |_, _| Ok(response(json!(""))),
    );
    assert!(result.is_err());
}
