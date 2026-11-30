//! OAuth 2.0 discovery, dynamic registration and PKCE flow used by remote MCP
//! servers. Tokens are stored through `CredentialManager`; nothing here logs a
//! secret.

use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use url::Url;

#[derive(Debug, thiserror::Error)]
pub enum OAuthError {
    #[error("http: {0}")]
    Http(#[from] reqwest::Error),
    #[error("oauth: {0}")]
    Invalid(String),
    #[error("authorization was refused: {0}")]
    Denied(String),
}

pub type Result<T> = std::result::Result<T, OAuthError>;

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ProtectedResource {
    #[serde(default)]
    pub authorization_servers: Vec<String>,
    #[serde(default)]
    pub scopes_supported: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct AuthorizationServer {
    #[serde(default)]
    pub issuer: Option<String>,
    #[serde(default)]
    pub authorization_endpoint: String,
    #[serde(default)]
    pub token_endpoint: String,
    #[serde(default)]
    pub registration_endpoint: Option<String>,
    #[serde(default)]
    pub scopes_supported: Vec<String>,
    #[serde(default)]
    pub code_challenge_methods_supported: Vec<String>,
    #[serde(default)]
    pub token_endpoint_auth_methods_supported: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClientRegistration {
    pub client_id: String,
    #[serde(default)]
    pub client_secret: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tokens {
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub expires_at: Option<i64>,
    #[serde(default)]
    pub scope: Option<String>,
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs() as i64)
        .unwrap_or(0)
}

pub fn random_state() -> String {
    let mut bytes = [0u8; 24];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

pub fn pkce() -> (String, String) {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    let verifier = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes);
    let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .encode(Sha256::digest(verifier.as_bytes()));
    (verifier, challenge)
}

fn origin(url: &str) -> Result<Url> {
    let parsed = Url::parse(url).map_err(|error| OAuthError::Invalid(error.to_string()))?;
    let mut base = parsed.clone();
    base.set_path("");
    base.set_query(None);
    base.set_fragment(None);
    Ok(base)
}

pub async fn discover(http: &reqwest::Client, resource: &str) -> Result<AuthorizationServer> {
    let base = origin(resource)?;
    let protected_url = base
        .join("/.well-known/oauth-protected-resource")
        .map_err(|error| OAuthError::Invalid(error.to_string()))?;
    let response = http
        .get(protected_url.clone())
        .header("accept", "application/json")
        .send()
        .await?;
    if !response.status().is_success() {
        return Err(OAuthError::Invalid(format!(
            "protected resource metadata returned HTTP {}",
            response.status()
        )));
    }
    let protected: ProtectedResource = response.json().await?;
    let issuer = protected
        .authorization_servers
        .first()
        .ok_or_else(|| OAuthError::Invalid("no authorization server advertised".into()))?;
    let issuer_url = Url::parse(issuer).map_err(|error| OAuthError::Invalid(error.to_string()))?;
    let metadata_url = issuer_url
        .join("/.well-known/oauth-authorization-server")
        .map_err(|error| OAuthError::Invalid(error.to_string()))?;
    let metadata = http
        .get(metadata_url.clone())
        .header("accept", "application/json")
        .send()
        .await?;
    let metadata = if metadata.status().is_success() {
        metadata
    } else {
        let fallback = issuer_url
            .join("/.well-known/openid-configuration")
            .map_err(|error| OAuthError::Invalid(error.to_string()))?;
        http.get(fallback)
            .header("accept", "application/json")
            .send()
            .await?
    };
    if !metadata.status().is_success() {
        return Err(OAuthError::Invalid(format!(
            "authorization server metadata returned HTTP {}",
            metadata.status()
        )));
    }
    let mut server: AuthorizationServer = metadata.json().await?;
    if server.authorization_endpoint.is_empty() || server.token_endpoint.is_empty() {
        return Err(OAuthError::Invalid(
            "authorization server metadata is missing endpoints".into(),
        ));
    }
    if server.scopes_supported.is_empty() {
        server.scopes_supported = protected.scopes_supported;
    }
    Ok(server)
}

pub async fn register(
    http: &reqwest::Client,
    server: &AuthorizationServer,
    redirect_uri: &str,
) -> Result<ClientRegistration> {
    let endpoint = server.registration_endpoint.as_deref().ok_or_else(|| {
        OAuthError::Invalid("server does not support dynamic registration".into())
    })?;
    let response = http
        .post(endpoint)
        .header("accept", "application/json")
        .json(&serde_json::json!({
            "client_name": "Kern",
            "redirect_uris": [redirect_uri],
            "grant_types": ["authorization_code", "refresh_token"],
            "response_types": ["code"],
            "token_endpoint_auth_method": "none",
        }))
        .send()
        .await?;
    if !response.status().is_success() {
        return Err(OAuthError::Invalid(format!(
            "client registration returned HTTP {}",
            response.status()
        )));
    }
    let registration: ClientRegistration = response.json().await?;
    if registration.client_id.is_empty() {
        return Err(OAuthError::Invalid(
            "registration returned no client_id".into(),
        ));
    }
    Ok(registration)
}

pub fn authorization_url(
    server: &AuthorizationServer,
    client_id: &str,
    redirect_uri: &str,
    state: &str,
    challenge: &str,
    resource: &str,
) -> Result<String> {
    let mut url = Url::parse(&server.authorization_endpoint)
        .map_err(|error| OAuthError::Invalid(error.to_string()))?;
    {
        let mut query = url.query_pairs_mut();
        query.append_pair("response_type", "code");
        query.append_pair("client_id", client_id);
        query.append_pair("redirect_uri", redirect_uri);
        query.append_pair("state", state);
        query.append_pair("code_challenge", challenge);
        query.append_pair("code_challenge_method", "S256");
        query.append_pair("resource", resource);
        if let Some(scope) = server.scopes_supported.first() {
            query.append_pair("scope", scope);
        }
    }
    Ok(url.to_string())
}

async fn token_request(
    http: &reqwest::Client,
    server: &AuthorizationServer,
    form: &[(&str, String)],
    client_secret: Option<&str>,
) -> Result<Tokens> {
    let mut request = http
        .post(&server.token_endpoint)
        .header("accept", "application/json")
        .form(form);
    if let Some(secret) = client_secret {
        request = request.basic_auth(
            form.first()
                .map(|(_, value)| value)
                .unwrap_or(&String::new()),
            Some(secret),
        );
    }
    let response = request.send().await?;
    if !response.status().is_success() {
        let text = response.text().await.unwrap_or_default();
        return Err(OAuthError::Invalid(format!(
            "token endpoint returned HTTP: {text}"
        )));
    }
    let value: serde_json::Value = response.json().await?;
    let access = value
        .get("access_token")
        .and_then(|value| value.as_str())
        .ok_or_else(|| OAuthError::Invalid("token response has no access_token".into()))?
        .to_string();
    let expires_at = value
        .get("expires_in")
        .and_then(|value| value.as_i64())
        .map(|seconds| now() + seconds - 30);
    Ok(Tokens {
        access_token: access,
        refresh_token: value
            .get("refresh_token")
            .and_then(|value| value.as_str())
            .map(ToOwned::to_owned),
        expires_at,
        scope: value
            .get("scope")
            .and_then(|value| value.as_str())
            .map(ToOwned::to_owned),
    })
}

#[allow(clippy::too_many_arguments)]
pub async fn exchange_code(
    http: &reqwest::Client,
    server: &AuthorizationServer,
    client_id: &str,
    client_secret: Option<&str>,
    code: &str,
    redirect_uri: &str,
    verifier: &str,
    resource: &str,
) -> Result<Tokens> {
    token_request(
        http,
        server,
        &[
            ("grant_type", "authorization_code".into()),
            ("code", code.into()),
            ("redirect_uri", redirect_uri.into()),
            ("client_id", client_id.into()),
            ("code_verifier", verifier.into()),
            ("resource", resource.into()),
        ],
        client_secret,
    )
    .await
}

pub async fn refresh(
    http: &reqwest::Client,
    server: &AuthorizationServer,
    client_id: &str,
    client_secret: Option<&str>,
    refresh_token: &str,
    resource: &str,
) -> Result<Tokens> {
    token_request(
        http,
        server,
        &[
            ("grant_type", "refresh_token".into()),
            ("refresh_token", refresh_token.into()),
            ("client_id", client_id.into()),
            ("resource", resource.into()),
        ],
        client_secret,
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_is_s256_and_url_safe() {
        let (verifier, challenge) = pkce();
        assert!(verifier.len() >= 43);
        assert!(!challenge.contains('='));
        assert!(!verifier.contains('='));
        assert!(!challenge.contains('+'));
        assert!(!challenge.contains('/'));
    }

    #[test]
    fn authorization_url_contains_pkce_and_resource() {
        let server = AuthorizationServer {
            authorization_endpoint: "https://auth.example/authorize".into(),
            token_endpoint: "https://auth.example/token".into(),
            scopes_supported: vec!["mcp".into()],
            ..Default::default()
        };
        let url = authorization_url(
            &server,
            "client",
            "http://127.0.0.1:1234/callback",
            "state",
            "challenge",
            "https://mcp.example/mcp",
        )
        .expect("url");
        assert!(url.contains("code_challenge=challenge"));
        assert!(url.contains("code_challenge_method=S256"));
        assert!(url.contains("resource=https%3A%2F%2Fmcp.example%2Fmcp"));
        assert!(url.contains("scope=mcp"));
    }
}
