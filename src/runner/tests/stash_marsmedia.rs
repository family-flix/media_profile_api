use super::*;
use std::collections::HashMap;

const BTAH_AREA: &str = "b1f1d230-6030-4efd-bcfb-f30650c7675c";
const BEAR_AREA: &str = "30e1a84e-91f7-436c-bb1b-d51a8bb521c6";

fn endpoint(url: &str) -> String {
    url.split("content/")
        .nth(1)
        .unwrap_or("")
        .split('?')
        .next()
        .unwrap_or("")
        .to_string()
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let digit = |byte: u8| (byte as char).to_digit(16);
            if let (Some(high), Some(low)) = (digit(bytes[index + 1]), digit(bytes[index + 2])) {
                out.push((high * 16 + low) as u8);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn params(url: &str) -> HashMap<String, String> {
    url.split_once('?')
        .map(|(_, query)| query)
        .unwrap_or("")
        .split('&')
        .filter(|pair| !pair.is_empty())
        .filter_map(|pair| pair.split_once('='))
        .map(|(key, value)| (percent_decode(key), percent_decode(value)))
        .collect()
}

struct Fixture {
    area: String,
    cdn: Value,
    pages: Vec<(String, Value)>,
    sets: Vec<(String, Value)>,
    models: Value,
}

fn server(fixture: Fixture) -> impl FnMut(&str, &FetchOptions) -> Result<Value> {
    move |url, options| {
        let operation = endpoint(url);
        let query = params(url);
        assert_eq!(
            options.headers.get("x-nats-natscode"),
            Some(&"MC4wLjAuMC4wLjAuMC4wLjA".to_string())
        );
        assert_eq!(
            options.headers.get("x-nats-entity-decode"),
            Some(&"1".to_string())
        );
        assert_eq!(
            options.headers.get("x-nats-cms-area-id"),
            query.get("cms_area_id")
        );

        let area = query.get("cms_area_id").cloned().unwrap_or_default();
        let value = if area != fixture.area {
            match operation.as_str() {
                "config" => json!({ "servers": {} }),
                _ => json!({}),
            }
        } else {
            match operation.as_str() {
                "config" => json!({ "servers": fixture.cdn.clone() }),
                "page" => {
                    let slug = query.get("slug").cloned().unwrap_or_default();
                    fixture
                        .pages
                        .iter()
                        .find(|(candidate, _)| *candidate == slug)
                        .map(|(_, page)| page.clone())
                        .unwrap_or_else(|| json!({}))
                }
                "sets" => {
                    let content_type = query.get("content_type").cloned().unwrap_or_default();
                    let sets = fixture
                        .sets
                        .iter()
                        .find(|(candidate, _)| *candidate == content_type)
                        .map(|(_, rows)| rows.clone())
                        .unwrap_or_else(|| json!([]));
                    json!({ "total_count": 1, "sets": sets })
                }
                "data-values" => json!({ "total_count": 1, "data_values": fixture.models.clone() }),
                _ => json!({}),
            }
        };
        Ok(response(value))
    }
}

fn cdn() -> Value {
    json!({ "srv1": { "settings": { "url": "https://cdn.example/" } } })
}

fn block_page() -> Value {
    json!({ "cms_page_id": "page-id", "blocks": [{ "cms_block_id": "BLOCK1" }] })
}

fn scene_set(id: &str, name: &str, slug: &str) -> Value {
    json!({
        "cms_set_id": id,
        "name": name,
        "description": "  Sample details.  ",
        "slug": slug,
        "added_nice": "2023-04-05T10:00:00+00:00",
        "preview_formatted": {
            "thumb": {
                "320-16x9": [{ "cms_content_server_id": "srv1", "fileuri": "/img/small.jpg", "signature": "s2" }],
                "640-16x9": [{ "cms_content_server_id": "srv1", "fileuri": "/img/cover.jpg", "signature": "sig" }]
            }
        },
        "data_types": [
            { "data_type": "Studio", "data_values": [{ "name": "Bareback That Hole" }] },
            { "data_type": "Category", "data_values": [{ "name": "Condom" }] },
            { "data_type": "Tags", "data_values": [{ "name": "Twink" }] },
            { "data_type": "Models", "data_values": [{ "name": "Jane Doe" }, { "name": "John Smith" }] }
        ]
    })
}

#[test]
fn marsmedia_scene_url_maps_id() {
    let fixture = Fixture {
        area: BTAH_AREA.to_string(),
        cdn: cdn(),
        pages: vec![("/videos".to_string(), block_page())],
        sets: vec![(
            "video".to_string(),
            json!([scene_set("12345", "Sample Scene Title", "sample-scene")]),
        )],
        models: json!([]),
    };

    let result = fixture_run(
        "stash_marsmedia",
        "media.url",
        json!({ "url": "https://barebackthathole.com/video/12345" }),
        server(fixture),
    )
    .unwrap();

    assert_eq!(result["source"], "stash_marsmedia");
    assert_eq!(result["adult"], true);
    assert_eq!(result["id"], "12345");
    assert_eq!(result["catalog_number"], "12345");
    assert_eq!(result["title"], "Sample Scene Title");
    assert_eq!(result["release_date"], "2023-04-05");
    assert_eq!(result["overview"], "Sample details.");
    assert_eq!(
        result["poster_path"],
        "https://cdn.example/img/cover.jpg?sig"
    );
    assert_eq!(
        result["homepage"],
        "https://tour.barebackthathole.com/video/sample-scene"
    );
    assert_eq!(
        result["production_companies"][0]["name"],
        "Bareback That Hole"
    );
    assert_eq!(result["production_companies"][1]["name"], "Mars Media");
    assert_eq!(result["genres"][0]["name"], "Condom");
    assert_eq!(result["genres"][1]["name"], "Twink");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
    assert_eq!(result["credits"]["cast"][1]["name"], "John Smith");
}

#[test]
fn marsmedia_scene_url_resolves_legacy_updates_link() {
    let fixture = Fixture {
        area: BEAR_AREA.to_string(),
        cdn: cdn(),
        pages: vec![("/videos".to_string(), block_page())],
        sets: vec![(
            "video".to_string(),
            json!([scene_set("777", "Hot Scene", "hot-scene")]),
        )],
        models: json!([]),
    };

    let result = fixture_run(
        "stash_marsmedia",
        "media.url",
        json!({ "url": "https://bearfilms.com/updates/bearfilms-Hot-Scene.html" }),
        server(fixture),
    )
    .unwrap();

    assert_eq!(result["title"], "Hot Scene");
    assert_eq!(
        result["homepage"],
        "https://tour.bearfilms.com/video/hot-scene"
    );
}

#[test]
fn marsmedia_search_maps_results() {
    let fixture = Fixture {
        area: BEAR_AREA.to_string(),
        cdn: cdn(),
        pages: vec![("/videos".to_string(), block_page())],
        sets: vec![(
            "video".to_string(),
            json!([scene_set("900", "Morning Cravings", "morning-cravings")]),
        )],
        models: json!([]),
    };

    let result = fixture_run(
        "stash_marsmedia",
        "media.search",
        json!({ "keyword": "Morning Cravings" }),
        server(fixture),
    )
    .unwrap();

    let scenes = result.as_array().unwrap();
    assert_eq!(scenes.len(), 1);
    assert_eq!(scenes[0]["title"], "Morning Cravings");
    assert_eq!(
        scenes[0]["homepage"],
        "https://tour.bearfilms.com/video/morning-cravings"
    );
}

#[test]
fn marsmedia_fragment_resolves_by_title() {
    let fixture = Fixture {
        area: BEAR_AREA.to_string(),
        cdn: cdn(),
        pages: vec![("/videos".to_string(), block_page())],
        sets: vec![(
            "video".to_string(),
            json!([scene_set("900", "Morning Cravings", "morning-cravings")]),
        )],
        models: json!([]),
    };

    let result = fixture_run(
        "stash_marsmedia",
        "media.fragment",
        json!({ "title": "Morning Cravings" }),
        server(fixture),
    )
    .unwrap();

    assert_eq!(result["title"], "Morning Cravings");
    assert_eq!(
        result["homepage"],
        "https://tour.bearfilms.com/video/morning-cravings"
    );
}

#[test]
fn marsmedia_fragment_no_match_errors() {
    let fixture = Fixture {
        area: BEAR_AREA.to_string(),
        cdn: cdn(),
        pages: vec![("/videos".to_string(), block_page())],
        sets: vec![(
            "video".to_string(),
            json!([scene_set("900", "Evening Delight", "evening-delight")]),
        )],
        models: json!([]),
    };

    let error = fixture_run(
        "stash_marsmedia",
        "media.fragment",
        json!({ "title": "Totally Different" }),
        server(fixture),
    )
    .unwrap_err();
    assert!(error.to_string().contains("未找到"), "{error}");
}

#[test]
fn marsmedia_gallery_url_maps_record() {
    let fixture = Fixture {
        area: BEAR_AREA.to_string(),
        cdn: cdn(),
        pages: vec![("/videos".to_string(), block_page())],
        sets: vec![(
            "image".to_string(),
            json!([{
                "cms_set_id": "G55",
                "name": "Sample Gallery",
                "description": "  Gallery details.  ",
                "slug": "sample-gallery",
                "added_nice": "2024-01-02",
                "preview_formatted": {
                    "thumb": {
                        "500-1x1": [{ "cms_content_server_id": "srv1", "fileuri": "/img/g.jpg", "signature": "g1" }]
                    }
                },
                "data_types": [
                    { "data_type": "Studio", "data_values": [{ "name": "Bear Films" }] },
                    { "data_type": "Category", "data_values": [{ "name": "Outdoor" }] },
                    { "data_type": "Models", "data_values": [{ "name": "Jane Doe" }] }
                ]
            }]),
        )],
        models: json!([]),
    };

    let result = fixture_run(
        "stash_marsmedia",
        "gallery.url",
        json!({ "url": "https://bearfilms.com/photo/sample-gallery" }),
        server(fixture),
    )
    .unwrap();

    assert_eq!(result["source"], "stash_marsmedia");
    assert_eq!(result["adult"], true);
    assert_eq!(result["id"], "G55");
    assert_eq!(result["title"], "Sample Gallery");
    assert_eq!(
        result["homepage"],
        "https://tour.bearfilms.com/photo/sample-gallery"
    );
    assert_eq!(result["overview"], "Gallery details.");
    assert_eq!(result["image"], "https://cdn.example/img/g.jpg?g1");
    assert_eq!(result["date"], "2024-01-02");
    assert_eq!(result["studio"], "Bear Films");
    assert_eq!(result["tags"][0], "Outdoor");
    assert_eq!(result["performers"][0]["name"], "Jane Doe");
}

#[test]
fn marsmedia_performer_url_maps_record() {
    let fixture = Fixture {
        area: BTAH_AREA.to_string(),
        cdn: cdn(),
        pages: vec![("/models".to_string(), block_page())],
        sets: vec![],
        models: json!([{
            "name": "Jane Doe",
            "slug": "jane-doe",
            "data_detail_values": {
                "preview": {
                    "11": { "320-1x1": [{ "cms_content_server_id": "srv1", "fileuri": "/m/jane.jpg", "signature": "msig" }] }
                }
            }
        }]),
    };

    let result = fixture_run(
        "stash_marsmedia",
        "performer.url",
        json!({ "url": "https://barebackthathole.com/model/jane-doe" }),
        server(fixture),
    )
    .unwrap();

    assert_eq!(result["source"], "stash_marsmedia");
    assert_eq!(result["name"], "Jane Doe");
    assert_eq!(
        result["urls"][0],
        "https://tour.barebackthathole.com/model/jane-doe"
    );
    assert_eq!(result["image"], "https://cdn.example/m/jane.jpg?msig");
}

#[test]
fn marsmedia_performer_search_maps_results() {
    let fixture = Fixture {
        area: BTAH_AREA.to_string(),
        cdn: cdn(),
        pages: vec![("/models".to_string(), block_page())],
        sets: vec![],
        models: json!([{ "name": "Jane Doe", "slug": "jane-doe" }]),
    };

    let result = fixture_run(
        "stash_marsmedia",
        "performer.search",
        json!({ "keyword": "Jane Doe" }),
        server(fixture),
    )
    .unwrap();

    let performers = result.as_array().unwrap();
    assert_eq!(performers.len(), 1);
    assert_eq!(performers[0]["name"], "Jane Doe");
    assert_eq!(
        performers[0]["urls"][0],
        "https://tour.barebackthathole.com/model/jane-doe"
    );
}

#[test]
fn marsmedia_rejects_foreign_host() {
    let error = fixture_run(
        "stash_marsmedia",
        "media.url",
        json!({ "url": "https://example.com/video/x" }),
        |_, _| panic!("must not fetch"),
    )
    .unwrap_err();
    assert!(error.to_string().contains("站点"), "{error}");
}
