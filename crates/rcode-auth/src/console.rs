use std::collections::BTreeMap;
use std::time::Duration;

use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::credential::Secret;

pub const DEFAULT_SERVER: &str = "https://opencode.ai/console";
pub const CLIENT_ID: &str = "opencode-cli";

#[derive(Debug, thiserror::Error)]
pub enum ConsoleError {
    #[error("HTTP {status}: {body}")]
    Http { status: u16, body: String },
    #[error("authentication failed: {0}")]
    Auth(String),
    #[error("signed out; reconnect OpenCode Console")]
    SignedOut,
    #[error("SSO required: {url}")]
    SsoRequired {
        url: String,
        organization: Option<String>,
    },
    #[error("device authorization failed: {0}")]
    Device(String),
    #[error("network error: {0}")]
    Network(String),
    #[error("invalid response: {0}")]
    Parse(String),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct DeviceCode {
    pub device_code: String,
    pub user_code: String,
    #[serde(default)]
    pub verification_uri_complete: String,
    #[serde(default)]
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TokenSet {
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub expires_in: u64,
    #[serde(default)]
    pub org_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct User {
    pub id: String,
    pub email: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Org {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug)]
pub enum PollOutcome {
    Token(TokenSet),
    Pending,
    SlowDown,
}

#[derive(Clone, Debug, Default)]
pub struct ConsoleConfig {
    pub providers: Value,
    pub mcp: Value,
    pub policies: Value,
    pub websearch: Value,
    pub has_instructions_skills: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct GoMeter {
    pub status: String,
    pub percent: f64,
    pub resets_at: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct GoUsage {
    pub rolling: GoMeter,
    pub weekly: GoMeter,
    pub monthly: GoMeter,
}

#[derive(Clone, Debug)]
pub struct ConsoleClient {
    http: Client,
    server: String,
}

impl ConsoleClient {
    pub fn new(server: impl Into<String>) -> Self {
        Self {
            http: Client::builder()
                .timeout(Duration::from_secs(30))
                .build()
                .expect("reqwest client"),
            server: server.into().trim_end_matches('/').to_string(),
        }
    }

    pub fn default_server() -> Self {
        Self::new(DEFAULT_SERVER)
    }

    pub fn server(&self) -> &str {
        &self.server
    }

    fn user_agent() -> String {
        format!("R-Code/{} (OpenCode-compatible)", env!("CARGO_PKG_VERSION"))
    }

    fn headers(&self, access: Option<&str>, org: Option<&str>) -> reqwest::header::HeaderMap {
        let mut headers = reqwest::header::HeaderMap::new();
        if let Ok(value) = Self::user_agent().parse() {
            headers.insert(reqwest::header::USER_AGENT, value);
        }
        if let Some(access) = access {
            if let Ok(value) = format!("Bearer {access}").parse() {
                headers.insert(reqwest::header::AUTHORIZATION, value);
            }
        }
        if let Some(org) = org {
            if let Ok(value) = org.parse() {
                headers.insert("x-org-id", value);
            }
        }
        headers
    }

    pub async fn request_device_code(&self) -> Result<DeviceCode, ConsoleError> {
        let response = self
            .http
            .post(format!("{}/auth/device/code", self.server))
            .headers(self.headers(None, None))
            .json(&json!({"client_id": CLIENT_ID, "supports_org_scope": true}))
            .send()
            .await
            .map_err(|error| ConsoleError::Network(error.to_string()))?;
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(ConsoleError::Http {
                status: status.as_u16(),
                body,
            });
        }
        let mut code: DeviceCode =
            serde_json::from_str(&body).map_err(|error| ConsoleError::Parse(error.to_string()))?;
        if code.verification_uri_complete.is_empty() {
            code.verification_uri_complete = if code.verification_uri.is_empty() {
                String::new()
            } else {
                format!("{}?user_code={}", code.verification_uri, code.user_code)
            };
        }
        code.verification_uri_complete = self.absolute(&code.verification_uri_complete);
        Ok(code)
    }

    fn absolute(&self, uri: &str) -> String {
        if uri.starts_with("http://") || uri.starts_with("https://") {
            return uri.to_string();
        }
        if uri.starts_with('/') {
            if let Some((scheme, rest)) = self.server.split_once("://") {
                let host = rest.split('/').next().unwrap_or(rest);
                return format!("{scheme}://{host}{uri}");
            }
        }
        format!(
            "{}/{}",
            self.server.trim_end_matches('/'),
            uri.trim_start_matches('/')
        )
    }

    pub async fn poll_device(&self, device_code: &str) -> Result<PollOutcome, ConsoleError> {
        let response = self
            .http
            .post(format!("{}/auth/device/token", self.server))
            .headers(self.headers(None, None))
            .json(&json!({
                "grant_type": "urn:ietf:params:oauth:grant-type:device_code",
                "device_code": device_code,
                "client_id": CLIENT_ID,
            }))
            .send()
            .await
            .map_err(|error| ConsoleError::Network(error.to_string()))?;
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        if status.is_success() {
            return parse_token(&body).map(PollOutcome::Token);
        }
        if status == reqwest::StatusCode::BAD_REQUEST || status == reqwest::StatusCode::FORBIDDEN {
            let error = serde_json::from_str::<Value>(&body).ok().and_then(|value| {
                value
                    .get("error")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            });
            return match error.as_deref() {
                Some("authorization_pending") => Ok(PollOutcome::Pending),
                Some("slow_down") => Ok(PollOutcome::SlowDown),
                Some("expired_token") => Err(ConsoleError::Device("code expired".into())),
                Some("access_denied") => Err(ConsoleError::Device("access denied".into())),
                Some(other) => Err(ConsoleError::Device(other.to_string())),
                None => Err(ConsoleError::Http {
                    status: status.as_u16(),
                    body,
                }),
            };
        }
        Err(ConsoleError::Http {
            status: status.as_u16(),
            body,
        })
    }

    /// Runs the polling loop. `on_code` receives the user code and verification
    /// URL so the caller can open a browser and print the code.
    pub async fn wait_for_token(
        &self,
        code: &DeviceCode,
        mut on_code: impl FnMut(&DeviceCode),
    ) -> Result<TokenSet, ConsoleError> {
        on_code(code);
        let deadline = tokio::time::Instant::now() + Duration::from_secs(code.expires_in.min(900));
        let mut interval = Duration::from_secs(code.interval.max(1));
        loop {
            if tokio::time::Instant::now() > deadline {
                return Err(ConsoleError::Device("device code expired".into()));
            }
            match self.poll_device(&code.device_code).await? {
                PollOutcome::Token(token) => return Ok(token),
                PollOutcome::Pending => {}
                PollOutcome::SlowDown => interval += Duration::from_secs(5),
            }
            tokio::time::sleep(interval).await;
        }
    }

    pub async fn refresh(&self, refresh_token: &str) -> Result<TokenSet, ConsoleError> {
        let response = self
            .http
            .post(format!("{}/auth/device/token", self.server))
            .headers(self.headers(None, None))
            .json(&json!({
                "grant_type": "refresh_token",
                "refresh_token": refresh_token,
                "client_id": CLIENT_ID,
            }))
            .send()
            .await
            .map_err(|error| ConsoleError::Network(error.to_string()))?;
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        if status == reqwest::StatusCode::BAD_REQUEST && body.contains("invalid_grant") {
            return Err(ConsoleError::SignedOut);
        }
        if !status.is_success() {
            return Err(ConsoleError::Http {
                status: status.as_u16(),
                body,
            });
        }
        parse_token(&body)
    }

    pub async fn user(&self, access: &str) -> Result<User, ConsoleError> {
        let body = self
            .get_json(format!("{}/api/user", self.server), access, None)
            .await?;
        serde_json::from_value(body).map_err(|error| ConsoleError::Parse(error.to_string()))
    }

    pub async fn orgs(&self, access: &str) -> Result<Vec<Org>, ConsoleError> {
        let body = self
            .get_json(format!("{}/api/orgs", self.server), access, None)
            .await?;
        serde_json::from_value(body).map_err(|error| ConsoleError::Parse(error.to_string()))
    }

    /// `404` means the account has no Console workspace, which is not an error.
    pub async fn config(
        &self,
        access: &str,
        org: Option<&str>,
    ) -> Result<Option<ConsoleConfig>, ConsoleError> {
        let response = self
            .http
            .get(format!("{}/api/v2/config", self.server))
            .headers(self.headers(Some(access), org))
            .send()
            .await
            .map_err(|error| ConsoleError::Network(error.to_string()))?;
        let status = response.status();
        let has_instructions_skills = response
            .headers()
            .get("x-opencode-instructions-skills")
            .is_some();
        let body = response.text().await.unwrap_or_default();
        match status.as_u16() {
            200 => {
                let value: Value = serde_json::from_str(&body)
                    .map_err(|error| ConsoleError::Parse(error.to_string()))?;
                Ok(Some(ConsoleConfig {
                    providers: value.get("providers").cloned().unwrap_or(Value::Null),
                    mcp: value.get("mcp").cloned().unwrap_or(Value::Null),
                    policies: value.get("policies").cloned().unwrap_or(Value::Null),
                    websearch: value.get("websearch").cloned().unwrap_or(Value::Null),
                    has_instructions_skills,
                }))
            }
            404 => Ok(None),
            401 => Err(ConsoleError::SignedOut),
            403 => {
                let value: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                if value.get("_tag").and_then(Value::as_str) == Some("SsoRequired") {
                    let connection_id = value
                        .get("connectionId")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let org_id = value.get("orgId").and_then(Value::as_str);
                    return Err(ConsoleError::SsoRequired {
                        url: sso_url(&self.server, connection_id),
                        organization: org_id.map(str::to_string),
                    });
                }
                Ok(None)
            }
            _ => Err(ConsoleError::Http {
                status: status.as_u16(),
                body,
            }),
        }
    }

    pub async fn instructions(
        &self,
        access: &str,
        org: Option<&str>,
    ) -> Result<Vec<Value>, ConsoleError> {
        let body = self
            .get_json(format!("{}/api/v2/instructions", self.server), access, org)
            .await?;
        Ok(body
            .get("instructions")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default())
    }

    pub async fn skills(
        &self,
        access: &str,
        org: Option<&str>,
    ) -> Result<Vec<Value>, ConsoleError> {
        let body = self
            .get_json(format!("{}/api/v2/skills", self.server), access, org)
            .await?;
        Ok(body
            .get("skills")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default())
    }

    pub async fn skill_bundle(
        &self,
        access: &str,
        org: Option<&str>,
        slug: &str,
    ) -> Result<Value, ConsoleError> {
        self.get_json(
            format!("{}/api/v2/skills/{slug}/download", self.server),
            access,
            org,
        )
        .await
    }

    pub async fn websearch(
        &self,
        access: &str,
        org: Option<&str>,
        query: &str,
    ) -> Result<Value, ConsoleError> {
        let response = self
            .http
            .post(format!("{}/api/websearch", self.server))
            .headers(self.headers(Some(access), org))
            .timeout(Duration::from_secs(25))
            .json(&json!({"query": query, "providerID": "opencode"}))
            .send()
            .await
            .map_err(|error| ConsoleError::Network(error.to_string()))?;
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(map_status(status.as_u16(), body));
        }
        let value: Value =
            serde_json::from_str(&body).map_err(|error| ConsoleError::Parse(error.to_string()))?;
        if value.get("providerID").and_then(Value::as_str) != Some("opencode") {
            return Err(ConsoleError::Parse(
                "websearch response has an unexpected providerID".into(),
            ));
        }
        Ok(value)
    }

    pub async fn budgets(
        &self,
        access: &str,
        org: Option<&str>,
    ) -> Result<Vec<Value>, ConsoleError> {
        let response = self
            .http
            .get(format!("{}/api/policies/current-budgets", self.server))
            .headers(self.headers(Some(access), org))
            .send()
            .await
            .map_err(|error| ConsoleError::Network(error.to_string()))?;
        // A service-account key has no budgets; Console answers 403.
        if response.status() == reqwest::StatusCode::FORBIDDEN {
            return Ok(Vec::new());
        }
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(map_status(status.as_u16(), body));
        }
        serde_json::from_str(&body).map_err(|error| ConsoleError::Parse(error.to_string()))
    }

    /// Go allowance lives on the Console origin, not under the Console base path.
    pub async fn go_usage(&self, access: &str, org: &str) -> Result<Option<GoUsage>, ConsoleError> {
        let origin = url::Url::parse(&self.server)
            .ok()
            .and_then(|url| {
                let host = url.host_str()?;
                Some(format!(
                    "{}://{}{}",
                    url.scheme(),
                    host,
                    url.port()
                        .map(|port| format!(":{port}"))
                        .unwrap_or_default()
                ))
            })
            .unwrap_or_else(|| "https://opencode.ai".into());
        let response = self
            .http
            .get(format!("{origin}/zen/go/v1/usage"))
            .headers(self.headers(Some(access), None))
            .header("x-opencode-org-id", org)
            .send()
            .await
            .map_err(|error| ConsoleError::Network(error.to_string()))?;
        if response.status() == reqwest::StatusCode::FORBIDDEN {
            return Ok(None);
        }
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(map_status(status.as_u16(), body));
        }
        let value: Value =
            serde_json::from_str(&body).map_err(|error| ConsoleError::Parse(error.to_string()))?;
        parse_go_usage(&value).map(Some)
    }

    async fn get_json(
        &self,
        url: String,
        access: &str,
        org: Option<&str>,
    ) -> Result<Value, ConsoleError> {
        let response = self
            .http
            .get(url)
            .headers(self.headers(Some(access), org))
            .send()
            .await
            .map_err(|error| ConsoleError::Network(error.to_string()))?;
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        if status == reqwest::StatusCode::UNAUTHORIZED {
            return Err(ConsoleError::SignedOut);
        }
        if !status.is_success() {
            return Err(map_status(status.as_u16(), body));
        }
        serde_json::from_str(&body).map_err(|error| ConsoleError::Parse(error.to_string()))
    }
}

fn map_status(status: u16, body: String) -> ConsoleError {
    match status {
        401 => ConsoleError::SignedOut,
        403 => ConsoleError::Auth(body),
        _ => ConsoleError::Http { status, body },
    }
}

/// Console only redirects to paths under its own base path after SSO.
pub fn sso_url(server: &str, connection_id: &str) -> String {
    let base = server.trim_end_matches('/');
    let redirect = url::Url::parse(base)
        .map(|url| url.path().trim_end_matches('/').to_string() + "/")
        .unwrap_or_else(|_| "/".into());
    format!(
        "{base}/auth/sso/{}/start?redirectTo={}",
        urlencoding(connection_id),
        urlencoding(&redirect)
    )
}

fn urlencoding(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (byte as char).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

fn parse_token(body: &str) -> Result<TokenSet, ConsoleError> {
    let value: Value =
        serde_json::from_str(body).map_err(|error| ConsoleError::Parse(error.to_string()))?;
    if let Some(error) = value.get("error").and_then(Value::as_str) {
        return Err(ConsoleError::Device(error.to_string()));
    }
    serde_json::from_value(value).map_err(|error| ConsoleError::Parse(error.to_string()))
}

pub fn parse_go_usage(value: &Value) -> Result<GoUsage, ConsoleError> {
    let usage = value
        .get("usage")
        .ok_or_else(|| ConsoleError::Parse("missing usage".into()))?;
    let meter = |name: &str| -> Result<GoMeter, ConsoleError> {
        let value = usage
            .get(name)
            .ok_or_else(|| ConsoleError::Parse(format!("missing usage.{name}")))?;
        Ok(GoMeter {
            status: value
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("ok")
                .to_string(),
            percent: value.get("percent").and_then(Value::as_f64).unwrap_or(0.0),
            resets_at: value
                .get("resetsAt")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        })
    };
    Ok(GoUsage {
        rolling: meter("rolling")?,
        weekly: meter("weekly")?,
        monthly: meter("monthly")?,
    })
}

/// Converts a [`TokenSet`] into the stored secret bundle.
pub fn secret_from_token(token: TokenSet, server: &str, org_name: Option<String>) -> Secret {
    Secret {
        access_token: token.access_token,
        refresh_token: token.refresh_token,
        expires_at: (token.expires_in > 0)
            .then(|| rcode_schema::now_ms() + (token.expires_in as i64 * 1000)),
        org_id: token.org_id,
        org_name,
        server: Some(server.to_string()),
    }
}

/// Selects the organization requested by the token, else the first by name then id.
pub fn pick_org(orgs: &[Org], requested: Option<&str>) -> Option<Org> {
    if let Some(requested) = requested {
        if let Some(org) = orgs.iter().find(|org| org.id == requested) {
            return Some(org.clone());
        }
    }
    let mut sorted = orgs.to_vec();
    sorted.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    sorted.into_iter().next()
}

/// Completes a device login: reads the profile, picks the organization and builds
/// the secret bundle to store.
pub async fn finish_login(
    client: &ConsoleClient,
    token: TokenSet,
    server: &str,
) -> (Option<String>, Option<String>, Secret) {
    let orgs = client.orgs(&token.access_token).await.unwrap_or_default();
    let org = pick_org(&orgs, token.org_id.as_deref());
    let email = client
        .user(&token.access_token)
        .await
        .ok()
        .map(|user| user.email);
    let mut secret = secret_from_token(token, server, org.as_ref().map(|org| org.name.clone()));
    if secret.org_id.is_none() {
        secret.org_id = org.as_ref().map(|org| org.id.clone());
    }
    (email, org.map(|org| org.name), secret)
}

/// Non-secret credential metadata persisted alongside the keyring reference.
pub fn metadata(secret: &Secret, email: Option<&str>) -> BTreeMap<String, Value> {
    let mut metadata = BTreeMap::new();
    if let Some(org) = &secret.org_id {
        metadata.insert("orgID".into(), json!(org));
    }
    if let Some(org) = &secret.org_name {
        metadata.insert("orgName".into(), json!(org));
    }
    if let Some(server) = &secret.server {
        metadata.insert("server".into(), json!(server));
    }
    if let Some(email) = email {
        metadata.insert("email".into(), json!(email));
    }
    if let Some(expires) = secret.expires_at {
        metadata.insert("expiresAt".into(), json!(expires));
    }
    metadata
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_verification_url_is_absolute() {
        let client = ConsoleClient::default_server();
        assert_eq!(
            client.absolute("/console/device?user_code=ABCD"),
            "https://opencode.ai/console/device?user_code=ABCD"
        );
        assert_eq!(
            client.absolute("https://example.com/x"),
            "https://example.com/x"
        );
    }

    #[test]
    fn parses_device_token_and_pending_errors() {
        let token = parse_token(
            r#"{"access_token":"a","refresh_token":"r","expires_in":600,"org_id":"org_1"}"#,
        )
        .expect("token");
        assert_eq!(token.access_token, "a");
        assert_eq!(token.org_id.as_deref(), Some("org_1"));
        assert!(matches!(
            parse_token(r#"{"error":"slow_down"}"#),
            Err(ConsoleError::Device(error)) if error == "slow_down"
        ));
    }

    #[test]
    fn builds_sso_url_like_console() {
        let url = sso_url("https://opencode.ai/console/", "conn 1");
        assert_eq!(
            url,
            "https://opencode.ai/console/auth/sso/conn%201/start?redirectTo=%2Fconsole%2F"
        );
    }

    #[test]
    fn picks_org_by_request_then_name() {
        let orgs = vec![
            Org {
                id: "b".into(),
                name: "Zeta".into(),
            },
            Org {
                id: "a".into(),
                name: "Alpha".into(),
            },
        ];
        assert_eq!(pick_org(&orgs, Some("b")).expect("org").name, "Zeta");
        assert_eq!(pick_org(&orgs, None).expect("org").name, "Alpha");
        assert_eq!(pick_org(&orgs, Some("missing")).expect("org").name, "Alpha");
    }

    #[test]
    fn parses_go_usage_meters() {
        let usage = parse_go_usage(&json!({
            "usage": {
                "rolling": {"status": "ok", "percent": 12.5, "resetsAt": "2026-01-01T00:00:00Z"},
                "weekly": {"status": "rate-limited", "percent": 100, "resetsAt": "2026-01-02T00:00:00Z"},
                "monthly": {"status": "ok", "percent": 3, "resetsAt": "2026-02-01T00:00:00Z"}
            }
        }))
        .expect("usage");
        assert_eq!(usage.rolling.percent, 12.5);
        assert_eq!(usage.weekly.status, "rate-limited");
        assert_eq!(usage.monthly.percent, 3.0);
    }

    #[test]
    fn token_secret_has_expiry_and_org() {
        let secret = secret_from_token(
            TokenSet {
                access_token: "a".into(),
                refresh_token: Some("r".into()),
                expires_in: 600,
                org_id: Some("org_1".into()),
            },
            DEFAULT_SERVER,
            Some("Workspace".into()),
        );
        assert_eq!(secret.org_id.as_deref(), Some("org_1"));
        assert!(secret.expires_at.unwrap() > rcode_schema::now_ms());
        assert_eq!(metadata(&secret, Some("me@example.com")).len(), 5);
    }
}
