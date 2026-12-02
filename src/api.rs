use crate::{
    registry::{Registry, Script, valid_id},
    runner,
};
use anyhow::Result;
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::get,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{sync::Semaphore, task::JoinSet};

pub struct AppState {
    pub registry: Registry,
    timeout: Duration,
    slots: Arc<Semaphore>,
    admin_token: Option<String>,
    config: Value,
}

impl AppState {
    pub fn new(
        directory: PathBuf,
        timeout: Duration,
        concurrency: usize,
        admin_token: Option<String>,
        config: Value,
    ) -> Result<Self> {
        Ok(Self {
            registry: Registry::new(directory)?,
            timeout,
            slots: Arc::new(Semaphore::new(concurrency)),
            admin_token,
            config,
        })
    }
}

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(frontend_page))
        .route("/profile", get(frontend_page))
        .route("/profile/", get(frontend_page))
        .route("/profile/home/index", get(frontend_page))
        .route("/frontend/index.html", get(frontend_page))
        .route("/frontend/{asset}", get(frontend_asset))
        .route("/health", get(health))
        .route("/api/ping", get(health))
        .route("/search", get(search))
        .route("/api/v1/search", get(search))
        .route("/details", get(details))
        .route("/api/v1/details", get(details))
        .route("/scripts", get(list_scripts))
        .route(
            "/scripts/{id}",
            axum::routing::put(install_script).delete(remove_script),
        )
        .layer(DefaultBodyLimit::max(1024 * 1024))
        .with_state(state)
}

async fn frontend_page() -> Html<&'static str> {
    Html(include_str!("../frontend/index.html"))
}

async fn frontend_asset(Path(asset): Path<String>) -> Response {
    let (content_type, content) = match asset.as_str() {
        "style.css" => (
            "text/css; charset=utf-8",
            include_str!("../frontend/style.css"),
        ),
        "view.mjs" => (
            "text/javascript; charset=utf-8",
            include_str!("../frontend/view.mjs"),
        ),
        "model.mjs" => (
            "text/javascript; charset=utf-8",
            include_str!("../frontend/model.mjs"),
        ),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    (
        [
            ("content-type", content_type),
            ("cache-control", "no-cache"),
        ],
        content,
    )
        .into_response()
}

struct ApiError(StatusCode, String);
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.0,
            Json(json!({ "code": self.0.as_u16(), "msg": self.1, "data": null })),
        )
            .into_response()
    }
}
fn bad(message: impl Into<String>) -> ApiError {
    ApiError(StatusCode::BAD_REQUEST, message.into())
}
fn internal(error: impl std::fmt::Display) -> ApiError {
    ApiError(StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
}
fn ok(data: Value) -> Json<Value> {
    Json(json!({"code":0,"msg":"","data":data}))
}

async fn snapshot(state: &Arc<AppState>) -> Result<crate::registry::Snapshot, ApiError> {
    let state = state.clone();
    tokio::task::spawn_blocking(move || state.registry.snapshot())
        .await
        .map_err(internal)?
        .map_err(internal)
}

async fn health(State(state): State<Arc<AppState>>) -> Result<Json<Value>, ApiError> {
    let snapshot = snapshot(&state).await?;
    Ok(ok(
        json!({"site":"media_profile_api", "scripts":snapshot.scripts.len(), "errors":snapshot.errors}),
    ))
}

async fn list_scripts(State(state): State<Arc<AppState>>) -> Result<Json<Value>, ApiError> {
    let snapshot = snapshot(&state).await?;
    Ok(ok(
        json!({"list":snapshot.scripts.iter().map(|s| &s.manifest).collect::<Vec<_>>(), "errors":snapshot.errors}),
    ))
}

#[derive(Deserialize)]
struct SearchQuery {
    #[serde(alias = "q")]
    keyword: String,
    #[serde(default, alias = "source", alias = "platform")]
    sources: Option<String>,
    #[serde(default = "first_page")]
    page: u16,
    #[serde(default)]
    include_adult: bool,
}
fn first_page() -> u16 {
    1
}

fn normalize_name(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

fn name_match_key(name: &str, keyword: &str) -> (u8, usize) {
    let name = normalize_name(name);
    if keyword.is_empty() {
        return (3, 0);
    }
    if name == keyword {
        return (0, 0);
    }
    let rank = if name.starts_with(keyword) {
        1
    } else if name.contains(keyword) {
        2
    } else {
        return (3, 0);
    };
    (rank, name.chars().count() - keyword.chars().count())
}

async fn invoke(
    state: Arc<AppState>,
    script: Script,
    operation: &'static str,
    mut input: Value,
) -> (Script, Duration, Result<Value, String>) {
    let started = Instant::now();
    let source = script.manifest.id.clone();
    input["config"] = state
        .config
        .get(&source)
        .cloned()
        .unwrap_or_else(|| json!({}));
    let permit =
        match tokio::time::timeout(state.timeout, state.slots.clone().acquire_owned()).await {
            Ok(Ok(permit)) => permit,
            _ => {
                return (
                    script,
                    started.elapsed(),
                    Err("script queue timed out".into()),
                );
            }
        };
    let timeout = state.timeout;
    let current = script.clone();
    // The permit lives in the worker so HTTP cancellation cannot release a running JS slot.
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        runner::run(&current, operation, input, timeout).map_err(|error| format!("{error:#}"))
    })
    .await
    .map_err(|error| error.to_string())
    .and_then(|result| result);
    (script, started.elapsed(), result)
}

async fn search(
    State(state): State<Arc<AppState>>,
    Query(query): Query<SearchQuery>,
) -> Result<Response, ApiError> {
    let keyword = query.keyword.trim();
    if keyword.is_empty() || keyword.chars().count() > 80 || keyword.chars().any(char::is_control) {
        return Err(bad("keyword must contain 1..80 characters"));
    }
    if !(1..=50).contains(&query.page) {
        return Err(bad("page must be 1..50"));
    }
    let snapshot = snapshot(&state).await?;
    let requested: Option<BTreeSet<String>> = query
        .sources
        .as_ref()
        .map(|sources| sources.split(',').map(|s| s.trim().to_string()).collect());
    if let Some(requested) = &requested {
        for id in requested {
            if !valid_id(id) {
                return Err(bad("invalid source ID"));
            }
            if let Some(error) = snapshot.errors.get(id) {
                return Err(bad(format!("invalid script {id}: {error}")));
            }
            if !snapshot.scripts.iter().any(|s| &s.manifest.id == id) {
                return Err(bad(format!("unknown source: {id}")));
            }
        }
    }
    let scripts: Vec<_> = snapshot
        .scripts
        .into_iter()
        .filter(|s| {
            requested.as_ref().map_or(
                query.include_adult || s.manifest.category != "adult",
                |ids| ids.contains(&s.manifest.id),
            )
        })
        .collect();
    if scripts.is_empty() {
        return Err(ApiError(
            StatusCode::SERVICE_UNAVAILABLE,
            "no matching scripts installed".into(),
        ));
    }
    let weights: BTreeMap<_, _> = scripts
        .iter()
        .map(|script| (script.manifest.id.clone(), script.manifest.weight))
        .collect();
    let mut tasks = JoinSet::new();
    for script in scripts {
        tasks.spawn(invoke(
            state.clone(),
            script,
            "search",
            json!({"keyword":keyword,"page":query.page,"include_adult":query.include_adult}),
        ));
    }
    let mut results = Vec::new();
    while let Some(result) = tasks.join_next().await {
        results.push(result.map_err(internal)?);
    }
    results.sort_by(|a, b| a.0.manifest.id.cmp(&b.0.manifest.id));
    let mut list = Vec::new();
    let mut sources = Vec::new();
    let mut successes = 0;
    for (script, elapsed, result) in results {
        let id = &script.manifest.id;
        match result {
            Ok(Value::Array(items)) => {
                successes += 1;
                sources.push(json!({"source":id,"version":script.manifest.version,"weight":script.manifest.weight,"elapsed_ms":elapsed.as_millis(),"count":items.len(),"error":null}));
                list.extend(items);
            }
            Err(error) => sources.push(json!({"source":id,"version":script.manifest.version,"weight":script.manifest.weight,"elapsed_ms":elapsed.as_millis(),"count":0,"error":error})),
            Ok(_) => unreachable!("runner validates search output"),
        }
    }
    if requested.is_none() {
        let keyword = normalize_name(keyword);
        list.sort_by_cached_key(|item| {
            let name = item
                .get("name")
                .or_else(|| item.get("title"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            let weight = weights
                .get(item["source"].as_str().unwrap_or_default())
                .copied()
                .unwrap_or_default();
            (name_match_key(name, &keyword), Reverse(weight))
        });
    }
    let data = json!({"page":query.page,"returned_results":list.len(),"results":list,"total_results":null,"total_pages":null,"sources":sources,"script_errors":snapshot.errors});
    if successes == 0 {
        return Ok((
            StatusCode::BAD_GATEWAY,
            Json(json!({"code":1002,"msg":"all sources failed","data":data})),
        )
            .into_response());
    }
    Ok(ok(data).into_response())
}

#[derive(Deserialize)]
struct DetailsQuery {
    #[serde(alias = "platform")]
    source: String,
    id: String,
}
async fn details(
    State(state): State<Arc<AppState>>,
    Query(query): Query<DetailsQuery>,
) -> Result<Json<Value>, ApiError> {
    if !valid_id(&query.source)
        || query.id.trim().is_empty()
        || query.id.len() > 2048
        || query.id.chars().any(char::is_control)
    {
        return Err(bad("source and id are required"));
    }
    let snapshot = snapshot(&state).await?;
    if let Some(error) = snapshot.errors.get(&query.source) {
        return Err(bad(format!("invalid script: {error}")));
    }
    let script = snapshot
        .scripts
        .into_iter()
        .find(|s| s.manifest.id == query.source)
        .ok_or_else(|| ApiError(StatusCode::NOT_FOUND, "source not found".into()))?;
    let (_, _, result) = invoke(state, script, "details", json!({"id":query.id})).await;
    let data = result.map_err(|error| ApiError(StatusCode::BAD_GATEWAY, error))?;
    Ok(ok(data))
}

fn authorize(state: &AppState, headers: &HeaderMap) -> Result<(), ApiError> {
    let token = state.admin_token.as_ref().ok_or_else(|| {
        ApiError(
            StatusCode::SERVICE_UNAVAILABLE,
            "set ADMIN_TOKEN to enable script management".into(),
        )
    })?;
    if headers
        .get("authorization")
        .and_then(|value| value.to_str().ok())
        != Some(format!("Bearer {token}").as_str())
    {
        return Err(ApiError(
            StatusCode::UNAUTHORIZED,
            "invalid admin token".into(),
        ));
    }
    Ok(())
}

#[derive(Deserialize)]
struct InstallBody {
    source: String,
}
async fn install_script(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<InstallBody>,
) -> Result<Json<Value>, ApiError> {
    authorize(&state, &headers)?;
    let manifest = tokio::task::spawn_blocking(move || state.registry.install(&id, body.source))
        .await
        .map_err(internal)?
        .map_err(|error| bad(error.to_string()))?;
    Ok(ok(json!(manifest)))
}
async fn remove_script(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    authorize(&state, &headers)?;
    let removed = tokio::task::spawn_blocking(move || state.registry.remove(&id))
        .await
        .map_err(internal)?
        .map_err(|error| bad(error.to_string()))?;
    if !removed {
        return Err(ApiError(StatusCode::NOT_FOUND, "script not found".into()));
    }
    Ok(ok(json!({"removed":true})))
}

#[cfg(test)]
mod tests;
