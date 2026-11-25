//! Git and GitHub API for the Git view.

use std::path::{Path, PathBuf};

use axum::extract::{Path as AxumPath, Query, State};
use axum::Json;
use futures::StreamExt;
use rcode_auth::credential::{CredentialRecord, Secret};
use rcode_git::repo;
use rcode_schema::llm::{LlmEvent, LlmMessage, LlmRequest};
use rcode_schema::session::ModelRef;
use rcode_schema::Config;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::api::{ApiError, ApiResult};
use crate::AppState;

fn repo_path(value: &str) -> ApiResult<PathBuf> {
    if value.trim().is_empty() {
        return Err(ApiError::bad_request("path is required"));
    }
    let path = Path::new(value);
    if !path.is_dir() {
        return Err(ApiError::not_found("repository directory not found"));
    }
    path.canonicalize()
        .map_err(|error| ApiError::bad_request(error.to_string()))
}

fn git_error(error: impl std::fmt::Display) -> ApiError {
    ApiError::bad_request(error.to_string())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PathQuery {
    pub path: String,
    #[serde(default)]
    pub staged: bool,
    #[serde(default)]
    pub file: Option<String>,
    #[serde(default)]
    pub limit: Option<usize>,
}

pub async fn status(Query(query): Query<PathQuery>) -> ApiResult<Json<Value>> {
    let path = repo_path(&query.path)?;
    let status = tokio::task::spawn_blocking(move || repo::status(&path))
        .await
        .map_err(|error| ApiError::bad_request(error.to_string()))?
        .map_err(git_error)?;
    Ok(Json(json!(status)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoverInput {
    pub root: String,
    #[serde(default)]
    pub depth: Option<usize>,
}

pub async fn discover(Json(body): Json<DiscoverInput>) -> ApiResult<Json<Value>> {
    let root = PathBuf::from(&body.root);
    if !root.is_dir() {
        return Err(ApiError::not_found("root directory not found"));
    }
    let depth = body.depth.unwrap_or(4).clamp(1, 10);
    let repos = tokio::task::spawn_blocking(move || repo::discover(&root, depth))
        .await
        .map_err(|error| ApiError::bad_request(error.to_string()))?;
    let infos: Vec<Value> = repos
        .into_iter()
        .filter_map(|path| repo::info(&path).ok())
        .map(|info| json!(info))
        .collect();
    Ok(Json(json!(infos)))
}

pub async fn log(Query(query): Query<PathQuery>) -> ApiResult<Json<Value>> {
    let path = repo_path(&query.path)?;
    let limit = query.limit.unwrap_or(60);
    let commits = tokio::task::spawn_blocking(move || repo::log(&path, limit))
        .await
        .map_err(|error| ApiError::bad_request(error.to_string()))?
        .map_err(git_error)?;
    Ok(Json(json!(commits)))
}

pub async fn branches(Query(query): Query<PathQuery>) -> ApiResult<Json<Value>> {
    let path = repo_path(&query.path)?;
    let branches = tokio::task::spawn_blocking(move || repo::branches(&path))
        .await
        .map_err(|error| ApiError::bad_request(error.to_string()))?
        .map_err(git_error)?;
    Ok(Json(json!(branches)))
}

pub async fn diff(Query(query): Query<PathQuery>) -> ApiResult<Json<Value>> {
    let path = repo_path(&query.path)?;
    let staged = query.staged;
    let file = query.file.clone();
    let diff = tokio::task::spawn_blocking(move || match file.as_deref() {
        Some(file) => repo::diff(&path, staged, Some(file)),
        None => repo::diff(&path, staged, None),
    })
    .await
    .map_err(|error| ApiError::bad_request(error.to_string()))?
    .map_err(git_error)?;
    Ok(Json(json!(diff)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesInput {
    pub path: String,
    #[serde(default)]
    pub files: Vec<String>,
}

pub async fn stage(Json(body): Json<FilesInput>) -> ApiResult<Json<Value>> {
    let path = repo_path(&body.path)?;
    repo::stage(&path, &body.files).await.map_err(git_error)?;
    Ok(Json(json!({"ok": true})))
}

pub async fn stage_all(Json(body): Json<FilesInput>) -> ApiResult<Json<Value>> {
    let path = repo_path(&body.path)?;
    repo::stage_all(&path).await.map_err(git_error)?;
    Ok(Json(json!({"ok": true})))
}

pub async fn unstage(Json(body): Json<FilesInput>) -> ApiResult<Json<Value>> {
    let path = repo_path(&body.path)?;
    repo::unstage(&path, &body.files).await.map_err(git_error)?;
    Ok(Json(json!({"ok": true})))
}

pub async fn unstage_all(Json(body): Json<FilesInput>) -> ApiResult<Json<Value>> {
    let path = repo_path(&body.path)?;
    repo::unstage_all(&path).await.map_err(git_error)?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscardInput {
    pub path: String,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub untracked: bool,
    #[serde(default)]
    pub confirm: bool,
}

pub async fn discard(Json(body): Json<DiscardInput>) -> ApiResult<Json<Value>> {
    if !body.confirm {
        return Err(ApiError::conflict("discard requires confirm: true"));
    }
    let path = repo_path(&body.path)?;
    repo::discard(&path, &body.files, body.untracked)
        .await
        .map_err(git_error)?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitInput {
    pub path: String,
    pub message: String,
    #[serde(default)]
    pub amend: bool,
}

pub async fn commit(Json(body): Json<CommitInput>) -> ApiResult<Json<Value>> {
    let path = repo_path(&body.path)?;
    let branch = repo::commit(&path, &body.message, body.amend)
        .await
        .map_err(git_error)?;
    Ok(Json(json!({"ok": true, "branch": branch})))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiMessageInput {
    pub path: String,
    pub model: Option<String>,
    #[serde(default)]
    pub session_id: Option<String>,
}

pub async fn ai_message(
    State(state): State<AppState>,
    Json(body): Json<AiMessageInput>,
) -> ApiResult<Json<Value>> {
    let path = repo_path(&body.path)?;
    let context = tokio::task::spawn_blocking(move || repo::commit_context(&path, 60_000))
        .await
        .map_err(|error| ApiError::bad_request(error.to_string()))?
        .map_err(git_error)?;
    let model = resolve_model(&state, body.model.as_deref())?;
    let adapter = state
        .engine
        .factory
        .build(&model)
        .map_err(|error| ApiError::bad_request(error.to_string()))?;
    let request = LlmRequest {
        provider_id: model.provider_id.clone(),
        model_id: model.model_id.clone(),
        variant: model.variant.clone(),
        system: Some(
            "You write Git commit messages. Output only the commit message: a Conventional \
             Commits subject at most 72 characters, then an optional short body. No fences, \
             no quotes, no explanation, no tool calls."
                .into(),
        ),
        messages: vec![LlmMessage::user(commit_prompt(&context))],
        tools: Vec::new(),
        temperature: Some(0.2),
        max_tokens: Some(500),
        reasoning: false,
        session_id: Some(
            body.session_id
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| format!("ses_{}", ulid::Ulid::new())),
        ),
        project_id: None,
    };
    let mut stream = adapter
        .stream(request, tokio_util::sync::CancellationToken::new())
        .await
        .map_err(|error| ApiError::bad_request(error.to_string()))?;
    let mut text = String::new();
    while let Some(event) = stream.next().await {
        match event.map_err(|error| ApiError::bad_request(error.to_string()))? {
            LlmEvent::TextDelta { text: delta } => text.push_str(&delta),
            LlmEvent::Finish { .. } => break,
            _ => {}
        }
    }
    let message = sanitize_message(&text);
    if message.is_empty() {
        return Err(ApiError::bad_request("the model returned an empty message"));
    }
    Ok(Json(json!({"message": message})))
}

fn resolve_model(state: &AppState, requested: Option<&str>) -> ApiResult<ModelRef> {
    if let Some(value) = requested.filter(|value| !value.trim().is_empty()) {
        return Config::parse_model_ref(value)
            .ok_or_else(|| ApiError::bad_request("model must be `provider/model`"));
    }
    let catalog = state
        .catalog
        .read()
        .map_err(|_| ApiError::bad_request("catalog lock"))?;
    let (provider_id, model_id) = catalog
        .models
        .providers
        .iter()
        .find(|(id, _)| id.as_str() == "opencode-go")
        .and_then(|(id, provider)| {
            provider
                .models
                .keys()
                .next()
                .map(|model| (id.clone(), model.clone()))
        })
        .or_else(|| {
            catalog.models.providers.iter().find_map(|(id, provider)| {
                provider
                    .models
                    .keys()
                    .next()
                    .map(|model| (id.clone(), model.clone()))
            })
        })
        .ok_or_else(|| ApiError::bad_request("no model configured"))?;
    Ok(ModelRef {
        provider_id,
        model_id,
        variant: None,
    })
}

fn commit_prompt(context: &Value) -> String {
    let files = context["files"]
        .as_array()
        .map(|files| {
            files
                .iter()
                .filter_map(|file| file.as_str())
                .map(|file| format!("- {file}"))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default();
    let subjects = context["subjects"]
        .as_array()
        .map(|subjects| {
            subjects
                .iter()
                .filter_map(|subject| subject.as_str())
                .map(|subject| format!("- {subject}"))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default();
    format!(
        "Write the commit message for these changes.\n\nBranch: {}\nUpstream: {}\nStaged: {}\n\nChanged files:\n{}\n\nRecent commit style:\n{}\n\nDiff:\n{}",
        context["branch"].as_str().unwrap_or("(detached)"),
        context["upstream"].as_str().unwrap_or("(none)"),
        context["staged"].as_bool().unwrap_or(false),
        if files.is_empty() { "- (none)" } else { &files },
        if subjects.is_empty() { "- (none)" } else { &subjects },
        context["patch"].as_str().unwrap_or("")
    )
}

fn sanitize_message(raw: &str) -> String {
    raw.replace("\r", "")
        .lines()
        .skip_while(|line| line.trim().is_empty() || line.trim_start().starts_with("```"))
        .collect::<Vec<_>>()
        .iter()
        .map(|line| line.trim_end())
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .trim_matches('"')
        .to_string()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullInput {
    pub path: String,
    #[serde(default)]
    pub mode: Option<String>,
}

pub async fn fetch(Json(body): Json<FilesInput>) -> ApiResult<Json<Value>> {
    let path = repo_path(&body.path)?;
    let output = repo::fetch(&path).await.map_err(git_error)?;
    Ok(Json(json!({"output": output})))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeInput {
    pub path: String,
    pub branch: String,
    #[serde(default)]
    pub directory: Option<String>,
    #[serde(default)]
    pub create_branch: bool,
}

#[derive(Deserialize)]
pub struct WorktreeRemoveInput {
    pub path: String,
    pub directory: String,
    #[serde(default)]
    pub force: bool,
}

pub async fn worktrees(Query(query): Query<PathQuery>) -> ApiResult<Json<Value>> {
    let path = repo_path(&query.path)?;
    let items = tokio::task::spawn_blocking(move || repo::worktrees(&path))
        .await
        .map_err(|error| ApiError::bad_request(error.to_string()))?
        .map_err(git_error)?;
    Ok(Json(json!(items)))
}

pub async fn worktree_add(Json(body): Json<WorktreeInput>) -> ApiResult<Json<Value>> {
    let path = repo_path(&body.path)?;
    let directory = repo::worktree_add(
        &path,
        body.directory.as_deref(),
        &body.branch,
        body.create_branch,
    )
    .await
    .map_err(git_error)?;
    Ok(Json(json!({"ok": true, "directory": directory})))
}

pub async fn worktree_remove(Json(body): Json<WorktreeRemoveInput>) -> ApiResult<Json<Value>> {
    let path = repo_path(&body.path)?;
    repo::worktree_remove(&path, &body.directory, body.force)
        .await
        .map_err(git_error)?;
    Ok(Json(json!({"ok": true})))
}

pub async fn pull(Json(body): Json<PullInput>) -> ApiResult<Json<Value>> {
    let path = repo_path(&body.path)?;
    let output = repo::pull(&path, body.mode.as_deref().unwrap_or("ff-only"))
        .await
        .map_err(git_error)?;
    Ok(Json(json!({"output": output})))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PushInput {
    pub path: String,
    #[serde(default)]
    pub branch: Option<String>,
    #[serde(default)]
    pub force_with_lease: bool,
    #[serde(default)]
    pub confirm: bool,
}

pub async fn push(Json(body): Json<PushInput>) -> ApiResult<Json<Value>> {
    if body.force_with_lease && !body.confirm {
        return Err(ApiError::conflict(
            "force-with-lease requires confirm: true",
        ));
    }
    let path = repo_path(&body.path)?;
    let branch = body
        .branch
        .or_else(|| repo::current_branch(&path))
        .ok_or_else(|| ApiError::bad_request("detached HEAD: choose a branch"))?;
    let output = repo::push(&path, &branch, body.force_with_lease)
        .await
        .map_err(git_error)?;
    Ok(Json(json!({"output": output})))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchInput {
    pub path: String,
    pub branch: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub start: Option<String>,
    #[serde(default)]
    pub checkout: bool,
    #[serde(default)]
    pub force: bool,
    #[serde(default)]
    pub no_ff: bool,
}

pub async fn checkout(Json(body): Json<BranchInput>) -> ApiResult<Json<Value>> {
    let path = repo_path(&body.path)?;
    let branch = body
        .branch
        .ok_or_else(|| ApiError::bad_request("branch is required"))?;
    let output = repo::checkout(&path, &branch).await.map_err(git_error)?;
    Ok(Json(json!({"output": output})))
}

pub async fn branch_create(Json(body): Json<BranchInput>) -> ApiResult<Json<Value>> {
    let path = repo_path(&body.path)?;
    let name = body
        .name
        .ok_or_else(|| ApiError::bad_request("name is required"))?;
    let output = repo::branch_create(&path, &name, body.start.as_deref(), body.checkout)
        .await
        .map_err(git_error)?;
    Ok(Json(json!({"output": output})))
}

pub async fn branch_delete(Json(body): Json<BranchInput>) -> ApiResult<Json<Value>> {
    let path = repo_path(&body.path)?;
    let name = body
        .name
        .ok_or_else(|| ApiError::bad_request("name is required"))?;
    let output = repo::branch_delete(&path, &name, body.force)
        .await
        .map_err(git_error)?;
    Ok(Json(json!({"output": output})))
}

pub async fn merge(Json(body): Json<BranchInput>) -> ApiResult<Json<Value>> {
    let path = repo_path(&body.path)?;
    let name = body
        .name
        .ok_or_else(|| ApiError::bad_request("name is required"))?;
    let output = repo::merge(&path, &name, body.no_ff)
        .await
        .map_err(git_error)?;
    Ok(Json(json!({"output": output})))
}

pub async fn rebase(Json(body): Json<BranchInput>) -> ApiResult<Json<Value>> {
    let path = repo_path(&body.path)?;
    let name = body
        .name
        .ok_or_else(|| ApiError::bad_request("name is required"))?;
    let output = repo::rebase(&path, &name).await.map_err(git_error)?;
    Ok(Json(json!({"output": output})))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StashInput {
    pub path: String,
    #[serde(default)]
    pub action: String,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub reference: Option<String>,
    #[serde(default)]
    pub untracked: bool,
}

pub async fn stash(Json(body): Json<StashInput>) -> ApiResult<Json<Value>> {
    let path = repo_path(&body.path)?;
    let output = match body.action.as_str() {
        "list" => {
            let list = repo::stash_list(&path).map_err(git_error)?;
            return Ok(Json(json!({"stashes": list})));
        }
        "push" => repo::stash_push(&path, body.message.as_deref().unwrap_or(""), body.untracked)
            .await
            .map_err(git_error)?,
        "pop" | "apply" | "drop" => {
            repo::stash_action(&path, &body.action, body.reference.as_deref())
                .await
                .map_err(git_error)?
        }
        other => {
            return Err(ApiError::bad_request(format!(
                "unknown stash action {other}"
            )))
        }
    };
    Ok(Json(json!({"output": output})))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TagInput {
    pub path: String,
    #[serde(default)]
    pub action: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub reference: Option<String>,
}

pub async fn tags(Json(body): Json<TagInput>) -> ApiResult<Json<Value>> {
    let path = repo_path(&body.path)?;
    match body.action.as_str() {
        "list" => Ok(Json(json!({"tags": repo::tags(&path).map_err(git_error)?}))),
        "create" => {
            let name = body
                .name
                .ok_or_else(|| ApiError::bad_request("name is required"))?;
            let output = repo::tag_create(
                &path,
                &name,
                body.message.as_deref().unwrap_or(""),
                body.reference.as_deref(),
            )
            .await
            .map_err(git_error)?;
            Ok(Json(json!({"output": output})))
        }
        "delete" => {
            let name = body
                .name
                .ok_or_else(|| ApiError::bad_request("name is required"))?;
            let output = repo::tag_delete(&path, &name).await.map_err(git_error)?;
            Ok(Json(json!({"output": output})))
        }
        "push" => {
            let name = body
                .name
                .ok_or_else(|| ApiError::bad_request("name is required"))?;
            let output = repo::tag_push(&path, &name).await.map_err(git_error)?;
            Ok(Json(json!({"output": output})))
        }
        other => Err(ApiError::bad_request(format!("unknown tag action {other}"))),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationInput {
    pub path: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub files: Vec<String>,
}

pub async fn abort(Json(body): Json<OperationInput>) -> ApiResult<Json<Value>> {
    let path = repo_path(&body.path)?;
    let output = repo::abort_operation(&path, &body.kind)
        .await
        .map_err(git_error)?;
    Ok(Json(json!({"output": output})))
}

pub async fn resolve(Json(body): Json<OperationInput>) -> ApiResult<Json<Value>> {
    let path = repo_path(&body.path)?;
    repo::resolve_conflict(&path, &body.files)
        .await
        .map_err(git_error)?;
    Ok(Json(json!({"ok": true})))
}

pub async fn projects(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let projects = state.store.list_projects().map_err(ApiError::from)?;
    let mut result = Vec::new();
    for project in projects {
        let path = PathBuf::from(&project.worktree);
        if let Ok(Ok(status)) = tokio::task::spawn_blocking(move || repo::status(&path)).await {
            result.push(json!({
                "projectId": project.id.to_string(),
                "name": project.name,
                "path": status.path,
                "branch": status.branch,
                "ahead": status.ahead,
                "behind": status.behind,
                "state": status.state,
                "dirty": status.dirty,
                "github": status.github,
            }));
        }
    }
    Ok(Json(json!(result)))
}

// ------------------------------------------------------------------ github

fn github_client(state: &AppState) -> rcode_git::GithubClient {
    let token = state
        .credentials
        .as_ref()
        .and_then(|credentials| credentials.load("github").ok().flatten())
        .map(|record| record.secret.access_token)
        .or_else(|| std::env::var("GITHUB_TOKEN").ok())
        .or_else(|| std::env::var("GH_TOKEN").ok());
    rcode_git::GithubClient::new(token)
}

pub async fn github_status(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let client = github_client(&state);
    Ok(Json(json!(client.status().await)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoQuery {
    pub repo: String,
    #[serde(default)]
    pub state: Option<String>,
}

pub async fn github_pulls(
    State(state): State<AppState>,
    Query(query): Query<RepoQuery>,
) -> ApiResult<Json<Value>> {
    let client = github_client(&state);
    let pulls = client
        .pulls(&query.repo, query.state.as_deref().unwrap_or("open"))
        .await
        .map_err(git_error)?;
    Ok(Json(json!(pulls)))
}

pub async fn github_issues(
    State(state): State<AppState>,
    Query(query): Query<RepoQuery>,
) -> ApiResult<Json<Value>> {
    let client = github_client(&state);
    let issues = client
        .issues(&query.repo, query.state.as_deref().unwrap_or("open"))
        .await
        .map_err(git_error)?;
    Ok(Json(json!(issues)))
}

pub async fn github_releases(
    State(state): State<AppState>,
    Query(query): Query<RepoQuery>,
) -> ApiResult<Json<Value>> {
    let client = github_client(&state);
    let releases = client.releases(&query.repo).await.map_err(git_error)?;
    Ok(Json(json!(releases)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullCreate {
    pub repo: String,
    pub title: String,
    #[serde(default)]
    pub body: String,
    pub head: String,
    pub base: String,
}

pub async fn github_create_pull(
    State(state): State<AppState>,
    Json(body): Json<PullCreate>,
) -> ApiResult<Json<Value>> {
    let client = github_client(&state);
    let pull = client
        .create_pull(&body.repo, &body.title, &body.body, &body.head, &body.base)
        .await
        .map_err(git_error)?;
    Ok(Json(json!(pull)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullAction {
    pub repo: String,
    #[serde(default)]
    pub action: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub event: Option<String>,
    #[serde(default)]
    pub method: Option<String>,
}

pub async fn github_pull_action(
    State(state): State<AppState>,
    AxumPath(number): AxumPath<u64>,
    Json(body): Json<PullAction>,
) -> ApiResult<Json<Value>> {
    let client = github_client(&state);
    match body.action.as_str() {
        "comment" => client
            .comment_pull(&body.repo, number, &body.body)
            .await
            .map_err(git_error)?,
        "review" => client
            .review_pull(
                &body.repo,
                number,
                body.event.as_deref().unwrap_or("COMMENT"),
                &body.body,
            )
            .await
            .map_err(git_error)?,
        "merge" => client
            .merge_pull(
                &body.repo,
                number,
                body.method.as_deref().unwrap_or("merge"),
            )
            .await
            .map_err(git_error)?,
        other => return Err(ApiError::bad_request(format!("unknown PR action {other}"))),
    }
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenInput {
    pub token: String,
}

pub async fn github_token(
    State(state): State<AppState>,
    Json(body): Json<TokenInput>,
) -> ApiResult<Json<Value>> {
    let token = body.token.trim().to_string();
    if token.is_empty() {
        return Err(ApiError::bad_request("token is empty"));
    }
    let credentials = state
        .credentials
        .as_ref()
        .ok_or_else(|| ApiError::bad_request("credential storage is unavailable"))?;
    let record = CredentialRecord {
        id: format!("cred_{}", ulid::Ulid::new()),
        integration_id: "github".into(),
        label: "GitHub token".into(),
        method_id: Some("pat".into()),
        active: true,
        secret: Secret {
            access_token: token,
            refresh_token: None,
            expires_at: None,
            org_id: None,
            org_name: None,
            server: None,
        },
    };
    credentials
        .save(&record)
        .map_err(|error| ApiError::bad_request(error.to_string()))?;
    Ok(Json(json!({"ok": true})))
}
