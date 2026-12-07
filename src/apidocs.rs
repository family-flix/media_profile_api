//! Embedded OpenAPI contract and locally served Swagger UI assets.
use axum::{
    Router,
    extract::Path,
    http::StatusCode,
    response::{IntoResponse, Redirect, Response},
    routing::get,
};

const OPENAPI_JSON: &str = include_str!("../docs/openapi.json");
const OPENAPI_YAML: &str = include_str!("../docs/openapi.yaml");

pub fn router<S: Clone + Send + Sync + 'static>() -> Router<S> {
    Router::new()
        .route(
            "/openapi.json",
            get(|| async { document("application/json; charset=utf-8", OPENAPI_JSON) }),
        )
        .route(
            "/openapi.yaml",
            get(|| async { document("application/yaml; charset=utf-8", OPENAPI_YAML) }),
        )
        .route("/docs", get(|| async { Redirect::permanent("/docs/") }))
        .route(
            "/docs/",
            get(|| async {
                document(
                    "text/html; charset=utf-8",
                    include_str!("../docs/swagger/index.html"),
                )
            }),
        )
        .route("/docs/{*asset}", get(asset))
}

fn document(content_type: &'static str, content: &'static str) -> Response {
    (
        [
            ("content-type", content_type),
            ("cache-control", "no-cache"),
        ],
        content,
    )
        .into_response()
}

async fn asset(Path(asset): Path<String>) -> Response {
    let (content_type, content) = match asset.as_str() {
        "swagger-init.js" => (
            "text/javascript; charset=utf-8",
            include_str!("../docs/swagger/swagger-init.js"),
        ),
        "vendor/swagger-ui.css" => (
            "text/css; charset=utf-8",
            include_str!("../docs/swagger/vendor/swagger-ui.css"),
        ),
        "vendor/swagger-ui-bundle.js" => (
            "text/javascript; charset=utf-8",
            include_str!("../docs/swagger/vendor/swagger-ui-bundle.js"),
        ),
        "vendor/LICENSE" => (
            "text/plain; charset=utf-8",
            include_str!("../docs/swagger/vendor/LICENSE"),
        ),
        "vendor/NOTICE" => (
            "text/plain; charset=utf-8",
            include_str!("../docs/swagger/vendor/NOTICE"),
        ),
        "vendor/swagger-ui-bundle.js.LICENSE.txt" => (
            "text/plain; charset=utf-8",
            include_str!("../docs/swagger/vendor/swagger-ui-bundle.js.LICENSE.txt"),
        ),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    document(content_type, content)
}
