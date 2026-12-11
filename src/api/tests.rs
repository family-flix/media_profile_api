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
async fn api_search_and_details_aliases_share_existing_handlers() {
    let (_directory, state, app) = setup();
    state
        .registry
        .install("fixture", source("fixture", "1", "video", ITEM))
        .unwrap();
    let search = request(
        &app,
        "GET",
        "/search?keyword=Alias&sources=fixture",
        None,
        Value::Null,
    )
    .await;
    assert_eq!(search.0, StatusCode::OK);
    for prefix in ["/api", "/api/v1"] {
        let alias = request(
            &app,
            "GET",
            &format!("{prefix}/search?q=Alias&platform=fixture"),
            None,
            Value::Null,
        )
        .await;
        assert_eq!(alias.0, StatusCode::OK);
        assert_eq!(alias.1["data"]["results"], search.1["data"]["results"]);
        assert_eq!(alias.1["data"]["results"][0]["title"], "Alias");
        let invalid = request(
            &app,
            "GET",
            &format!("{prefix}/search?keyword="),
            None,
            Value::Null,
        )
        .await;
        assert_eq!(invalid.0, StatusCode::BAD_REQUEST);
    }
    let details = request(
        &app,
        "GET",
        "/details?source=fixture&id=1",
        None,
        Value::Null,
    )
    .await;
    assert_eq!(details.0, StatusCode::OK);
    for prefix in ["/api", "/api/v1"] {
        let alias = request(
            &app,
            "GET",
            &format!("{prefix}/details?platform=fixture&id=1"),
            None,
            Value::Null,
        )
        .await;
        assert_eq!(alias, details);
    }
}

#[tokio::test]
async fn openapi_documents_and_local_swagger_assets_are_public_and_allowlisted() {
    let (_directory, _state, app) = setup();
    let (_, contract) = request(&app, "GET", "/openapi.json", None, Value::Null).await;
    assert_eq!(contract["openapi"], "3.0.3");
    assert_eq!(contract["servers"][0]["url"], "/");
    assert_eq!(contract["paths"]["/search"]["get"]["security"], json!([]));
    assert_eq!(
        contract["paths"]["/scripts/{id}"]["put"]["security"],
        json!([{"AdminBearer":[]}])
    );
    for (path, content_type) in [
        ("/openapi.json", "application/json"),
        ("/openapi.yaml", "application/yaml"),
        ("/docs/", "text/html"),
        ("/docs/swagger-init.js", "text/javascript"),
        ("/docs/vendor/swagger-ui.css", "text/css"),
        ("/docs/vendor/swagger-ui-bundle.js", "text/javascript"),
        ("/docs/vendor/LICENSE", "text/plain"),
        ("/docs/vendor/NOTICE", "text/plain"),
        (
            "/docs/vendor/swagger-ui-bundle.js.LICENSE.txt",
            "text/plain",
        ),
    ] {
        let response = app
            .clone()
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK, "{path}");
        assert!(
            response.headers()["content-type"]
                .to_str()
                .unwrap()
                .starts_with(content_type),
            "{path}"
        );
        assert_eq!(response.headers()["cache-control"], "no-cache");
    }
    let response = app
        .clone()
        .oneshot(Request::get("/docs").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::PERMANENT_REDIRECT);
    assert_eq!(response.headers()["location"], "/docs/");
    for path in [
        "/docs/.env",
        "/docs/vendor/README.md",
        "/docs/%2e%2e/.env",
        "/docs/openapi.json",
    ] {
        assert_eq!(
            app.clone()
                .oneshot(Request::get(path).body(Body::empty()).unwrap())
                .await
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND,
            "{path}"
        );
    }
}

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
async fn search_forwards_language_with_en_us_default() {
    let (_directory, state, router) = setup();
    let body = "return [{id:'movie:1',media_type:'movie',title:String(ctx.language),homepage:'https://example.com/1'}]";
    state
        .registry
        .install("fixture", source("fixture", "1", "video", body))
        .unwrap();
    for (query, expected) in [("language=ja-JP", "ja-JP"), ("lang=ja", "ja")] {
        let response = request(
            &router,
            "GET",
            &format!("/search?keyword=test&sources=fixture&{query}"),
            None,
            Value::Null,
        )
        .await;
        assert_eq!(response.0, StatusCode::OK);
        assert_eq!(response.1["data"]["results"][0]["title"], expected);
    }
    let response = request(
        &router,
        "GET",
        "/search?keyword=test&sources=fixture",
        None,
        Value::Null,
    )
    .await;
    assert_eq!(response.1["data"]["results"][0]["title"], "en-US");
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

fn custom_source(id: &str, extra: &str, body: &str) -> String {
    format!(
        "export const manifest={{id:{id:?},name:'Fixture',version:'1',category:'video',domains:['example.com']{extra}}}; {body}"
    )
}

fn setup_with_budget(budget: usize) -> (TempDir, Arc<AppState>, Router) {
    let directory = TempDir::new().unwrap();
    let state = Arc::new(
        AppState::new(
            directory.path().into(),
            Duration::from_secs(2),
            8,
            Some("test-token".into()),
            json!({}),
        )
        .unwrap()
        .with_source_budget(budget),
    );
    let router = router(state.clone());
    (directory, state, router)
}

fn setup_with_browser(
    settings: crate::browser::BrowserSettings,
) -> (TempDir, Arc<AppState>, Router) {
    let directory = TempDir::new().unwrap();
    let state = Arc::new(
        AppState::new(
            directory.path().into(),
            Duration::from_secs(2),
            8,
            Some("test-token".into()),
            json!({}),
        )
        .unwrap()
        .with_browser(Some(Arc::new(settings))),
    );
    let router = router(state.clone());
    (directory, state, router)
}

/// One-shot HTTP server that answers the first request with `body` and returns
/// the request it received, so tests can assert the sandbrowser restart call.
fn spawn_json_server(body: &'static str) -> (String, std::thread::JoinHandle<String>) {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let response = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    let handle = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = String::new();
        let mut buffer = [0u8; 1024];
        loop {
            let read = stream.read(&mut buffer).unwrap();
            if read == 0 {
                break;
            }
            request.push_str(&String::from_utf8_lossy(&buffer[..read]));
            if request.contains("\r\n\r\n") {
                break;
            }
        }
        stream.write_all(response.as_bytes()).unwrap();
        request
    });
    (format!("http://{addr}"), handle)
}

#[tokio::test]
async fn url_only_sources_reject_search_and_resolve_declared_hosts() {
    let (_directory, state, router) = setup();
    state
        .registry
        .install("regular", source("regular", "1", "video", ITEM))
        .unwrap();
    state
        .registry
        .install(
            "urlonly",
            custom_source(
                "urlonly",
                ",capabilities:{media:['url']}",
                "export async function url(ctx){return {id:ctx.url,media_type:'movie',title:'Url only',homepage:ctx.url}}",
            ),
        )
        .unwrap();
    // The aggregate search must not invoke a source that cannot search.
    let response = request(&router, "GET", "/search?keyword=hello", None, Value::Null).await;
    assert_eq!(response.0, StatusCode::OK);
    assert_eq!(response.1["data"]["sources"].as_array().unwrap().len(), 1);
    assert_eq!(response.1["data"]["sources"][0]["source"], "regular");
    for uri in [
        "/search?keyword=hello&sources=urlonly",
        "/details?source=urlonly&id=1",
    ] {
        let response = request(&router, "GET", uri, None, Value::Null).await;
        assert_eq!(response.0, StatusCode::BAD_REQUEST, "{uri}");
        assert!(
            response.1["msg"]
                .as_str()
                .unwrap()
                .contains("does not support")
        );
    }
    let response = request(
        &router,
        "GET",
        "/details/url?source=urlonly&url=https%3A%2F%2Fexample.com%2Fv%2F1",
        None,
        Value::Null,
    )
    .await;
    assert_eq!(response.0, StatusCode::OK);
    assert_eq!(response.1["data"]["title"], "Url only");
    for uri in [
        "/details/url?source=urlonly&url=https%3A%2F%2Fevil.test%2Fv%2F1",
        "/details/url?source=urlonly&url=http%3A%2F%2Fexample.com%2Fv%2F1",
        "/details/url?source=regular&url=https%3A%2F%2Fexample.com%2Fv%2F1",
    ] {
        assert_eq!(
            request(&router, "GET", uri, None, Value::Null).await.0,
            StatusCode::BAD_REQUEST,
            "{uri}"
        );
    }
}

#[tokio::test]
async fn fragment_sources_receive_structured_input_and_require_a_capability() {
    let (_directory, state, router) = setup();
    state
        .registry
        .install(
            "frag",
            custom_source(
                "frag",
                ",capabilities:{media:['fragment']}",
                "export async function fragment(ctx){const key=String(ctx.catalog_number||ctx.title);return {id:key,media_type:'movie',title:ctx.title||'Fragment',homepage:'https://example.com/f/'+encodeURIComponent(key)}}",
            ),
        )
        .unwrap();
    state
        .registry
        .install("regular", source("regular", "1", "video", ITEM))
        .unwrap();
    let response = request(
        &router,
        "POST",
        "/fragment",
        None,
        json!({"source":"frag","catalog_number":"ABP-1"}),
    )
    .await;
    assert_eq!(response.0, StatusCode::OK);
    assert_eq!(response.1["data"]["id"], "ABP-1");
    assert_eq!(response.1["data"]["title"], "Fragment");
    for body in [
        json!({"source":"frag"}),
        json!({"source":"regular","title":"Title"}),
        json!({"source":"frag","title":"  "}),
    ] {
        let response = request(&router, "POST", "/fragment", None, body).await;
        assert_eq!(response.0, StatusCode::BAD_REQUEST);
    }
}

#[tokio::test]
async fn default_disabled_sources_stay_out_of_aggregate_search_but_remain_explicit() {
    let (_directory, state, router) = setup();
    state
        .registry
        .install("regular", source("regular", "1", "video", ITEM))
        .unwrap();
    state
        .registry
        .install(
            "new",
            custom_source("new", ",default_enabled:false", &format!("export async function search(ctx){{{ITEM}}} export async function details(ctx){{return {{id:ctx.id,media_type:'movie',title:'D',homepage:'https://example.com/1'}}}}")),
        )
        .unwrap();
    let response = request(&router, "GET", "/search?keyword=hello", None, Value::Null).await;
    assert_eq!(response.1["data"]["sources"].as_array().unwrap().len(), 1);
    assert_eq!(response.1["data"]["sources"][0]["source"], "regular");
    let response = request(
        &router,
        "GET",
        "/search?keyword=hello&sources=new",
        None,
        Value::Null,
    )
    .await;
    assert_eq!(response.0, StatusCode::OK);
    assert_eq!(response.1["data"]["sources"][0]["source"], "new");
}

#[tokio::test]
async fn aggregate_source_budget_requires_an_explicit_selection() {
    let (_directory, state, router) = setup_with_budget(1);
    for id in ["one", "two"] {
        state
            .registry
            .install(id, source(id, "1", "video", ITEM))
            .unwrap();
    }
    let response = request(&router, "GET", "/search?keyword=hello", None, Value::Null).await;
    assert_eq!(response.0, StatusCode::SERVICE_UNAVAILABLE);
    assert!(
        response.1["msg"]
            .as_str()
            .unwrap()
            .contains("SEARCH_MAX_SOURCES")
    );
    let response = request(
        &router,
        "GET",
        "/search?keyword=hello&sources=one,two",
        None,
        Value::Null,
    )
    .await;
    assert_eq!(response.0, StatusCode::OK);
    assert_eq!(response.1["data"]["sources"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn capability_declarations_are_validated_and_legacy_sources_expose_defaults() {
    let (_directory, state, router) = setup();
    state
        .registry
        .install("regular", source("regular", "1", "video", ITEM))
        .unwrap();
    let response = request(&router, "GET", "/scripts", None, Value::Null).await;
    let manifest = &response.1["data"]["list"][0];
    assert_eq!(manifest["default_enabled"], true);
    assert_eq!(
        manifest["capabilities"]["media"],
        json!(["search", "details"])
    );
    for extra in [
        ",capabilities:{media:['search','unknown']}",
        ",capabilities:{bogus:['search']}",
        ",capabilities:{media:['search','search']}",
        ",capabilities:{}",
    ] {
        let id = format!("bad{}", extra.len());
        let script = custom_source(
            &id,
            extra,
            "export function search(){return []} export function details(){} export function url(){} export function fragment(){}",
        );
        assert!(state.registry.install(&id, script).is_err(), "{extra}");
    }
}

#[tokio::test]
async fn browser_admin_routes_require_a_token_and_a_configured_browser() {
    let (_directory, _state, router) = setup();
    for uri in [
        "/admin/browser",
        "/api/v1/admin/browser",
        "/admin/browser/restart",
        "/api/v1/admin/browser/restart",
    ] {
        let method = if uri.ends_with("restart") {
            "POST"
        } else {
            "GET"
        };
        let response = request(&router, method, uri, None, Value::Null).await;
        assert_eq!(response.0, StatusCode::UNAUTHORIZED, "{uri}");
        let response = request(&router, method, uri, Some("test-token"), Value::Null).await;
        assert_eq!(response.0, StatusCode::SERVICE_UNAVAILABLE, "{uri}");
        assert!(
            response.1["msg"].as_str().unwrap().contains("CDP_URL"),
            "{uri}"
        );
    }
}

#[tokio::test]
async fn browser_restart_rejects_direct_backends_and_calls_sandbrowser() {
    let direct = crate::browser::BrowserSettings::settings(
        None,
        Some("ws://127.0.0.1:9/devtools/browser/x"),
        None,
        Duration::from_secs(2),
    )
    .unwrap()
    .unwrap();
    let (directory, _state, router) = setup_with_browser(direct);
    let response = request(
        &router,
        "POST",
        "/admin/browser/restart",
        Some("test-token"),
        Value::Null,
    )
    .await;
    assert_eq!(response.0, StatusCode::BAD_REQUEST);
    assert!(response.1["msg"].as_str().unwrap().contains("sandbrowser"));
    drop(directory);

    let (base, handle) = spawn_json_server(r#"{"code":0,"data":{"restarted":true}}"#);
    let sandbrowser = crate::browser::BrowserSettings::settings(
        Some((base.as_str(), "secret", "sb_test")),
        None,
        None,
        Duration::from_secs(2),
    )
    .unwrap()
    .unwrap();
    let (_directory, _state, router) = setup_with_browser(sandbrowser);
    let response = request(
        &router,
        "POST",
        "/admin/browser/restart",
        Some("test-token"),
        Value::Null,
    )
    .await;
    assert_eq!(response.0, StatusCode::OK);
    assert_eq!(
        response.1["data"],
        json!({"code":0,"data":{"restarted":true}})
    );
    let received = handle.join().unwrap();
    assert!(
        received.starts_with("POST /sandbox/sb_test/browser/restart"),
        "{received}"
    );
    assert!(received.contains("Bearer secret"), "{received}");
}

#[tokio::test]
async fn outer_browser_reaches_scripts_independently_of_direct_cdp() {
    let (base, handle) = spawn_json_server(
        r#"{"code":0,"data":{"url":"https://example.com/","title":"Sandbox page","content":"<h1>Sandbox page</h1>"}}"#,
    );
    let directory = TempDir::new().unwrap();
    let direct = crate::browser::BrowserSettings::settings(
        None,
        Some("ws://127.0.0.1:9/devtools/browser/unused"),
        None,
        Duration::from_secs(2),
    )
    .unwrap()
    .unwrap();
    let state = Arc::new(
        AppState::new(
            directory.path().into(),
            Duration::from_secs(2),
            8,
            None,
            json!({}),
        )
        .unwrap()
        .with_browser(Some(Arc::new(direct)))
        .with_outer_browser(Some(Arc::new(
            crate::outer_browser::OuterBrowser::new(&base, "secret", "sb_test").unwrap(),
        ))),
    );
    let script = source(
        "fixture",
        "1",
        "video",
        "const page=new OuterBrowser().content(); return [{id:'1',media_type:'movie',title:page.title,homepage:page.url}]",
    );
    state
        .registry
        .install(
            "fixture",
            format!("import {{ OuterBrowser }} from '@media/core';\n{script}"),
        )
        .unwrap();
    let response = request(
        &router(state),
        "GET",
        "/search?keyword=test&sources=fixture",
        None,
        Value::Null,
    )
    .await;
    assert_eq!(response.0, StatusCode::OK, "{}", response.1);
    assert_eq!(response.1["data"]["results"][0]["title"], "Sandbox page");
    let received = handle.join().unwrap();
    assert!(received.starts_with("POST /sandbox/sb_test/browser/content"));
    assert!(received.contains("Bearer secret"));
}

#[tokio::test]
async fn non_media_resources_route_to_their_own_models_and_capabilities() {
    let (_directory, state, router) = setup();
    let script = r#"export const manifest={id:'actor',name:'Actor',version:'1',category:'adult',domains:['example.com'],capabilities:{media:['search','details'],performer:['search','details','url','fragment'],gallery:['details','url','fragment'],image:['details','url','fragment']}};
    export function search(ctx){return [{id:'m1',media_type:'movie',title:'Media',homepage:'https://example.com/m/1'}]}
    export function details(ctx){return {id:ctx.id,media_type:'movie',title:'Media',homepage:'https://example.com/m/1'}}
    export function performer_search(ctx){return [{id:'p1',name:ctx.keyword,urls:['https://example.com/p/1']}]}
    export function performer_details(ctx){return {id:ctx.id,name:'Performer',urls:['https://example.com/p/'+ctx.id]}}
    export function performer_url(ctx){return {id:'p2',name:'Url Performer',urls:[ctx.url]}}
    export function performer_fragment(ctx){return {id:'p3',name:'Fragment Performer'}}
    export function gallery_details(ctx){return {id:ctx.id,title:'Gallery',homepage:'https://example.com/g/'+ctx.id}}
    export function gallery_url(ctx){return {id:'g2',title:'Gallery Url',homepage:ctx.url}}
    export function gallery_fragment(ctx){return {id:'g3',title:'Gallery Fragment'}}
    export function image_details(ctx){return {id:ctx.id,title:'Image',homepage:'https://example.com/i/'+ctx.id,catalog_number:'IMG-'+ctx.id}}
    export function image_url(ctx){return {id:'i2',title:'Image Url',homepage:ctx.url}}
    export function image_fragment(ctx){return {id:'i3',title:'Image Fragment'}}"#;
    state.registry.install("actor", script.to_string()).unwrap();
    state
        .registry
        .install("mediaonly", source("mediaonly", "1", "video", ITEM))
        .unwrap();

    // The actor source is adult, so it only joins the aggregate when requested.
    let response = request(&router, "GET", "/search?keyword=hello", None, Value::Null).await;
    assert_eq!(response.0, StatusCode::OK);
    let sources: Vec<_> = response.1["data"]["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|source| source["source"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(sources, vec!["mediaonly"]);
    assert_eq!(response.1["data"]["results"][0]["media_type"], "movie");
    let response = request(
        &router,
        "GET",
        "/search?keyword=hello&include_adult=true",
        None,
        Value::Null,
    )
    .await;
    assert_eq!(response.1["data"]["sources"].as_array().unwrap().len(), 2);

    let response = request(
        &router,
        "GET",
        "/performer/search?keyword=Jane&include_adult=true",
        None,
        Value::Null,
    )
    .await;
    assert_eq!(response.0, StatusCode::OK);
    assert_eq!(response.1["data"]["results"][0]["name"], "Jane");
    assert_eq!(response.1["data"]["results"][0]["source"], "actor");
    assert_eq!(response.1["data"]["results"][0]["adult"], true);
    assert_eq!(response.1["data"]["sources"].as_array().unwrap().len(), 1);

    let response = request(
        &router,
        "GET",
        "/performer/details?source=actor&id=p1",
        None,
        Value::Null,
    )
    .await;
    assert_eq!(response.1["data"]["name"], "Performer");
    let response = request(
        &router,
        "GET",
        "/performer/details/url?source=actor&url=https%3A%2F%2Fexample.com%2Fp%2F9",
        None,
        Value::Null,
    )
    .await;
    assert_eq!(response.1["data"]["name"], "Url Performer");
    let response = request(
        &router,
        "POST",
        "/performer/fragment",
        None,
        json!({"source":"actor","catalog_number":"X-1"}),
    )
    .await;
    assert_eq!(response.1["data"]["id"], "p3");

    let response = request(
        &router,
        "GET",
        "/gallery/details?source=actor&id=g1",
        None,
        Value::Null,
    )
    .await;
    assert_eq!(response.1["data"]["title"], "Gallery");
    assert_eq!(response.1["data"]["performers"], json!([]));
    let response = request(
        &router,
        "GET",
        "/gallery/details/url?source=actor&url=https%3A%2F%2Fexample.com%2Fg%2F9",
        None,
        Value::Null,
    )
    .await;
    assert_eq!(response.1["data"]["title"], "Gallery Url");
    let response = request(
        &router,
        "POST",
        "/gallery/fragment",
        None,
        json!({"source":"actor","title":"Set"}),
    )
    .await;
    assert_eq!(response.1["data"]["id"], "g3");

    let response = request(
        &router,
        "GET",
        "/image/details?source=actor&id=i1",
        None,
        Value::Null,
    )
    .await;
    assert_eq!(response.1["data"]["catalog_number"], "IMG-i1");
    let response = request(
        &router,
        "GET",
        "/image/details/url?source=actor&url=https%3A%2F%2Fexample.com%2Fi%2F9",
        None,
        Value::Null,
    )
    .await;
    assert_eq!(response.1["data"]["title"], "Image Url");
    let response = request(
        &router,
        "POST",
        "/image/fragment",
        None,
        json!({"source":"actor","catalog_number":"I-1"}),
    )
    .await;
    assert_eq!(response.1["data"]["id"], "i3");

    for uri in [
        "/performer/search?keyword=x&sources=mediaonly",
        "/performer/details?source=mediaonly&id=1",
    ] {
        let response = request(&router, "GET", uri, None, Value::Null).await;
        assert_eq!(response.0, StatusCode::BAD_REQUEST, "{uri}");
        assert!(
            response.1["msg"]
                .as_str()
                .unwrap()
                .contains("does not support")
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

fn clearance_state(store: Arc<crate::clearance::ClearanceStore>) -> (TempDir, Arc<AppState>) {
    let directory = TempDir::new().unwrap();
    let state = Arc::new(
        AppState::new(
            directory.path().into(),
            Duration::from_secs(2),
            8,
            None,
            json!({}),
        )
        .unwrap()
        .with_clearance(Some(store)),
    );
    state
        .registry
        .install("fixture", source("fixture", "1", "video", ITEM))
        .unwrap();
    (directory, state)
}

#[tokio::test]
async fn solve_clearance_target_rejects_bad_input_before_network() {
    // Point the store at an unreachable endpoint: every rejected call must return
    // before any network attempt, so a timeout here would fail the test.
    let store = Arc::new(
        crate::clearance::ClearanceStore::new("http://127.0.0.1:1", "", "sb_test").unwrap(),
    );
    let (_directory, state) = clearance_state(store);

    let (status, _) = solve_clearance_target(&state, "missing", "https://example.com/")
        .await
        .unwrap_err();
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _) = solve_clearance_target(&state, "fixture", "http://example.com/")
        .await
        .unwrap_err();
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = solve_clearance_target(&state, "fixture", "https://evil.test/")
        .await
        .unwrap_err();
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn warm_spawn_solves_targets_and_caches_credentials() {
    let (base, handle) = spawn_json_server(
        r#"{"code":0,"data":{"user_agent":"Warm/1.0","cookies":[{"name":"cf_clearance","value":"token","domain":"example.com","path":"/","expires":0.0}],"status":200}}"#,
    );
    let store = Arc::new(crate::clearance::ClearanceStore::new(&base, "", "sb_test").unwrap());
    let (_directory, state) = clearance_state(store.clone());
    crate::warm::spawn(
        state.clone(),
        Duration::from_secs(60),
        vec![crate::warm::WarmTarget {
            source: "fixture".into(),
            url: "https://example.com/".into(),
        }],
    );
    let url = reqwest::Url::parse("https://example.com/").unwrap();
    let mut warmed = false;
    for _ in 0..200 {
        if let Some((header, user_agent)) = store.headers_for(&url) {
            assert_eq!(header, "cf_clearance=token");
            assert_eq!(user_agent, "Warm/1.0");
            warmed = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(warmed, "clearance credentials were not cached");
    let received = handle.join().unwrap();
    assert!(
        received.starts_with("POST /sandbox/sb_test/browser/solve"),
        "{received}"
    );
}
