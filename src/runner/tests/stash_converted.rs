use super::*;

const TENMUSUME: &str = include_str!("../../../tests/fixtures/stash_10musume.json");
const PONDO: &str = include_str!("../../../tests/fixtures/stash_1pondo.json");

fn json_fixture(content: &str) -> Value {
    serde_json::from_str(content).unwrap()
}

#[test]
fn converted_10musume_handles_url_and_fragment_with_the_same_json_fields() {
    let body = json_fixture(TENMUSUME);
    let result = fixture_run(
        "stash_10musume",
        "media.url",
        json!({"url":"https://en.10musume.com/movies/012345_01/sample"}),
        move |url, options| {
            assert_eq!(
                url,
                "https://en.10musume.com/dyn/phpauto/movie_details/movie_id/012345_01.json"
            );
            assert_eq!(options.headers["Accept"], "application/json");
            Ok(response(body.clone()))
        },
    )
    .unwrap();
    assert_eq!(result["id"], "012345_01");
    assert_eq!(result["source"], "stash_10musume");
    assert_eq!(result["adult"], true);
    assert_eq!(result["media_type"], "movie");
    assert_eq!(result["title"], "Sample Title");
    assert_eq!(result["catalog_number"], "012345_01");
    assert_eq!(result["overview"], "A sample description.");
    assert_eq!(result["release_date"], "2024-01-15");
    assert_eq!(
        result["poster_path"],
        "https://www.10musume.com/images.example/1.jpg"
    );
    assert_eq!(
        result["homepage"],
        "https://en.10musume.com/movies/012345_01/"
    );
    assert_eq!(result["credits"]["cast"][0]["name"], "Sample Performer");
    assert_eq!(result["credits"]["cast"][0]["order"], 0);
    assert_eq!(result["genres"][0]["name"], "Sample Tag");
    assert_eq!(result["genres"][1]["name"], "Second Tag");
    assert_eq!(result["production_companies"][0]["name"], "10Musume");

    let body = json_fixture(TENMUSUME);
    let result = fixture_run(
        "stash_10musume",
        "media.fragment",
        json!({"filename":"012345_01.mp4"}),
        move |url, _| {
            assert!(url.ends_with("/movie_id/012345_01.json"));
            Ok(response(body.clone()))
        },
    )
    .unwrap();
    assert_eq!(result["id"], "012345_01");
}

#[test]
fn converted_1pondo_accepts_urls_and_filenames_and_keeps_unknown_code_null() {
    let body = json_fixture(PONDO);
    let result = fixture_run(
        "stash_1pondo",
        "media.url",
        json!({"url":"https://en.1pondo.tv/movies/401234_001/sample"}),
        move |url, _| {
            assert_eq!(
                url,
                "https://en.1pondo.tv/dyn/phpauto/movie_details/movie_id/401234_001.json"
            );
            Ok(response(body.clone()))
        },
    )
    .unwrap();
    assert_eq!(result["id"], "401234_001");
    assert_eq!(result["catalog_number"], Value::Null);
    assert_eq!(result["title"], "Pondo Sample");
    assert_eq!(result["release_date"], "2023-12-01");
    assert_eq!(
        result["homepage"],
        "https://en.1pondo.tv/movies/401234_001/"
    );
    assert_eq!(result["credits"]["cast"][0]["name"], "Pondo Performer");
    assert_eq!(result["production_companies"][0]["name"], "1Pondo");

    let body = json_fixture(PONDO);
    let result = fixture_run(
        "stash_1pondo",
        "media.fragment",
        json!({"filename":"401234_001.mp4"}),
        move |url, _| {
            assert!(url.ends_with("/movie_id/401234_001.json"));
            Ok(response(body.clone()))
        },
    )
    .unwrap();
    assert_eq!(result["id"], "401234_001");
}

#[test]
fn converted_pornbox_uses_gjson_queries_projection_and_flatten() {
    let result = fixture_run(
        "stash_pornbox",
        "media.url",
        json!({"url":"https://pornbox.com/application/watch-page/12345"}),
        |url, options| {
            assert_eq!(url, "https://pornbox.com/contents/12345");
            assert_eq!(options.headers["Accept"], "application/json");
            Ok(response(json!({
                "scene_name": "ABCD1234 Sample Scene",
                "publish_date": "2024-05-06T10:00:00Z",
                "niches": [{"niche":"Tag One"},{"niche":"Tag Two"}],
                "models": [{"model_name":"Model A"}],
                "male_models": [{"model_name":"Actor B"}],
                "player_poster": "https://img.test/poster.jpg",
                "small_description": "line<br/>two &amp; more",
                "studio": "Pornbox Studio",
                "id": "12345"
            })))
        },
    )
    .unwrap();
    assert_eq!(result["id"], "12345");
    assert_eq!(result["title"], "ABCD1234 Sample Scene");
    assert_eq!(result["release_date"], "2024-05-06");
    assert_eq!(result["poster_path"], "https://img.test/poster.jpg");
    assert_eq!(result["overview"], "line two & more");
    assert_eq!(result["genres"][0]["name"], "Tag One");
    assert_eq!(result["genres"][1]["name"], "Tag Two");
    assert_eq!(result["credits"]["cast"][0]["name"], "Model A");
    assert_eq!(result["credits"]["cast"][1]["name"], "Actor B");
    assert_eq!(result["production_companies"][0]["name"], "Pornbox Studio");
    assert_eq!(
        result["homepage"],
        "https://pornbox.com/application/watch-page/12345"
    );
}

#[test]
fn converted_bondagekitties_expands_common_variables() {
    let result = fixture_run(
        "stash_bondagekitties",
        "media.url",
        json!({"url":"https://bondagekitties.com/product/sample-kitty"}),
        |url, _| {
            assert_eq!(
                url,
                "https://www.bondagekitties.com/wp-json/wp/v2/product?slug=sample-kitty&_embed"
            );
            Ok(response(json!([{
                "title": {"rendered": "Sample Kitty"},
                "content": {"rendered": "<p>A <strong>kitty</strong> scene.</p>"},
                "date": "2024-02-03T09:00:00",
                "link": "https://www.bondagekitties.com/product/sample-kitty",
                "_embedded": {
                    "wp:featuredmedia": [{"source_url": "https://img.test/kitty.jpg"}],
                    "wp:term": [
                        [
                            {"taxonomy": "product_cat", "name": "Category"},
                            {"taxonomy": "product_tag", "name": "Tag One"},
                            {"taxonomy": "product_tag", "name": "Tag Two"}
                        ]
                    ]
                }
            }])))
        },
    )
    .unwrap();
    assert_eq!(
        result["id"],
        "https://www.bondagekitties.com/wp-json/wp/v2/product?slug=sample-kitty&_embed"
    );
    assert_eq!(result["title"], "Sample Kitty");
    assert_eq!(result["overview"], "A kitty scene.");
    assert_eq!(result["release_date"], "2024-02-03");
    assert_eq!(result["poster_path"], "https://img.test/kitty.jpg");
    assert_eq!(result["genres"][0]["name"], "Category");
    assert_eq!(result["credits"]["cast"][0]["name"], "Tag One");
    assert_eq!(result["credits"]["cast"][1]["name"], "Tag Two");
    assert_eq!(
        result["homepage"],
        "https://www.bondagekitties.com/product/sample-kitty"
    );
}

#[test]
fn converted_sources_reject_foreign_urls_and_unsupported_markup() {
    assert!(
        fixture_run(
            "stash_10musume",
            "media.url",
            json!({"url":"https://other.test/movies/012345_01"}),
            |_, _| panic!("foreign URL reached upstream")
        )
        .is_err()
    );
    assert!(
        fixture_run(
            "stash_10musume",
            "media.url",
            json!({"url":"https://en.10musume.com/movies/012345_01"}),
            |_, _| Ok(response(json!({"MovieID":"012345_01"})))
        )
        .is_err()
    );
    assert!(
        fixture_run(
            "stash_10musume",
            "media.url",
            json!({"url":"https://en.10musume.com/movies/012345_01"}),
            |_, _| Ok(response(
                json!({"TitleEn":"Title","Release":"15/01/2024","MovieID":"012345_01"})
            ))
        )
        .is_err()
    );
}
