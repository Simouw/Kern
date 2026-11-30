//! OAuth flow for remote MCP servers. The browser is sent to the authorization
//! server; a one-shot loopback listener receives the authorization code, the
//! server exchanges it with PKCE and stores the token in the credential vault.

use std::collections::HashMap;
use std::time::Duration;

use axum::extract::{Query, State};
use axum::Json;
use kern_auth::credential::{CredentialRecord, Secret};
use kern_auth::oauth;
use kern_schema::McpServerConfig;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use crate::api::{ApiError, ApiResult};
use crate::AppState;

#[derive(Deserialize)]
pub struct ServerQuery {
    pub server: String,
}

fn status_value(status: &str, url: Option<String>, message: Option<String>) -> Value {
    json!({"status": status, "url": url, "message": message})
}

async fn set_status(state: &AppState, server: &str, value: Value) {
    state
        .mcp_oauth
        .lock()
        .await
        .insert(server.to_string(), value);
}

fn remote_config(state: &AppState, server: &str) -> ApiResult<(String, bool)> {
    let config = state.config.read().map_err(|_| {
        ApiError::new(
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "config unavailable",
        )
    })?;
    match config.mcp.servers.get(server) {
        Some(McpServerConfig::Remote {
            url,
            oauth,
            enabled,
            ..
        }) => {
            if !enabled {
                return Err(ApiError::bad_request("MCP server is disabled"));
            }
            Ok((url.clone(), *oauth))
        }
        Some(McpServerConfig::Local { .. }) => Err(ApiError::bad_request(
            "OAuth is only available for remote MCP servers",
        )),
        None => Err(ApiError::not_found("MCP server not found")),
    }
}

pub async fn start(
    State(state): State<AppState>,
    Json(query): Json<ServerQuery>,
) -> ApiResult<Json<Value>> {
    if state.credentials.is_none() {
        return Err(ApiError::bad_request("credential storage is unavailable"));
    }
    let (url, oauth_enabled) = remote_config(&state, &query.server)?;
    if !oauth_enabled {
        return Err(ApiError::bad_request(
            "this MCP server is not configured with oauth=true",
        ));
    }
    set_status(
        &state,
        &query.server,
        status_value(
            "pending",
            None,
            Some("Discovering the OAuth server…".into()),
        ),
    )
    .await;
    let server = query.server.clone();
    tokio::spawn(async move {
        if let Err(error) = run_flow(state.clone(), &server, &url).await {
            set_status(
                &state,
                &server,
                status_value("error", None, Some(error.to_string())),
            )
            .await;
        }
    });
    Ok(Json(json!({"started": true})))
}

pub async fn status(
    State(state): State<AppState>,
    Query(query): Query<ServerQuery>,
) -> ApiResult<Json<Value>> {
    if let Some(value) = state.mcp_oauth.lock().await.get(&query.server).cloned() {
        return Ok(Json(value));
    }
    let connected = state
        .credentials
        .as_ref()
        .and_then(|credentials| {
            credentials
                .load(&format!("mcp:{}", query.server))
                .ok()
                .flatten()
        })
        .is_some();
    Ok(Json(status_value(
        if connected { "connected" } else { "idle" },
        None,
        None,
    )))
}

pub async fn disconnect(
    State(state): State<AppState>,
    Json(query): Json<ServerQuery>,
) -> ApiResult<Json<Value>> {
    let Some(credentials) = &state.credentials else {
        return Err(ApiError::bad_request("credential storage is unavailable"));
    };
    if let Some(record) = credentials.load(&format!("mcp:{}", query.server))? {
        credentials.remove(&record.id)?;
    }
    set_status(&state, &query.server, status_value("idle", None, None)).await;
    Ok(Json(json!({"ok": true})))
}

pub async fn builtin() -> Json<Value> {
    let info = kern_mcp::internal::builtin_mcp_info(None);
    Json(serde_json::to_value(info).unwrap_or_else(|_| json!({"name": "kern-internal"})))
}

async fn run_flow(state: AppState, server: &str, resource: &str) -> anyhow::Result<()> {
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()?;
    let metadata = oauth::discover(&http, resource).await?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    let redirect = format!("http://127.0.0.1:{port}/callback");
    let registration = oauth::register(&http, &metadata, &redirect).await?;
    let (verifier, challenge) = oauth::pkce();
    let oauth_state = oauth::random_state();
    let url = oauth::authorization_url(
        &metadata,
        &registration.client_id,
        &redirect,
        &oauth_state,
        &challenge,
        resource,
    )?;
    set_status(
        &state,
        server,
        status_value(
            "pending",
            Some(url),
            Some("Waiting for authorization…".into()),
        ),
    )
    .await;

    let code = wait_for_callback(listener, &oauth_state).await?;
    let tokens = oauth::exchange_code(
        &http,
        &metadata,
        &registration.client_id,
        registration.client_secret.as_deref(),
        &code,
        &redirect,
        &verifier,
        resource,
    )
    .await?;
    let credentials = state
        .credentials
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("credential storage is unavailable"))?;
    let integration = format!("mcp:{server}");
    if let Some(previous) = credentials.load(&integration)? {
        let _ = credentials.remove(&previous.id);
    }
    credentials.save(&CredentialRecord {
        id: format!("mcp-oauth-{}-{}", server, ulid::Ulid::new()),
        integration_id: integration,
        label: format!("MCP OAuth · {server}"),
        method_id: Some("oauth".into()),
        active: true,
        secret: Secret {
            access_token: tokens.access_token,
            refresh_token: tokens.refresh_token,
            expires_at: tokens.expires_at,
            org_id: None,
            org_name: None,
            server: Some(resource.to_string()),
        },
    })?;
    state.store.kv_set(
        &format!("mcp_oauth:{server}"),
        &json!({
            "clientId": registration.client_id,
            "clientSecret": registration.client_secret,
            "tokenEndpoint": metadata.token_endpoint,
            "resource": resource,
        }),
    )?;
    set_status(&state, server, status_value("connected", None, None)).await;
    Ok(())
}

async fn wait_for_callback(listener: TcpListener, expected_state: &str) -> anyhow::Result<String> {
    let (mut socket, _) = tokio::time::timeout(Duration::from_secs(180), listener.accept())
        .await
        .map_err(|_| anyhow::anyhow!("authorization timed out"))??;
    let mut buffer = vec![0u8; 8192];
    let read = tokio::time::timeout(Duration::from_secs(10), socket.read(&mut buffer))
        .await
        .map_err(|_| anyhow::anyhow!("authorization callback timed out"))??;
    let request = String::from_utf8_lossy(&buffer[..read]);
    let target = request
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("");
    let query = target.split_once('?').map(|(_, query)| query).unwrap_or("");
    let params: HashMap<String, String> = url::form_urlencoded::parse(query.as_bytes())
        .into_owned()
        .collect();
    let response = if params.contains_key("error") {
        let error = params.get("error").cloned().unwrap_or_default();
        let description = params.get("error_description").cloned().unwrap_or_default();
        format!(
            "<h2>Kern could not connect this MCP server.</h2><p>{} {}</p>",
            html(&error),
            html(&description)
        )
    } else if params.get("state").map(String::as_str) != Some(expected_state) {
        "<h2>Invalid OAuth state.</h2><p>Close this tab and try again.</p>".to_string()
    } else {
        "<h2>MCP connected.</h2><p>You can close this tab and return to Kern.</p>".to_string()
    };
    let page = format!(
        "<!doctype html><meta charset=\"utf-8\"><title>Kern MCP OAuth</title>\
         <style>body{{background:#0a0b0d;color:#f5f5f7;font:14px system-ui;padding:48px;max-width:640px;margin:auto}}</style>{response}"
    );
    let header = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: text/html; charset=utf-8\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        page.len()
    );
    let _ = socket.write_all(header.as_bytes()).await;
    let _ = socket.write_all(page.as_bytes()).await;
    if let Some(error) = params.get("error") {
        return Err(oauth::OAuthError::Denied(error.clone()).into());
    }
    if params.get("state").map(String::as_str) != Some(expected_state) {
        return Err(anyhow::anyhow!("invalid OAuth state"));
    }
    params
        .get("code")
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("authorization callback has no code"))
}

fn html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
