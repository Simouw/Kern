//! Provider login from the local UI: OpenCode Console device flow.
//!
//! The device code never leaves the server; the UI receives only the user code,
//! verification URL and polling interval. Tokens are stored through the same
//! credential manager as the CLI.

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use rcode_auth::console::finish_login;
use rcode_auth::{ConsoleClient, CredentialManager, CredentialRecord, Secret};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::Mutex;

use crate::api::{ApiError, ApiResult};
use crate::AppState;

#[derive(Clone)]
pub struct PendingDevice {
    pub device_code: String,
    pub server: String,
    pub interval: u64,
    pub expires_at: i64,
}

pub type DeviceFlows = Arc<Mutex<HashMap<String, PendingDevice>>>;

/// The console returns an absolute path (`/console/device?...`) that must be
/// resolved against the console origin, never against the local R-Code server.
fn absolute_verification(server: &str, uri: &str) -> String {
    if uri.starts_with("http://") || uri.starts_with("https://") {
        return uri.to_string();
    }
    if uri.starts_with('/') {
        if let Some((scheme, rest)) = server.split_once("://") {
            let host = rest.split('/').next().unwrap_or(rest);
            return format!("{scheme}://{host}{uri}");
        }
    }
    format!(
        "{}/{}",
        server.trim_end_matches('/'),
        uri.trim_start_matches('/')
    )
}

fn manager(state: &AppState) -> Result<&Arc<CredentialManager>, ApiError> {
    state.credentials.as_ref().ok_or_else(|| {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "credential storage is unavailable (no keyring or vault passphrase)",
        )
    })
}

pub async fn list(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let Some(credentials) = &state.credentials else {
        return Ok(Json(json!({"connected": false, "credentials": []})));
    };
    let metas = credentials.list()?;
    let credentials: Vec<Value> = metas
        .into_iter()
        .map(|meta| {
            json!({
                "id": meta.id,
                "integrationID": meta.integration_id,
                "label": meta.label,
                "method": meta.method_id,
                "active": meta.active,
                "org": meta.metadata.get("orgName").cloned().unwrap_or(Value::Null),
            })
        })
        .collect();
    Ok(Json(
        json!({"connected": !credentials.is_empty(), "credentials": credentials}),
    ))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartDevice {
    #[serde(default)]
    pub server: Option<String>,
}

pub async fn start_device(
    State(state): State<AppState>,
    Json(body): Json<StartDevice>,
) -> ApiResult<Json<Value>> {
    manager(&state)?;
    let server = body
        .server
        .unwrap_or_else(|| rcode_provider::catalog::console::DEFAULT_SERVER.to_string());
    let client = ConsoleClient::new(server.clone());
    let code = client.request_device_code().await?;
    let id = ulid::Ulid::new().to_string();
    let expires_at = rcode_schema::now_ms() + (code.expires_in as i64 * 1000);
    state.device_flows.lock().await.insert(
        id.clone(),
        PendingDevice {
            device_code: code.device_code,
            server: server.clone(),
            interval: code.interval.max(1),
            expires_at,
        },
    );
    Ok(Json(json!({
        "id": id,
        "userCode": code.user_code,
        "verificationUri": absolute_verification(&server, &code.verification_uri_complete),
        "expiresIn": code.expires_in,
        "interval": code.interval.max(1),
        "server": server,
    })))
}

pub async fn poll_device(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let credentials = manager(&state)?;
    let flow = {
        let flows = state.device_flows.lock().await;
        flows.get(&id).cloned()
    };
    let Some(flow) = flow else {
        return Err(ApiError::not_found("unknown or expired device flow"));
    };
    if rcode_schema::now_ms() > flow.expires_at {
        state.device_flows.lock().await.remove(&id);
        return Err(ApiError::bad_request("device code expired; start again"));
    }
    let client = ConsoleClient::new(flow.server.clone());
    match client.poll_device(&flow.device_code).await {
        Ok(rcode_auth::PollOutcome::Pending) => Ok(Json(
            json!({"status": "pending", "interval": flow.interval}),
        )),
        Ok(rcode_auth::PollOutcome::SlowDown) => {
            let interval = flow.interval + 5;
            if let Some(entry) = state.device_flows.lock().await.get_mut(&id) {
                entry.interval = interval;
            }
            Ok(Json(json!({"status": "pending", "interval": interval})))
        }
        Ok(rcode_auth::PollOutcome::Token(token)) => {
            let (email, org, secret) = finish_login(&client, token, &flow.server).await;
            let label = email.unwrap_or_else(|| "OpenCode Console account".to_string());
            let record = CredentialRecord {
                id: format!("opencode-{}", ulid::Ulid::new()),
                integration_id: "opencode".into(),
                label: label.clone(),
                method_id: Some("device".into()),
                active: true,
                secret,
            };
            credentials.save(&record)?;
            state.device_flows.lock().await.remove(&id);
            Ok(Json(json!({
                "status": "connected",
                "label": label,
                "org": org,
            })))
        }
        Err(error) => {
            state.device_flows.lock().await.remove(&id);
            Err(ApiError::bad_request(error.to_string()))
        }
    }
}

pub async fn logout(
    State(state): State<AppState>,
    Path(integration): Path<String>,
) -> ApiResult<Json<Value>> {
    let credentials = manager(&state)?;
    let metas = credentials.list()?;
    let mut removed = 0;
    for meta in metas {
        if meta.integration_id == integration {
            credentials.remove(&meta.id)?;
            removed += 1;
        }
    }
    Ok(Json(json!({"removed": removed})))
}

/// Stores a service-account key supplied by the user.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreKey {
    pub integration_id: Option<String>,
    pub label: Option<String>,
    pub key: String,
    #[serde(default)]
    pub server: Option<String>,
}

pub async fn store_key(
    State(state): State<AppState>,
    Json(body): Json<StoreKey>,
) -> ApiResult<Json<Value>> {
    let credentials = manager(&state)?;
    if body.key.trim().is_empty() {
        return Err(ApiError::bad_request("key is empty"));
    }
    let integration = body.integration_id.unwrap_or_else(|| "opencode".into());
    let record = CredentialRecord {
        id: format!("{integration}-{}", ulid::Ulid::new()),
        integration_id: integration,
        label: body.label.unwrap_or_else(|| "API key".into()),
        method_id: Some("key".into()),
        active: true,
        secret: Secret {
            access_token: body.key,
            refresh_token: None,
            expires_at: None,
            org_id: None,
            org_name: None,
            server: body.server,
        },
    };
    credentials.save(&record)?;
    Ok(Json(json!({"stored": true, "id": record.id})))
}
