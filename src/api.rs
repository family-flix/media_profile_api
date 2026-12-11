use crate::{
    registry::{Registry, Script, valid_id},
    runner,
};
use anyhow::Result;
use axum::{
    Json, Router,
    extract::{
        DefaultBodyLimit, Path, Query, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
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
    /// Per-source deadline for a non-streaming aggregate search. Much shorter
    /// than `timeout` so a slow/hung source cannot hold the whole response.
    search_timeout: Duration,
    slots: Arc<Semaphore>,
    admin_token: Option<String>,
    config: Value,
    /// Upper bound for sources fanned out by a single aggregate search.
    source_budget: usize,
    /// Optional browser-solved Cloudflare credentials replayed for matching hosts.
    clearance: Option<Arc<crate::clearance::ClearanceStore>>,
    /// Optional static cookies loaded from `COOKIE_FILE`, matched by host.
    cookies: Option<Arc<crate::clearance::CookieJar>>,
    /// Optional CDP browser used by scripts that need rendered pages.
    browser: Option<Arc<crate::browser::BrowserSettings>>,
    outer_browser: Option<Arc<crate::outer_browser::OuterBrowser>>,
    /// Optional read-only PostgreSQL bridge for dump-backed sources.
    sql: Option<Arc<crate::sql::SqlSettings>>,
    /// Optional local cache that mirrors detail-response images and serves them
    /// from `/images/{file}`.
    images: Option<Arc<crate::images::ImageCache>>,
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
            search_timeout: timeout,
            slots: Arc::new(Semaphore::new(concurrency)),
            admin_token,
            config,
            source_budget: 100,
            clearance: None,
            cookies: None,
            browser: None,
            outer_browser: None,
            sql: None,
            images: None,
        })
    }

    pub fn with_source_budget(mut self, budget: usize) -> Self {
        self.source_budget = budget;
        self
    }

    /// Bound each source of a non-streaming aggregate search. Clamped to the
    /// script timeout so a larger value cannot exceed the per-script deadline.
    pub fn with_search_timeout(mut self, timeout: Duration) -> Self {
        self.search_timeout = timeout.min(self.timeout);
        self
    }

    pub fn with_clearance(
        mut self,
        clearance: Option<Arc<crate::clearance::ClearanceStore>>,
    ) -> Self {
        self.clearance = clearance;
        self
    }

    pub fn with_cookies(mut self, cookies: Option<Arc<crate::clearance::CookieJar>>) -> Self {
        self.cookies = cookies;
        self
    }

    pub fn with_browser(mut self, browser: Option<Arc<crate::browser::BrowserSettings>>) -> Self {
        self.browser = browser;
        self
    }

    pub fn with_outer_browser(
        mut self,
        browser: Option<Arc<crate::outer_browser::OuterBrowser>>,
    ) -> Self {
        self.outer_browser = browser;
        self
    }

    pub fn with_sql(mut self, sql: Option<Arc<crate::sql::SqlSettings>>) -> Self {
        self.sql = sql;
        self
    }

    pub fn with_images(mut self, images: Option<Arc<crate::images::ImageCache>>) -> Self {
        self.images = images;
        self
    }
}

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .merge(crate::apidocs::router())
        .route("/", get(frontend_page))
        .route("/profile", get(frontend_page))
        .route("/profile/", get(frontend_page))
        .route("/profile/home/index", get(frontend_page))
        .route("/frontend/index.html", get(frontend_page))
        .route("/frontend/{asset}", get(frontend_asset))
        .route("/images/{file}", get(image_file))
        .route("/health", get(health))
        .route("/api/ping", get(health))
        .route("/search", get(search))
        .route("/api/search", get(search))
        .route("/api/v1/search", get(search))
        .route("/ws/search", get(search_ws))
        .route("/api/v1/ws/search", get(search_ws))
        .route("/details", get(details))
        .route("/api/details", get(details))
        .route("/api/v1/details", get(details))
        .route("/details/url", get(details_url))
        .route("/api/v1/details/url", get(details_url))
        .route("/fragment", post(fragment))
        .route("/api/v1/fragment", post(fragment))
        .route("/performer/search", get(performer_search))
        .route("/api/v1/performer/search", get(performer_search))
        .route("/performer/details", get(performer_details))
        .route("/api/v1/performer/details", get(performer_details))
        .route("/performer/details/url", get(performer_details_url))
        .route("/api/v1/performer/details/url", get(performer_details_url))
        .route("/performer/fragment", post(performer_fragment))
        .route("/api/v1/performer/fragment", post(performer_fragment))
        .route("/performer/works", get(performer_works))
        .route("/api/v1/performer/works", get(performer_works))
        .route("/gallery/details", get(gallery_details))
        .route("/api/v1/gallery/details", get(gallery_details))
        .route("/gallery/details/url", get(gallery_details_url))
        .route("/api/v1/gallery/details/url", get(gallery_details_url))
        .route("/gallery/fragment", post(gallery_fragment))
        .route("/api/v1/gallery/fragment", post(gallery_fragment))
        .route("/image/details", get(image_details))
        .route("/api/v1/image/details", get(image_details))
        .route("/image/details/url", get(image_details_url))
        .route("/api/v1/image/details/url", get(image_details_url))
        .route("/image/fragment", post(image_fragment))
        .route("/api/v1/image/fragment", post(image_fragment))
        .route("/scripts", get(list_scripts))
        .route(
            "/scripts/{id}",
            axum::routing::put(install_script).delete(remove_script),
        )
        .route("/admin/clearance", post(refresh_clearance))
        .route("/api/v1/admin/clearance", post(refresh_clearance))
        .route("/admin/browser", get(browser_info))
        .route("/api/v1/admin/browser", get(browser_info))
        .route("/admin/browser/restart", post(restart_browser))
        .route("/api/v1/admin/browser/restart", post(restart_browser))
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

/// Serves a locally cached detail image. Names are validated by the cache, so
/// the path cannot escape the cache directory.
async fn image_file(State(state): State<Arc<AppState>>, Path(file): Path<String>) -> Response {
    let Some(cache) = &state.images else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match cache.read(&file).await {
        Some((content_type, bytes)) => (
            [
                ("content-type", content_type.as_str()),
                ("cache-control", "public, max-age=86400"),
            ],
            bytes,
        )
            .into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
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
    /// Preferred display-name language (BCP-47-ish, default `en-US`). Sources
    /// that expose multiple titles (e.g. the dump-backed `r18dev`) return one
    /// item per work whose name follows this preference.
    #[serde(default, alias = "lang")]
    language: Option<String>,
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
    operation: String,
    mut input: Value,
    timeout: Duration,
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
    let services = runner::RunServices {
        clearance: state.clearance.clone(),
        cookies: state.cookies.clone(),
        browser: state.browser.clone(),
        outer_browser: state.outer_browser.clone(),
        sql: state.sql.clone(),
    };
    let current = script.clone();
    // The permit lives in the worker so HTTP cancellation cannot release a running JS slot.
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        runner::run_with_context(&current, &operation, input, timeout, services)
            .map_err(|error| format!("{error:#}"))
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
    search_for(state, "media", query).await
}

struct SearchPlan {
    keyword: String,
    page: u16,
    include_adult: bool,
    /// Resolved display-name language passed to source scripts; defaults to
    /// `en-US` when the request omits it.
    language: String,
    /// True when the caller named explicit sources; disables aggregate scoring.
    requested: bool,
    scripts: Vec<Script>,
    weights: BTreeMap<String, i32>,
    script_errors: BTreeMap<String, String>,
}

async fn plan_search(
    state: &Arc<AppState>,
    resource: &'static str,
    query: &SearchQuery,
) -> Result<SearchPlan, ApiError> {
    let keyword = query.keyword.trim();
    if keyword.is_empty() || keyword.chars().count() > 80 || keyword.chars().any(char::is_control) {
        return Err(bad("keyword must contain 1..80 characters"));
    }
    if !(1..=50).contains(&query.page) {
        return Err(bad("page must be 1..50"));
    }
    let language = query
        .language
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("en-US");
    if language.chars().count() > 32 || language.chars().any(char::is_control) {
        return Err(bad("language must be a 1..32 character tag"));
    }
    let snapshot = snapshot(state).await?;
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
            let Some(script) = snapshot.scripts.iter().find(|s| &s.manifest.id == id) else {
                return Err(bad(format!("unknown source: {id}")));
            };
            if !script.manifest.supports(resource, "search") {
                return Err(bad(format!(
                    "source {id} does not support {resource}.search"
                )));
            }
        }
    }
    let scripts: Vec<_> = snapshot
        .scripts
        .into_iter()
        .filter(|s| {
            requested.as_ref().map_or(
                s.manifest.default_enabled
                    && s.manifest.supports(resource, "search")
                    && (query.include_adult || s.manifest.category != "adult"),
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
    if requested.is_none() && scripts.len() > state.source_budget {
        return Err(ApiError(
            StatusCode::SERVICE_UNAVAILABLE,
            format!(
                "aggregate search would run {} sources (limit {}); specify sources or raise SEARCH_MAX_SOURCES",
                scripts.len(),
                state.source_budget
            ),
        ));
    }
    let weights = scripts
        .iter()
        .map(|script| (script.manifest.id.clone(), script.manifest.weight))
        .collect();
    Ok(SearchPlan {
        keyword: keyword.to_string(),
        page: query.page,
        include_adult: query.include_adult,
        language: language.to_string(),
        requested: requested.is_some(),
        scripts,
        weights,
        script_errors: snapshot.errors,
    })
}

fn aggregate_order(list: &mut [Value], keyword: &str, weights: &BTreeMap<String, i32>) {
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

async fn search_for(
    state: Arc<AppState>,
    resource: &'static str,
    query: SearchQuery,
) -> Result<Response, ApiError> {
    let plan = plan_search(&state, resource, &query).await?;
    let operation = format!("{resource}.search");
    let search_timeout = state.search_timeout;
    let mut tasks = JoinSet::new();
    for script in plan.scripts {
        tasks.spawn(invoke(
            state.clone(),
            script,
            operation.clone(),
            json!({"keyword":plan.keyword,"page":plan.page,"include_adult":plan.include_adult,"language":plan.language}),
            search_timeout,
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
    if !plan.requested {
        aggregate_order(&mut list, &plan.keyword, &plan.weights);
    }
    let data = json!({"page":plan.page,"returned_results":list.len(),"results":list,"total_results":null,"total_pages":null,"sources":sources,"script_errors":plan.script_errors});
    if successes == 0 {
        return Ok((
            StatusCode::BAD_GATEWAY,
            Json(json!({"code":1002,"msg":"all sources failed","data":data})),
        )
            .into_response());
    }
    Ok(ok(data).into_response())
}

async fn search_ws(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
    Query(query): Query<SearchQuery>,
) -> Response {
    match plan_search(&state, "media", &query).await {
        Ok(plan) => ws.on_upgrade(move |socket| run_search_ws(socket, state, plan)),
        Err(error) => error.into_response(),
    }
}

async fn run_search_ws(mut socket: WebSocket, state: Arc<AppState>, plan: SearchPlan) {
    let operation = String::from("media.search");
    let search_timeout = state.search_timeout;
    let mut tasks = JoinSet::new();
    for script in plan.scripts {
        tasks.spawn(invoke(
            state.clone(),
            script,
            operation.clone(),
            json!({"keyword":plan.keyword,"page":plan.page,"include_adult":plan.include_adult,"language":plan.language}),
            search_timeout,
        ));
    }
    let mut list = Vec::new();
    let mut sources = Vec::new();
    let mut successes = 0usize;
    while let Some(joined) = tasks.join_next().await {
        let Ok((script, elapsed, result)) = joined else {
            continue;
        };
        let id = script.manifest.id.clone();
        let version = script.manifest.version.clone();
        let weight = script.manifest.weight;
        let elapsed_ms = elapsed.as_millis();
        let (count, error, items): (usize, Value, Vec<Value>) = match result {
            Ok(Value::Array(items)) => {
                successes += 1;
                let count = items.len();
                list.extend(items.iter().cloned());
                (count, Value::Null, items)
            }
            Err(error) => (0, Value::String(error), Vec::new()),
            Ok(_) => unreachable!("runner validates search output"),
        };
        sources.push(json!({"source":id,"version":version,"weight":weight,"elapsed_ms":elapsed_ms,"count":count,"error":error.clone()}));
        let message = json!({
            "type": "source",
            "source": id,
            "version": version,
            "weight": weight,
            "elapsed_ms": elapsed_ms,
            "count": count,
            "error": error.clone(),
            "results": items,
        });
        if socket
            .send(Message::Text(message.to_string().into()))
            .await
            .is_err()
        {
            return;
        }
    }
    if !plan.requested {
        aggregate_order(&mut list, &plan.keyword, &plan.weights);
    }
    let done = json!({
        "type": "done",
        "page": plan.page,
        "returned_results": list.len(),
        "results": list,
        "sources": sources,
        "script_errors": plan.script_errors,
        "all_failed": successes == 0,
    });
    let _ = socket.send(Message::Text(done.to_string().into())).await;
    let _ = socket.send(Message::Close(None)).await;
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
    details_for(state, "media", query).await
}

async fn details_for(
    state: Arc<AppState>,
    resource: &'static str,
    query: DetailsQuery,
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
    if !script.manifest.supports(resource, "details") {
        return Err(bad(format!(
            "source {} does not support {resource}.details",
            query.source
        )));
    }
    let images = state.images.clone();
    let timeout = state.timeout;
    let (_, _, result) = invoke(
        state,
        script,
        format!("{resource}.details"),
        json!({"id":query.id}),
        timeout,
    )
    .await;
    let mut data = result.map_err(|error| ApiError(StatusCode::BAD_GATEWAY, error))?;
    if let Some(images) = images {
        images.localize(&mut data).await;
    }
    Ok(ok(data))
}

#[derive(Deserialize)]
struct DetailsUrlQuery {
    #[serde(alias = "platform")]
    source: String,
    url: String,
}
async fn details_url(
    State(state): State<Arc<AppState>>,
    Query(query): Query<DetailsUrlQuery>,
) -> Result<Json<Value>, ApiError> {
    details_url_for(state, "media", query).await
}

async fn details_url_for(
    state: Arc<AppState>,
    resource: &'static str,
    query: DetailsUrlQuery,
) -> Result<Json<Value>, ApiError> {
    if !valid_id(&query.source) || query.url.len() > 2048 || query.url.chars().any(char::is_control)
    {
        return Err(bad("source and url are required"));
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
    if !script.manifest.supports(resource, "url") {
        return Err(bad(format!(
            "source {} does not support {resource}.url",
            query.source
        )));
    }
    let url =
        reqwest::Url::parse(&query.url).map_err(|_| bad("url must be an absolute HTTPS URL"))?;
    if url.scheme() != "https"
        || url.username() != ""
        || url.password().is_some()
        || !url
            .host_str()
            .is_some_and(|host| script.manifest.domains.iter().any(|domain| host == domain))
    {
        return Err(bad(
            "url must be an HTTPS URL on a host declared by the source",
        ));
    }
    let images = state.images.clone();
    let timeout = state.timeout;
    let (_, _, result) = invoke(
        state,
        script,
        format!("{resource}.url"),
        json!({"url":url.as_str()}),
        timeout,
    )
    .await;
    let mut data = result.map_err(|error| ApiError(StatusCode::BAD_GATEWAY, error))?;
    if let Some(images) = images {
        images.localize(&mut data).await;
    }
    Ok(ok(data))
}

#[derive(Deserialize)]
struct FragmentBody {
    source: String,
    title: Option<String>,
    catalog_number: Option<String>,
    filename: Option<String>,
    fingerprint: Option<String>,
}
async fn fragment(
    State(state): State<Arc<AppState>>,
    Json(body): Json<FragmentBody>,
) -> Result<Json<Value>, ApiError> {
    fragment_for(state, "media", body).await
}

async fn fragment_for(
    state: Arc<AppState>,
    resource: &'static str,
    body: FragmentBody,
) -> Result<Json<Value>, ApiError> {
    if !valid_id(&body.source) {
        return Err(bad("invalid source ID"));
    }
    let mut input = serde_json::Map::new();
    for (key, value) in [
        ("title", body.title),
        ("catalog_number", body.catalog_number),
        ("filename", body.filename),
        ("fingerprint", body.fingerprint),
    ] {
        let Some(value) = value else { continue };
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        if value.chars().count() > 4096 || value.chars().any(char::is_control) {
            return Err(bad(format!("invalid fragment {key}")));
        }
        input.insert(key.to_string(), Value::String(value.to_string()));
    }
    if input.is_empty() {
        return Err(bad(
            "provide at least one of title, catalog_number, filename, or fingerprint",
        ));
    }
    let snapshot = snapshot(&state).await?;
    if let Some(error) = snapshot.errors.get(&body.source) {
        return Err(bad(format!("invalid script: {error}")));
    }
    let script = snapshot
        .scripts
        .into_iter()
        .find(|s| s.manifest.id == body.source)
        .ok_or_else(|| ApiError(StatusCode::NOT_FOUND, "source not found".into()))?;
    if !script.manifest.supports(resource, "fragment") {
        return Err(bad(format!(
            "source {} does not support {resource}.fragment",
            body.source
        )));
    }
    let images = state.images.clone();
    let timeout = state.timeout;
    let (_, _, result) = invoke(
        state,
        script,
        format!("{resource}.fragment"),
        Value::Object(input),
        timeout,
    )
    .await;
    let mut data = result.map_err(|error| ApiError(StatusCode::BAD_GATEWAY, error))?;
    if let Some(images) = images {
        images.localize(&mut data).await;
    }
    Ok(ok(data))
}

async fn performer_search(
    State(state): State<Arc<AppState>>,
    Query(query): Query<SearchQuery>,
) -> Result<Response, ApiError> {
    search_for(state, "performer", query).await
}
async fn performer_details(
    State(state): State<Arc<AppState>>,
    Query(query): Query<DetailsQuery>,
) -> Result<Json<Value>, ApiError> {
    details_for(state, "performer", query).await
}
async fn performer_details_url(
    State(state): State<Arc<AppState>>,
    Query(query): Query<DetailsUrlQuery>,
) -> Result<Json<Value>, ApiError> {
    details_url_for(state, "performer", query).await
}
async fn performer_fragment(
    State(state): State<Arc<AppState>>,
    Json(body): Json<FragmentBody>,
) -> Result<Json<Value>, ApiError> {
    fragment_for(state, "performer", body).await
}

#[derive(Deserialize)]
struct WorksQuery {
    #[serde(alias = "platform", alias = "sources")]
    source: String,
    id: String,
    #[serde(default = "first_page")]
    page: u16,
}

/// Lists a single performer's media, one page at a time. The source decides its
/// own page size; `page` is forwarded verbatim and echoed in the envelope.
async fn performer_works(
    State(state): State<Arc<AppState>>,
    Query(query): Query<WorksQuery>,
) -> Result<Response, ApiError> {
    if !valid_id(&query.source)
        || query.id.trim().is_empty()
        || query.id.len() > 2048
        || query.id.chars().any(char::is_control)
    {
        return Err(bad("source and id are required"));
    }
    if !(1..=50).contains(&query.page) {
        return Err(bad("page must be 1..50"));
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
    if !script.manifest.supports("performer", "works") {
        return Err(bad(format!(
            "source {} does not support performer.works",
            query.source
        )));
    }
    let timeout = state.timeout;
    let (script, elapsed, result) = invoke(
        state,
        script,
        "performer.works".to_string(),
        json!({"id":query.id, "page":query.page}),
        timeout,
    )
    .await;
    let results = result.map_err(|error| ApiError(StatusCode::BAD_GATEWAY, error))?;
    let count = results.as_array().map(|items| items.len()).unwrap_or(0);
    Ok(ok(json!({
        "page": query.page,
        "returned_results": count,
        "results": results,
        "total_results": null,
        "total_pages": null,
        "source": script.manifest.id,
        "source_version": script.manifest.version,
        "elapsed_ms": elapsed.as_millis(),
    }))
    .into_response())
}
async fn gallery_details(
    State(state): State<Arc<AppState>>,
    Query(query): Query<DetailsQuery>,
) -> Result<Json<Value>, ApiError> {
    details_for(state, "gallery", query).await
}
async fn gallery_details_url(
    State(state): State<Arc<AppState>>,
    Query(query): Query<DetailsUrlQuery>,
) -> Result<Json<Value>, ApiError> {
    details_url_for(state, "gallery", query).await
}
async fn gallery_fragment(
    State(state): State<Arc<AppState>>,
    Json(body): Json<FragmentBody>,
) -> Result<Json<Value>, ApiError> {
    fragment_for(state, "gallery", body).await
}
async fn image_details(
    State(state): State<Arc<AppState>>,
    Query(query): Query<DetailsQuery>,
) -> Result<Json<Value>, ApiError> {
    details_for(state, "image", query).await
}
async fn image_details_url(
    State(state): State<Arc<AppState>>,
    Query(query): Query<DetailsUrlQuery>,
) -> Result<Json<Value>, ApiError> {
    details_url_for(state, "image", query).await
}
async fn image_fragment(
    State(state): State<Arc<AppState>>,
    Json(body): Json<FragmentBody>,
) -> Result<Json<Value>, ApiError> {
    fragment_for(state, "image", body).await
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

#[derive(Deserialize)]
struct ClearanceBody {
    source: String,
    url: String,
}

/// Validate that `source` may solve for `url` and run the sandbox browser to
/// obtain the challenge cookies, caching them for the host. Errors are returned
/// as `(status, message)` so callers outside this module (the warm-up task) can
/// reuse the checks without exposing the private [`ApiError`] type.
pub(crate) async fn solve_clearance_target(
    state: &Arc<AppState>,
    source: &str,
    url: &str,
) -> Result<crate::clearance::Credentials, (StatusCode, String)> {
    let store = state.clearance.clone().ok_or_else(|| {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            "set SANDBROWSER_URL and SANDBROWSER_SANDBOX to enable clearance".to_string(),
        )
    })?;
    let snapshot = snapshot(state).await.map_err(|error| (error.0, error.1))?;
    let script = snapshot
        .scripts
        .iter()
        .find(|script| script.manifest.id == source)
        .ok_or_else(|| (StatusCode::NOT_FOUND, "source not found".to_string()))?;
    let parsed = reqwest::Url::parse(url.trim()).map_err(|_| {
        (
            StatusCode::BAD_REQUEST,
            "url must be an absolute HTTPS URL".to_string(),
        )
    })?;
    let host = match (parsed.scheme(), parsed.host_str()) {
        ("https", Some(host)) => host.to_string(),
        _ => {
            return Err((
                StatusCode::BAD_REQUEST,
                "url must be an absolute HTTPS URL".to_string(),
            ));
        }
    };
    if !script
        .manifest
        .domains
        .iter()
        .any(|domain| runner::host_allowed(&host, domain))
    {
        return Err((
            StatusCode::BAD_REQUEST,
            "url host is not declared by the source".to_string(),
        ));
    }
    store
        .solve(parsed.as_str())
        .await
        .map_err(|error| (StatusCode::BAD_GATEWAY, format!("{error:#}")))
}

/// Solve a source's Cloudflare challenge in the sandbox browser and cache the
/// resulting cookies for this host. Admin-only: it drives an external browser.
async fn refresh_clearance(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<ClearanceBody>,
) -> Result<Json<Value>, ApiError> {
    authorize(&state, &headers)?;
    let credentials = solve_clearance_target(&state, &body.source, &body.url)
        .await
        .map_err(|(status, message)| ApiError(status, message))?;
    Ok(ok(json!({
        "source": body.source,
        "host": credentials.host,
        "user_agent": credentials.user_agent,
        "cookie_count": credentials.cookies.len(),
    })))
}

fn browser_or_unconfigured(
    state: &AppState,
) -> Result<Arc<crate::browser::BrowserSettings>, ApiError> {
    state.browser.clone().ok_or_else(|| {
        ApiError(
            StatusCode::SERVICE_UNAVAILABLE,
            "set SANDBROWSER_URL and SANDBROWSER_SANDBOX or CDP_URL to enable the browser".into(),
        )
    })
}

/// Report the configured browser backend, its version, and the number of open
/// page targets. Admin-only: it connects to the CDP endpoint.
async fn browser_info(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    authorize(&state, &headers)?;
    let settings = browser_or_unconfigured(&state)?;
    let deadline = Instant::now() + state.timeout;
    let info = tokio::task::spawn_blocking(move || {
        crate::browser::BrowserState::info(&settings, deadline)
    })
    .await
    .map_err(internal)?
    .map_err(|error| ApiError(StatusCode::BAD_GATEWAY, format!("{error:#}")))?;
    Ok(ok(info))
}

/// Restart the sandbrowser-managed browser process. Direct CDP endpoints cannot
/// be restarted by this service and are rejected with a 400.
async fn restart_browser(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    authorize(&state, &headers)?;
    let settings = browser_or_unconfigured(&state)?;
    if settings.backend_name() == "direct" {
        return Err(bad("restart is only supported by the sandbrowser backend"));
    }
    let deadline = Instant::now() + state.timeout;
    let result = tokio::task::spawn_blocking(move || settings.restart(deadline))
        .await
        .map_err(internal)?
        .map_err(|error| ApiError(StatusCode::BAD_GATEWAY, format!("{error:#}")))?;
    Ok(ok(result))
}

#[cfg(test)]
mod tests;
