use std::collections::HashMap;

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use rcode_auth::oauth;
use serde_json::{json, Value};

async fn protected(State(base): State<String>) -> Json<Value> {
    Json(json!({"authorization_servers": [base]}))
}

async fn metadata(State(base): State<String>) -> Json<Value> {
    Json(json!({
        "issuer": base,
        "authorization_endpoint": format!("{base}/authorize"),
        "token_endpoint": format!("{base}/token"),
        "registration_endpoint": format!("{base}/register"),
        "scopes_supported": ["mcp"]
    }))
}

async fn register(Json(body): Json<Value>) -> Json<Value> {
    assert_eq!(body["client_name"], "Kern");
    Json(json!({"client_id": "client-1"}))
}

async fn token(Form(form): Form<HashMap<String, String>>) -> Json<Value> {
    assert!(form
        .get("resource")
        .map(String::as_str)
        .is_some_and(|value| value.ends_with("/mcp")));
    if form.get("grant_type").map(String::as_str) == Some("refresh_token") {
        return Json(json!({"access_token": "refreshed", "expires_in": 3600}));
    }
    assert_eq!(form.get("code").map(String::as_str), Some("code-1"));
    assert_eq!(
        form.get("code_verifier").map(String::as_str),
        Some("verifier")
    );
    Json(json!({
        "access_token": "token-1",
        "refresh_token": "refresh-1",
        "expires_in": 3600
    }))
}

#[tokio::test]
async fn discovers_registers_and_exchanges_an_oauth_code() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let base = format!("http://{}", listener.local_addr().expect("addr"));
    let app = Router::new()
        .route("/.well-known/oauth-protected-resource", get(protected))
        .route("/.well-known/oauth-authorization-server", get(metadata))
        .route("/register", post(register))
        .route("/token", post(token))
        .with_state(base.clone());
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let http = reqwest::Client::new();
    let resource = format!("{base}/mcp");
    let server = oauth::discover(&http, &resource).await.expect("discover");
    assert_eq!(server.token_endpoint, format!("{base}/token"));
    let registration = oauth::register(&http, &server, "http://127.0.0.1:4444/callback")
        .await
        .expect("register");
    assert_eq!(registration.client_id, "client-1");

    let url = oauth::authorization_url(
        &server,
        &registration.client_id,
        "http://127.0.0.1:4444/callback",
        "state",
        "challenge",
        &resource,
    )
    .expect("url");
    assert!(url.starts_with(&format!("{base}/authorize")));

    let tokens = oauth::exchange_code(
        &http,
        &server,
        &registration.client_id,
        None,
        "code-1",
        "http://127.0.0.1:4444/callback",
        "verifier",
        &resource,
    )
    .await
    .expect("exchange");
    assert_eq!(tokens.access_token, "token-1");
    assert_eq!(tokens.refresh_token.as_deref(), Some("refresh-1"));
    assert!(tokens.expires_at.is_some());

    let refreshed = oauth::refresh(
        &http,
        &server,
        &registration.client_id,
        None,
        "refresh-1",
        &resource,
    )
    .await
    .expect("refresh");
    assert_eq!(refreshed.access_token, "refreshed");
}
