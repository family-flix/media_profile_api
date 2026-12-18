use super::*;
use serde_json::json;

fn manifest() -> Manifest {
    Manifest {
        id: "fixture".into(),
        name: "Fixture".into(),
        version: "1".into(),
        category: "adult".into(),
        domains: vec!["example.com".into()],
        weight: 50,
        default_enabled: true,
        config_schema: None,
        capabilities: None,
    }
}

fn movie() -> Value {
    json!({"id":"ABC-123","media_type":"movie","title":"Movie","homepage":"https://example.com/movie"})
}

fn tv() -> Value {
    json!({"id":"album","media_type":"tv","name":"Series","homepage":"https://example.com/album","seasons":[{
        "id":"album","name":"Series","season_number":null,"episode_count":1,"episodes":[{
            "id":"v1_opaque-id","name":"Episode","homepage":"https://example.com/episode","episode_number":1,"season_number":null,"air_date":"2024-02-29","runtime":42
        }]
    }]})
}

#[test]
fn summaries_use_tmdb_names_and_host_owned_identity() {
    let mut input = movie();
    input["source"] = json!("forged");
    input["adult"] = json!(false);
    input["year"] = json!(2026);
    input["cover"] = json!("legacy field must not leak");
    let output = normalize(json!([input]), "search", &manifest()).unwrap();
    let item = &output[0];
    assert_eq!(item["id"], "ABC-123");
    assert_eq!(item["source"], "fixture");
    assert_eq!(item["adult"], true);
    assert_eq!(item["year"], 2026);
    assert_eq!(item["release_date"], Value::Null);
    assert_eq!(item["original_title"], Value::Null);
    assert_eq!(item["vote_average"], Value::Null);
    assert_eq!(item["poster_path"], Value::Null);
    assert!(item.get("name").is_none());
    assert!(item.get("cover").is_none());
    let output = normalize(json!([tv()]), "search", &manifest()).unwrap();
    assert_eq!(output[0]["name"], "Series");
    assert_eq!(output[0]["first_air_date"], Value::Null);
    assert!(output[0].get("title").is_none());
    assert!(output[0].get("seasons").is_none());
}

#[test]
fn details_preserve_seasons_episodes_credits_and_nullable_metadata() {
    let mut input = tv();
    input["genres"] = json!([{"id":null,"name":"Drama"}]);
    input["credits"] = json!({"cast":[{"id":null,"name":"Actor","character":null,"order":0,"profile_path":null}],"crew":[]});
    let output = normalize(input, "details", &manifest()).unwrap();
    assert_eq!(output["seasons"][0]["season_number"], Value::Null);
    assert_eq!(output["seasons"][0]["episodes"][0]["id"], "v1_opaque-id");
    assert_eq!(output["seasons"][0]["episodes"][0]["runtime"], 42);
    assert_eq!(output["credits"]["cast"][0]["name"], "Actor");
    assert_eq!(output["genres"][0]["id"], Value::Null);
    assert_eq!(output["number_of_seasons"], Value::Null);
    assert!(output.get("episodes").is_none());
    let output = normalize(movie(), "details", &manifest()).unwrap();
    assert!(output.get("seasons").is_none());
    assert_eq!(output["runtime"], Value::Null);
    assert_eq!(output["credits"], json!({"cast":[],"crew":[]}));
}

#[test]
fn rejects_legacy_shapes_wrong_types_invalid_dates_ratings_and_urls() {
    for input in [
        json!({"id":"1","title":"Legacy","url":"https://example.com/1"}),
        json!({"id":123,"media_type":"movie","title":"Movie","homepage":"https://example.com/1"}),
        json!({"id":"1","media_type":"tv","title":"Wrong name field","homepage":"https://example.com/1"}),
    ] {
        assert!(normalize(json!([input]), "search", &manifest()).is_err());
    }
    for (field, bad_value) in [
        ("release_date", json!("2026")),
        ("release_date", json!("2026-02-29")),
        ("release_date", json!("2024-04-31")),
        ("release_date", json!("2024-00-01")),
        ("poster_path", json!("javascript:alert(1)")),
        ("homepage", json!("https://user:password@example.com/")),
        ("vote_average", json!(11)),
        ("vote_count", json!(-1)),
        ("year", json!(0)),
        ("original_language", json!("zh-CN")),
    ] {
        let mut input = movie();
        input[field] = bad_value;
        assert!(
            normalize(json!([input]), "search", &manifest()).is_err(),
            "{field}"
        );
    }
    for valid in ["2024-02-29", "2000-02-29", "2026-12-02"] {
        let mut input = movie();
        input["release_date"] = json!(valid);
        assert!(normalize(json!([input]), "search", &manifest()).is_ok());
    }
}

#[test]
fn rejects_duplicate_episodes_wrong_seasons_and_impossible_counts() {
    let input = tv();
    let mut duplicate = input.clone();
    duplicate["seasons"][0]["episodes"]
        .as_array_mut()
        .unwrap()
        .push(input["seasons"][0]["episodes"][0].clone());
    assert!(normalize(duplicate, "details", &manifest()).is_err());
    for (field, value) in [
        ("episode_number", json!(0)),
        ("season_number", json!(1)),
        ("runtime", json!(-1)),
        ("runtime", json!(2.5)),
    ] {
        let mut invalid = input.clone();
        invalid["seasons"][0]["episodes"][0][field] = value;
        assert!(
            normalize(invalid, "details", &manifest()).is_err(),
            "{field}"
        );
    }
    let mut invalid = input.clone();
    invalid["number_of_episodes"] = json!(0);
    assert!(normalize(invalid, "details", &manifest()).is_err());
    let mut invalid = input;
    invalid["seasons"][0]["episode_count"] = json!(0);
    assert!(normalize(invalid, "details", &manifest()).is_err());
}

fn performer() -> Value {
    json!({
        "id":"p1","name":"Jane Doe","urls":["https://example.com/p/jane"],
        "image":"https://example.com/jane.jpg","gender":"Transgender Female",
        "aliases":["JD"],"birth_date":"1990-02-28","height":170
    })
}

#[test]
fn performer_models_inject_identity_normalize_gender_and_validate_fields() {
    let output =
        normalize_resource("performer", "search", json!([performer()]), &manifest()).unwrap();
    assert_eq!(output[0]["source"], "fixture");
    assert_eq!(output[0]["adult"], true);
    assert_eq!(output[0]["gender"], "transgender_female");
    assert_eq!(output[0]["height"], 170);
    assert_eq!(output[0]["disambiguation"], Value::Null);
    let output = normalize_resource("performer", "details", performer(), &manifest()).unwrap();
    assert_eq!(output["name"], "Jane Doe");
    assert_eq!(output["aliases"], json!(["JD"]));
    assert_eq!(output["warnings"], json!([]));
    assert_eq!(output["works"], json!([]));
    let mut with_works = performer();
    with_works["works"] = json!([{
        "id":"w1","title":"Work","media_type":"movie",
        "homepage":"https://example.com/w/1",
        "poster_path":"https://example.com/w1.jpg"
    }]);
    let output = normalize_resource("performer", "details", with_works, &manifest()).unwrap();
    assert_eq!(output["works"][0]["id"], "w1");
    assert_eq!(output["works"][0]["source"], "fixture");
    let mut bad_work = performer();
    bad_work["works"] = json!([{
        "id":"","title":"Work","media_type":"movie",
        "homepage":"https://example.com/w/1"
    }]);
    assert!(normalize_resource("performer", "details", bad_work, &manifest()).is_err());
    for (field, bad_value) in [
        ("name", json!("")),
        ("id", json!(1)),
        ("urls", json!(["not a url"])),
        ("image", json!("javascript:alert(1)")),
        ("gender", json!("alien")),
        ("birth_date", json!("1990-13-01")),
        ("height", json!(301)),
    ] {
        let mut input = performer();
        input[field] = bad_value;
        assert!(
            normalize_resource("performer", "search", json!([input]), &manifest()).is_err(),
            "{field}"
        );
    }
}

#[test]
fn gallery_and_image_models_preserve_relations_ratings_and_access_status() {
    let gallery = json!({
        "id":"g1","title":"Set","homepage":"https://example.com/g/1",
        "image":"https://example.com/g/1.jpg","date":"2024-05-01","rating":8.5,
        "studio":"Studio","tags":["Tag"],"performer_ids":["p1"],
        "performers":[{"id":"p1","name":"Jane Doe","image":null},{"name":"Unlinked"}]
    });
    let output = normalize_resource("gallery", "url", gallery, &manifest()).unwrap();
    assert_eq!(output["source"], "fixture");
    assert_eq!(output["adult"], true);
    assert_eq!(output["rating"], 8.5);
    assert_eq!(output["performer_ids"], json!(["p1"]));
    assert_eq!(output["performers"][0]["id"], "p1");
    assert_eq!(output["performers"][1]["name"], "Unlinked");
    let image = json!({
        "id":"i1","catalog_number":"IMG-1","title":"Shot",
        "image":"https://example.com/i/1.jpg","performer_ids":["p1"]
    });
    let output = normalize_resource("image", "details", image.clone(), &manifest()).unwrap();
    assert_eq!(output["catalog_number"], "IMG-1");
    assert_eq!(output["performers"], json!([]));
    assert!(normalize_resource("gallery", "search", json!([]), &manifest()).is_err());
    assert!(normalize_resource("image", "search", json!([]), &manifest()).is_err());
    for (resource, bad) in [
        ("gallery", json!({"id":"g1","performers":[{"image":null}]})),
        (
            "gallery",
            json!({"id":"g1","performers":[{"name":"ok","image":"javascript:alert(1)"}]}),
        ),
        ("image", json!({"id":"i1","catalog_number":"bad\ncode"})),
        ("image", json!({"id":"i1","rating":11})),
    ] {
        assert!(
            normalize_resource(resource, "details", bad, &manifest()).is_err(),
            "{resource}"
        );
    }
}

#[test]
fn catalog_numbers_and_production_companies_are_preserved_and_validated() {
    let mut input = movie();
    input["catalog_number"] = json!("TEST-001");
    input["production_companies"] = json!([{"id":null,"name":"Fixture Studio","logo_path":"https://images.example/logo.png","origin_country":"JP"}]);
    let output = normalize(input.clone(), "details", &manifest()).unwrap();
    assert_eq!(output["catalog_number"], "TEST-001");
    assert_eq!(output["production_companies"][0]["origin_country"], "JP");
    for invalid in [
        json!(""),
        json!("x".repeat(129)),
        json!("bad\ncode"),
        json!(123),
    ] {
        let mut value = input.clone();
        value["catalog_number"] = invalid;
        assert!(normalize(value, "details", &manifest()).is_err());
    }
    for (field, invalid) in [
        ("name", json!("")),
        ("id", json!(123)),
        ("logo_path", json!("javascript:alert(1)")),
        ("origin_country", json!("japan")),
    ] {
        let mut value = input.clone();
        value["production_companies"][0][field] = invalid;
        assert!(normalize(value, "details", &manifest()).is_err(), "{field}");
    }
}
