//! HTTP API routes for Kern AI Reverse Engineering (`/api/re/...`).

use std::path::PathBuf;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use rcode_re::{CreateUnknownInput, ReError, ReMode, UpdateUnknownInput};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::api::{ApiError, ApiResult};
use crate::AppState;

fn map_re_err(err: ReError) -> ApiError {
    match err {
        ReError::NotFound(m) => ApiError::not_found(m),
        ReError::CleanRoomBlocked(m) | ReError::Security(m) => {
            ApiError::new(StatusCode::FORBIDDEN, m)
        }
        ReError::InvalidInput(m) => ApiError::bad_request(m),
        ReError::Conflict(m) => ApiError::conflict(m),
        other => ApiError::bad_request(other.to_string()),
    }
}

pub async fn overview(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let ov = state.re.overview().await;
    Ok(Json(json!(ov)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModeBody {
    pub mode: String,
}

pub async fn set_mode(
    State(state): State<AppState>,
    Json(body): Json<ModeBody>,
) -> ApiResult<Json<Value>> {
    let parsed = ReMode::parse(&body.mode)
        .ok_or_else(|| ApiError::bad_request("mode must be clean_room or deep"))?;
    let active = state.re.set_mode(parsed).await;
    Ok(Json(json!({ "mode": active })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenBody {
    pub path: String,
    #[serde(default)]
    pub session_id: Option<String>,
}

pub async fn open_target(
    State(state): State<AppState>,
    Json(body): Json<OpenBody>,
) -> ApiResult<Json<Value>> {
    let raw = body.path.trim();
    if raw.is_empty() {
        return Err(ApiError::bad_request("path is required"));
    }
    let path = PathBuf::from(raw);
    let resolved = if path.is_absolute() {
        path
    } else if let Some(sid) = body.session_id.as_deref() {
        if let Some(parsed) = rcode_schema::SessionId::parse(sid) {
            if let Ok(Some(sess)) = state.store.get_session(&parsed) {
                PathBuf::from(&sess.directory).join(&path)
            } else {
                path
            }
        } else {
            path
        }
    } else {
        path
    };
    let summary = state.re.open_target(&resolved).await.map_err(map_re_err)?;
    Ok(Json(json!({ "target": summary })))
}

pub async fn select_target(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let summary = state.re.select_target(&id).await.map_err(map_re_err)?;
    Ok(Json(json!({ "target": summary })))
}

pub async fn close_target(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    state.re.close_target(&id).await.map_err(map_re_err)?;
    Ok(Json(json!({ "closed": true })))
}

pub async fn triage(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let val = state.re.triage(Some(&id)).await.map_err(map_re_err)?;
    Ok(Json(val))
}

#[derive(Deserialize)]
pub struct SearchPageQuery {
    #[serde(default)]
    pub q: String,
    #[serde(default)]
    pub offset: usize,
    #[serde(default = "default_limit")]
    pub limit: usize,
}

fn default_limit() -> usize {
    120
}

pub async fn functions(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<SearchPageQuery>,
) -> ApiResult<Json<Value>> {
    let val = state
        .re
        .functions(Some(&id), &query.q, query.offset, query.limit)
        .await
        .map_err(map_re_err)?;
    Ok(Json(val))
}

#[derive(Deserialize)]
pub struct FnQuery {
    #[serde(rename = "fn")]
    pub function: String,
}

pub async fn disasm(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<FnQuery>,
) -> ApiResult<Json<Value>> {
    let val = state
        .re
        .disasm(Some(&id), &query.function)
        .await
        .map_err(map_re_err)?;
    Ok(Json(val))
}

pub async fn pseudocode(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<FnQuery>,
) -> ApiResult<Json<Value>> {
    let val = state
        .re
        .pseudocode(Some(&id), &query.function)
        .await
        .map_err(map_re_err)?;
    Ok(Json(val))
}

#[derive(Deserialize)]
pub struct XrefQuery {
    pub target: String,
}

pub async fn xrefs(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<XrefQuery>,
) -> ApiResult<Json<Value>> {
    let val = state
        .re
        .xrefs(Some(&id), &query.target)
        .await
        .map_err(map_re_err)?;
    Ok(Json(val))
}

#[derive(Deserialize)]
pub struct CallPathQuery {
    pub from: String,
    pub to: String,
}

pub async fn call_path(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<CallPathQuery>,
) -> ApiResult<Json<Value>> {
    let val = state
        .re
        .call_path(Some(&id), &query.from, &query.to)
        .await
        .map_err(map_re_err)?;
    Ok(Json(val))
}

pub async fn strings(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<SearchPageQuery>,
) -> ApiResult<Json<Value>> {
    let val = state
        .re
        .strings(Some(&id), &query.q, query.offset, query.limit)
        .await
        .map_err(map_re_err)?;
    Ok(Json(val))
}

pub async fn binary_info(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let val = state.re.binary_info(Some(&id)).await.map_err(map_re_err)?;
    Ok(Json(val))
}

pub async fn js_analyze(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let val = state.re.js_analyze(Some(&id)).await.map_err(map_re_err)?;
    Ok(Json(val))
}

#[derive(Deserialize)]
pub struct JsSourceQuery {
    pub path: String,
    #[serde(default)]
    pub offset: usize,
    #[serde(default = "default_lines")]
    pub limit: usize,
}

fn default_lines() -> usize {
    250
}

pub async fn js_source(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<JsSourceQuery>,
) -> ApiResult<Json<Value>> {
    let val = state
        .re
        .js_source(Some(&id), &query.path, query.offset, query.limit)
        .await
        .map_err(map_re_err)?;
    Ok(Json(val))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JsTraceBody {
    #[serde(default = "default_seed")]
    pub seed_kind: String,
    pub query: String,
    #[serde(default = "default_dir")]
    pub direction: String,
}

fn default_seed() -> String {
    "any".into()
}
fn default_dir() -> String {
    "both".into()
}

pub async fn js_trace(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<JsTraceBody>,
) -> ApiResult<Json<Value>> {
    let val = state
        .re
        .js_trace(Some(&id), &body.seed_kind, &body.query, &body.direction)
        .await
        .map_err(map_re_err)?;
    Ok(Json(val))
}

pub async fn archive_list(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<SearchPageQuery>,
) -> ApiResult<Json<Value>> {
    let val = state
        .re
        .archive_list(Some(&id), &query.q, query.offset, query.limit)
        .await
        .map_err(map_re_err)?;
    Ok(Json(val))
}

#[derive(Deserialize)]
pub struct EntryQuery {
    pub path: String,
}

pub async fn archive_read(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<EntryQuery>,
) -> ApiResult<Json<Value>> {
    let val = state
        .re
        .archive_read(Some(&id), &query.path, 128 * 1024)
        .await
        .map_err(map_re_err)?;
    Ok(Json(val))
}

pub async fn format_details(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let val = state
        .re
        .format_details(Some(&id))
        .await
        .map_err(map_re_err)?;
    Ok(Json(val))
}

#[derive(Deserialize)]
pub struct SqliteRowsQuery {
    pub table: String,
    #[serde(default)]
    pub offset: usize,
    #[serde(default = "default_rows")]
    pub limit: usize,
}

fn default_rows() -> usize {
    50
}

pub async fn sqlite_rows(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<SqliteRowsQuery>,
) -> ApiResult<Json<Value>> {
    let val = state
        .re
        .sqlite_rows(Some(&id), &query.table, query.offset, query.limit)
        .await
        .map_err(map_re_err)?;
    Ok(Json(val))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnotateBody {
    pub key: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub comment: Option<String>,
    #[serde(default)]
    pub bookmark: Option<bool>,
}

pub async fn annotate(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<AnnotateBody>,
) -> ApiResult<Json<Value>> {
    let ann = state
        .re
        .annotate(
            Some(&id),
            &body.key,
            body.name.as_deref(),
            body.comment.as_deref(),
            body.bookmark,
        )
        .await
        .map_err(map_re_err)?;
    Ok(Json(json!({ "annotations": ann })))
}

pub async fn get_annotations(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let ann = state
        .re
        .get_annotations(Some(&id))
        .await
        .map_err(map_re_err)?;
    Ok(Json(json!({ "annotations": ann })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompareBody {
    pub left_id: String,
    pub right_id: String,
}

pub async fn compare(
    State(state): State<AppState>,
    Json(body): Json<CompareBody>,
) -> ApiResult<Json<Value>> {
    let val = state
        .re
        .compare(&body.left_id, &body.right_id)
        .await
        .map_err(map_re_err)?;
    Ok(Json(val))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebStudyBody {
    pub url: String,
    #[serde(default = "default_true")]
    pub screenshot: bool,
}

fn default_true() -> bool {
    true
}

pub async fn web_study(
    State(state): State<AppState>,
    Json(body): Json<WebStudyBody>,
) -> ApiResult<Json<Value>> {
    let report = state
        .re
        .web_study(&body.url, body.screenshot)
        .await
        .map_err(map_re_err)?;
    Ok(Json(json!({ "study": report })))
}

pub async fn list_studies(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let studies = state.re.list_studies().await;
    Ok(Json(json!({ "studies": studies })))
}

#[derive(Deserialize)]
pub struct EvidenceQuery {
    #[serde(default)]
    pub q: String,
}

pub async fn list_evidence(
    State(state): State<AppState>,
    Query(query): Query<EvidenceQuery>,
) -> ApiResult<Json<Value>> {
    let items = state.re.list_evidence(&query.q).await;
    Ok(Json(json!({ "evidence": items })))
}

#[derive(Deserialize)]
pub struct UnknownsQuery {
    #[serde(default)]
    pub status: Option<String>,
}

pub async fn list_unknowns(
    State(state): State<AppState>,
    Query(query): Query<UnknownsQuery>,
) -> ApiResult<Json<Value>> {
    let items = state.re.list_unknowns(query.status.as_deref()).await;
    Ok(Json(json!({ "unknowns": items })))
}

pub async fn create_unknown(
    State(state): State<AppState>,
    Json(body): Json<CreateUnknownInput>,
) -> ApiResult<Json<Value>> {
    let unk = state.re.create_unknown(body).await.map_err(map_re_err)?;
    Ok(Json(json!({ "unknown": unk })))
}

pub async fn update_unknown(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<UpdateUnknownInput>,
) -> ApiResult<Json<Value>> {
    let unk = state
        .re
        .update_unknown(&id, body)
        .await
        .map_err(map_re_err)?;
    Ok(Json(json!({ "unknown": unk })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RebuildPlanQuery {
    #[serde(default)]
    pub target_id: Option<String>,
}

pub async fn rebuild_plan(
    State(state): State<AppState>,
    Query(query): Query<RebuildPlanQuery>,
) -> ApiResult<Json<Value>> {
    let val = state
        .re
        .rebuild_plan(query.target_id.as_deref())
        .await
        .map_err(map_re_err)?;
    Ok(Json(val))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostEngineBody {
    pub engine: String,
    #[serde(default)]
    pub args: Vec<String>,
}

pub async fn run_host_engine(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<HostEngineBody>,
) -> ApiResult<Json<Value>> {
    let val = state
        .re
        .run_host_tool(Some(&id), &body.engine, &body.args)
        .await
        .map_err(map_re_err)?;
    Ok(Json(val))
}
