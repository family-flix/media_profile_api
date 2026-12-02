use super::*;
use axum::{
    body::{Body, to_bytes},
    http::Request,
};
use std::fs;
use tempfile::TempDir;
use tower::ServiceExt;

fn source(id: &str, version: &str, category: &str, search_body: &str) -> String {
    format!(
        r#"export const manifest={{id:{id:?},name:'Fixture',version:{version:?},category:{category:?},domains:['example.com']}};
        export const config_schema={{type:'object',properties:{{api_key:{{type:'string',writeOnly:true}}}}}};
        export async function search(ctx){{{search_body}}}
        export async function details(ctx){{return {{id:ctx.id,media_type:'movie',title:'Details',homepage:'https://example.com/'+ctx.id}}}}"#
    )
}
fn setup() -> (TempDir, Arc<AppState>, Router) {
    let directory = TempDir::new().unwrap();
    let state = Arc::new(
        AppState::new(
            directory.path().into(),
            Duration::from_secs(2),
            8,
            Some("test-token".into()),
            json!({}),
        )
        .unwrap(),
    );
    let router = router(state.clone());
    (directory, state, router)
}
async fn request(
    router: &Router,
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: Value,
) -> (StatusCode, Value) {
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    let response = router
        .clone()
        .oneshot(request.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}
const ITEM: &str =
    "return [{id:'1',media_type:'movie',title:ctx.keyword,homepage:'https://example.com/1'}]";

#[tokio::test]
async fn frontend_pages_and_allowlisted_assets_are_served_without_exposing_files() {
    let (_directory, _state, router) = setup();
    for path in [
        "/",
        "/profile",
        "/profile/",
        "/profile/home/index",
        "/frontend/index.html",
    ] {
        let response = router
            .clone()
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert!(
            response.headers()["content-type"]
                .to_str()
                .unwrap()
                .starts_with("text/html")
        );
        let body = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
        assert!(
            std::str::from_utf8(&body)
                .unwrap()
                .contains("data-n=\"search-form\"")
        );
    }
    for (path, content_type) in [
        ("/frontend/style.css", "text/css"),
        ("/frontend/model.mjs", "text/javascript"),
        ("/frontend/view.mjs", "text/javascript"),
    ] {
        let response = router
            .clone()
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert!(
            response.headers()["content-type"]
                .to_str()
                .unwrap()
                .starts_with(content_type)
        );
    }
    for path in [
        "/.env",
        "/frontend/.env",
        "/frontend/model.test.mjs",
        "/frontend/%2e%2e%2f.env",
    ] {
        let response = router
            .clone()
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
}

#[tokio::test]
async fn management_auth_hot_install_upgrade_delete_and_failed_upgrade() {
    let (_directory, _state, router) = setup();
    let one = source("fixture", "1.0", "video", ITEM);
    assert_eq!(
        request(
            &router,
            "PUT",
            "/scripts/fixture",
            None,
            json!({"source":one})
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        request(
            &router,
            "PUT",
            "/scripts/fixture",
            Some("test-token"),
            json!({"source":one})
        )
        .await
        .0,
        StatusCode::OK
    );
    let response = request(&router, "GET", "/search?keyword=hello", None, Value::Null).await;
    assert_eq!(response.0, StatusCode::OK);
    assert_eq!(response.1["data"]["sources"][0]["version"], "1.0");
    assert_eq!(response.1["data"]["results"][0]["source"], "fixture");
    assert_eq!(
        request(
            &router,
            "PUT",
            "/scripts/fixture",
            Some("test-token"),
            json!({"source":"invalid javascript"})
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    let unchanged = request(&router, "GET", "/search?keyword=hello", None, Value::Null).await;
    assert_eq!(unchanged.1["data"]["sources"][0]["version"], "1.0");
    let two = source(
        "fixture",
        "2.0",
        "video",
        "return [{id:'2',media_type:'movie',title:'New',homepage:'https://example.com/2'}]",
    );
    assert_eq!(
        request(
            &router,
            "PUT",
            "/scripts/fixture",
            Some("test-token"),
            json!({"source":two})
        )
        .await
        .0,
        StatusCode::OK
    );
    let response = request(&router, "GET", "/search?keyword=hello", None, Value::Null).await;
    assert_eq!(response.1["data"]["sources"][0]["version"], "2.0");
    assert_eq!(response.1["data"]["results"][0]["id"], "2");
    assert_eq!(
        request(
            &router,
            "GET",
            "/details?source=fixture&id=2",
            None,
            Value::Null
        )
        .await
        .1["data"]["id"],
        "2"
    );
    assert_eq!(
        request(
            &router,
            "DELETE",
            "/scripts/fixture",
            Some("test-token"),
            Value::Null
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        request(
            &router,
            "GET",
            "/details?source=fixture&id=2",
            None,
            Value::Null
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn changed_files_are_loaded_without_restart_and_bad_scripts_are_reported() {
    let (directory, _state, router) = setup();
    let path = directory.path().join("fixture.js");
    fs::write(&path, source("fixture", "1", "video", ITEM)).unwrap();
    assert_eq!(
        request(&router, "GET", "/scripts", None, Value::Null)
            .await
            .1["data"]["list"][0]["version"],
        "1"
    );
    fs::write(&path, source("fixture", "2", "video", ITEM)).unwrap();
    fs::write(directory.path().join("broken.js"), "bad javascript").unwrap();
    let response = request(&router, "GET", "/scripts", None, Value::Null)
        .await
        .1;
    assert_eq!(response["data"]["list"][0]["version"], "2");
    assert!(response["data"]["errors"]["broken"].is_string());
    fs::remove_file(path).unwrap();
    assert_eq!(
        request(&router, "GET", "/scripts", None, Value::Null)
            .await
            .1["data"]["list"],
        json!([])
    );
}

#[tokio::test]
async fn partial_failures_keep_other_results_and_all_failures_return_502() {
    let (_directory, state, router) = setup();
    state
        .registry
        .install("good", source("good", "1", "video", ITEM))
        .unwrap();
    state
        .registry
        .install(
            "bad",
            source(
                "bad",
                "1",
                "video",
                "throw new Error('upstream unavailable')",
            ),
        )
        .unwrap();
    let response = request(&router, "GET", "/search?keyword=hello", None, Value::Null).await;
    assert_eq!(response.0, StatusCode::OK);
    assert_eq!(response.1["data"]["results"].as_array().unwrap().len(), 1);
    assert!(
        response.1["data"]["sources"][0]["error"]
            .as_str()
            .unwrap()
            .contains("upstream unavailable")
    );
    let response = request(
        &router,
        "GET",
        "/search?keyword=hello&sources=bad",
        None,
        Value::Null,
    )
    .await;
    assert_eq!(response.0, StatusCode::BAD_GATEWAY);
    assert_eq!(response.1["data"]["results"], json!([]));
}

#[tokio::test]
async fn adult_sources_are_explicit_and_requests_are_validated() {
    let (_directory, state, router) = setup();
    state
        .registry
        .install("regular", source("regular", "1", "video", ITEM))
        .unwrap();
    state
        .registry
        .install("adult", source("adult", "1", "adult", ITEM))
        .unwrap();
    let response = request(&router, "GET", "/search?keyword=hello", None, Value::Null).await;
    assert_eq!(response.1["data"]["sources"].as_array().unwrap().len(), 1);
    assert_eq!(response.1["data"]["sources"][0]["source"], "regular");
    for uri in [
        "/search?keyword=hello&include_adult=true",
        "/search?keyword=hello&sources=regular,adult",
    ] {
        assert_eq!(
            request(&router, "GET", uri, None, Value::Null).await.1["data"]["sources"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
    }
    assert_eq!(
        request(
            &router,
            "GET",
            "/search?keyword=hello&sources=adult",
            None,
            Value::Null
        )
        .await
        .1["data"]["sources"][0]["source"],
        "adult"
    );
    for uri in [
        "/search?keyword=%20",
        "/search?keyword=hi&page=0",
        "/search?keyword=hi&source=unknown",
        "/search?keyword=hi&sources=../escape",
        "/details?source=regular&id=%20",
    ] {
        assert_eq!(
            request(&router, "GET", uri, None, Value::Null).await.0,
            StatusCode::BAD_REQUEST,
            "{uri}"
        );
    }
    let mismatched = source("other", "1", "video", ITEM);
    assert!(state.registry.install("regular", mismatched).is_err());
    assert!(
        state
            .registry
            .install("../escape", source("escape", "1", "video", ITEM))
            .is_err()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn search_runs_sources_concurrently() {
    let (_directory, state, router) = setup();
    // Shared host-free timestamps show that both JS execution intervals overlap.
    let body = "const started=Date.now(); while(Date.now()-started<150){}; return [{id:'1',media_type:'movie',title:'Timing',homepage:'https://example.com/1',overview:started+','+Date.now()}]";
    for id in ["first", "second"] {
        state
            .registry
            .install(id, source(id, "1", "video", body))
            .unwrap();
    }
    let response = request(&router, "GET", "/search?keyword=timing", None, Value::Null).await;
    assert_eq!(response.0, StatusCode::OK);
    let list = response.1["data"]["results"].as_array().unwrap();
    let intervals: Vec<(u64, u64)> = list
        .iter()
        .map(|row| {
            let values: Vec<u64> = row["overview"]
                .as_str()
                .unwrap()
                .split(',')
                .map(|v| v.parse().unwrap())
                .collect();
            (values[0], values[1])
        })
        .collect();
    assert!(intervals[0].0 < intervals[1].1);
    assert!(intervals[1].0 < intervals[0].1);
}

#[tokio::test]
async fn script_receives_scoped_credentials_and_adult_search_flag() {
    let directory = TempDir::new().unwrap();
    let state = Arc::new(
        AppState::new(
            directory.path().into(),
            Duration::from_secs(2),
            2,
            None,
            json!({"tmdb":{"api_key":"fixture-private-key"}}),
        )
        .unwrap(),
    );
    let body = "if(ctx.config.api_key!=='fixture-private-key') throw Error('configuration missing'); return [{id:'movie:1',media_type:'movie',title:'Fixture',homepage:'https://example.com/1',adult:ctx.include_adult}]";
    state
        .registry
        .install("tmdb", source("tmdb", "1", "video", body))
        .unwrap();
    let router = router(state);
    for (uri, adult) in [
        ("/search?keyword=test&sources=tmdb", false),
        ("/search?keyword=test&sources=tmdb&include_adult=true", true),
    ] {
        let response = request(&router, "GET", uri, None, Value::Null).await;
        assert_eq!(response.0, StatusCode::OK);
        assert_eq!(response.1["data"]["results"][0]["adult"], adult);
        assert!(!response.1.to_string().contains("fixture-private-key"));
    }
    let response = request(&router, "GET", "/scripts", None, Value::Null).await;
    assert!(!response.1.to_string().contains("fixture-private-key"));
}

#[tokio::test]
async fn script_schema_is_listed_and_invalid_schema_upgrade_keeps_old_version() {
    let (_directory, state, router) = setup();
    let valid = source("fixture", "1", "video", ITEM);
    state.registry.install("fixture", valid.clone()).unwrap();
    let response = request(&router, "GET", "/scripts", None, Value::Null).await;
    assert_eq!(
        response.1["data"]["list"][0]["config_schema"]["properties"]["api_key"]["writeOnly"],
        true
    );
    let invalid = valid.replace(
        "type:'string',writeOnly:true",
        "type:'unsupported',writeOnly:true",
    );
    assert_eq!(
        request(
            &router,
            "PUT",
            "/scripts/fixture",
            Some("test-token"),
            json!({"source":invalid})
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    let response = request(
        &router,
        "GET",
        "/search?keyword=test&sources=fixture",
        None,
        Value::Null,
    )
    .await;
    assert_eq!(response.0, StatusCode::OK);
    assert_eq!(response.1["data"]["sources"][0]["version"], "1");
}

#[test]
fn name_matching_handles_titles_unicode_punctuation_case_and_empty_normalization() {
    let keyword = normalize_name("三体");
    assert_eq!(name_match_key(" 三，体！", &keyword), (0, 0));
    assert!(name_match_key("三体前传", &keyword) < name_match_key("三体黑暗森林纪念版", &keyword));
    assert!(
        name_match_key("三体黑暗森林纪念版", &keyword) < name_match_key("解锁三体科技", &keyword)
    );
    assert!(name_match_key("解锁三体科技", &keyword) < name_match_key("无关作品", &keyword));
    assert_eq!(
        name_match_key("FIGHT-Club", &normalize_name("fight club")),
        (0, 0)
    );
    assert_eq!(name_match_key("任何标题", &normalize_name("?!")), (3, 0));
}

fn weighted_source(id: &str, items: Value, weight: i32) -> String {
    format!(
        "{}\nmanifest.weight={weight};",
        source(id, "1", "video", &format!("return {items}"))
    )
}

#[tokio::test]
async fn aggregate_search_sorts_by_name_then_weight_and_preserves_explicit_source_order() {
    let (_directory, state, router) = setup();
    let high = json!([
        {"id":"unrelated","media_type":"tv","name":"无关作品","homepage":"https://example.com/1"},
        {"id":"long_prefix","media_type":"tv","name":"三体黑暗森林纪念版","homepage":"https://example.com/2"},
        {"id":"high_exact","media_type":"movie","title":"三体","homepage":"https://example.com/3"},
        {"id":"contains","media_type":"movie","title":"解锁三体科技","homepage":"https://example.com/4"}
    ]);
    let low = json!([
        {"id":"low_exact_one","media_type":"tv","name":"三体","homepage":"https://example.com/5"},
        {"id":"low_exact_two","media_type":"movie","title":"三体","homepage":"https://example.com/6"},
        {"id":"short_prefix","media_type":"tv","name":"三体前传","homepage":"https://example.com/7"}
    ]);
    state
        .registry
        .install("a_high", weighted_source("a_high", high, 100))
        .unwrap();
    state
        .registry
        .install("z_low", weighted_source("z_low", low, 0))
        .unwrap();
    let response = request(
        &router,
        "GET",
        "/search?keyword=%E4%B8%89%E4%BD%93",
        None,
        Value::Null,
    )
    .await;
    assert_eq!(response.0, StatusCode::OK);
    let ids: Vec<_> = response.1["data"]["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        vec![
            "high_exact",
            "low_exact_one",
            "low_exact_two",
            "short_prefix",
            "long_prefix",
            "contains",
            "unrelated"
        ]
    );
    assert_eq!(response.1["data"]["sources"][0]["weight"], 100);
    assert_eq!(response.1["data"]["sources"][1]["weight"], 0);
    for parameter in ["sources", "source", "platform"] {
        let uri = format!("/search?keyword=%E4%B8%89%E4%BD%93&{parameter}=a_high,z_low");
        let response = request(&router, "GET", &uri, None, Value::Null).await;
        let ids: Vec<_> = response.1["data"]["results"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["id"].as_str().unwrap())
            .collect();
        assert_eq!(
            ids,
            vec![
                "unrelated",
                "long_prefix",
                "high_exact",
                "contains",
                "low_exact_one",
                "low_exact_two",
                "short_prefix"
            ]
        );
    }
}

#[tokio::test]
async fn weights_default_to_fifty_and_hot_updates_reorder_equal_matches() {
    let (_directory, state, router) = setup();
    let items =
        json!([{"id":"1","media_type":"movie","title":"Test","homepage":"https://example.com/1"}]);
    state
        .registry
        .install("a", weighted_source("a", items.clone(), 0))
        .unwrap();
    state
        .registry
        .install("b", source("b", "1", "video", &format!("return {items}")))
        .unwrap();
    let response = request(&router, "GET", "/search?keyword=Test", None, Value::Null).await;
    assert_eq!(response.1["data"]["results"][0]["source"], "b");
    assert_eq!(response.1["data"]["sources"][1]["weight"], 50);
    state
        .registry
        .install("a", weighted_source("a", items, 100))
        .unwrap();
    let response = request(&router, "GET", "/search?keyword=Test", None, Value::Null).await;
    assert_eq!(response.1["data"]["results"][0]["source"], "a");
    let invalid = format!(
        "{}\nmanifest.weight='high';",
        source("a", "2", "video", ITEM)
    );
    assert!(state.registry.install("a", invalid).is_err());
    let response = request(&router, "GET", "/scripts", None, Value::Null).await;
    assert_eq!(response.1["data"]["list"][0]["weight"], 100);
    assert_eq!(response.1["data"]["list"][1]["weight"], 50);
}
