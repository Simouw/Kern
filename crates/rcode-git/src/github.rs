//! GitHub integration.
//!
//! Prefers the `gh` CLI when it is installed and authenticated, and falls back
//! to a personal access token stored by R-Code. Tokens are never logged or sent
//! to the renderer.

use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum GithubError {
    #[error("{0}")]
    Message(String),
    #[error("network: {0}")]
    Network(#[from] reqwest::Error),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, GithubError>;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GithubStatus {
    pub available: bool,
    pub authenticated: bool,
    pub source: String,
    pub login: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequest {
    pub number: u64,
    pub title: String,
    pub state: String,
    pub draft: bool,
    pub author: String,
    pub head: String,
    pub base: String,
    pub url: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    pub number: u64,
    pub title: String,
    pub state: String,
    pub author: String,
    pub labels: Vec<String>,
    pub url: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub tag: String,
    pub name: String,
    pub draft: bool,
    pub prerelease: bool,
    pub url: String,
    pub published_at: Option<String>,
}

#[derive(Clone)]
pub struct GithubClient {
    http: reqwest::Client,
    token: Option<String>,
}

impl GithubClient {
    pub fn new(token: Option<String>) -> Self {
        Self {
            http: reqwest::Client::builder()
                .user_agent("R-Code")
                .timeout(std::time::Duration::from_secs(30))
                .build()
                .expect("reqwest client"),
            token: token.filter(|value| !value.trim().is_empty()),
        }
    }

    pub fn has_token(&self) -> bool {
        self.token.is_some()
    }

    /// `gh` is used when installed and authenticated; otherwise the token from
    /// R-Code credentials, if any.
    pub async fn status(&self) -> GithubStatus {
        if self.token.is_some() {
            let login = self.http_login().await.ok().flatten();
            return GithubStatus {
                available: true,
                authenticated: login.is_some(),
                source: "token".into(),
                login,
                error: None,
            };
        }
        let version = tokio::process::Command::new("gh")
            .arg("--version")
            .output()
            .await;
        let Ok(version) = version else {
            return GithubStatus {
                available: false,
                authenticated: false,
                source: "none".into(),
                login: None,
                error: Some("gh CLI is not installed and no GitHub token is saved".into()),
            };
        };
        if !version.status.success() {
            return GithubStatus {
                available: false,
                authenticated: false,
                source: "none".into(),
                login: None,
                error: Some("gh CLI is not usable".into()),
            };
        }
        match gh(&["api", "user", "--jq", ".login"]).await {
            Ok(login) => GithubStatus {
                available: true,
                authenticated: !login.trim().is_empty(),
                source: "gh".into(),
                login: Some(login.trim().to_string()).filter(|value| !value.is_empty()),
                error: None,
            },
            Err(error) => GithubStatus {
                available: true,
                authenticated: false,
                source: "gh".into(),
                login: None,
                error: Some(error),
            },
        }
    }

    pub async fn pulls(&self, repo: &str, state: &str) -> Result<Vec<PullRequest>> {
        let value = self
            .get(&format!("repos/{repo}/pulls?state={state}&per_page=50"))
            .await?;
        let mut pulls = Vec::new();
        for item in value.as_array().cloned().unwrap_or_default() {
            pulls.push(PullRequest {
                number: item["number"].as_u64().unwrap_or(0),
                title: string(&item["title"]),
                state: string(&item["state"]),
                draft: item["draft"].as_bool().unwrap_or(false),
                author: string(&item["user"]["login"]),
                head: string(&item["head"]["ref"]),
                base: string(&item["base"]["ref"]),
                url: string(&item["html_url"]),
                created_at: string(&item["created_at"]),
                updated_at: string(&item["updated_at"]),
            });
        }
        Ok(pulls)
    }

    pub async fn create_pull(
        &self,
        repo: &str,
        title: &str,
        body: &str,
        head: &str,
        base: &str,
    ) -> Result<PullRequest> {
        let value = self
            .post(
                &format!("repos/{repo}/pulls"),
                serde_json::json!({"title": title, "body": body, "head": head, "base": base}),
            )
            .await?;
        Ok(PullRequest {
            number: value["number"].as_u64().unwrap_or(0),
            title: string(&value["title"]),
            state: string(&value["state"]),
            draft: value["draft"].as_bool().unwrap_or(false),
            author: string(&value["user"]["login"]),
            head: string(&value["head"]["ref"]),
            base: string(&value["base"]["ref"]),
            url: string(&value["html_url"]),
            created_at: string(&value["created_at"]),
            updated_at: string(&value["updated_at"]),
        })
    }

    pub async fn comment_pull(&self, repo: &str, number: u64, body: &str) -> Result<()> {
        self.post(
            &format!("repos/{repo}/issues/{number}/comments"),
            serde_json::json!({"body": body}),
        )
        .await
        .map(|_| ())
    }

    pub async fn review_pull(
        &self,
        repo: &str,
        number: u64,
        event: &str,
        body: &str,
    ) -> Result<()> {
        self.post(
            &format!("repos/{repo}/pulls/{number}/reviews"),
            serde_json::json!({"event": event, "body": body}),
        )
        .await
        .map(|_| ())
    }

    pub async fn merge_pull(&self, repo: &str, number: u64, method: &str) -> Result<()> {
        self.put(
            &format!("repos/{repo}/pulls/{number}/merge"),
            serde_json::json!({"merge_method": method}),
        )
        .await
        .map(|_| ())
    }

    pub async fn issues(&self, repo: &str, state: &str) -> Result<Vec<Issue>> {
        let value = self
            .get(&format!("repos/{repo}/issues?state={state}&per_page=50"))
            .await?;
        let mut issues = Vec::new();
        for item in value.as_array().cloned().unwrap_or_default() {
            if item["pull_request"].is_object() {
                continue;
            }
            issues.push(Issue {
                number: item["number"].as_u64().unwrap_or(0),
                title: string(&item["title"]),
                state: string(&item["state"]),
                author: string(&item["user"]["login"]),
                labels: item["labels"]
                    .as_array()
                    .map(|labels| labels.iter().map(|label| string(&label["name"])).collect())
                    .unwrap_or_default(),
                url: string(&item["html_url"]),
                updated_at: string(&item["updated_at"]),
            });
        }
        Ok(issues)
    }

    pub async fn releases(&self, repo: &str) -> Result<Vec<Release>> {
        let value = self
            .get(&format!("repos/{repo}/releases?per_page=50"))
            .await?;
        let mut releases = Vec::new();
        for item in value.as_array().cloned().unwrap_or_default() {
            releases.push(Release {
                tag: string(&item["tag_name"]),
                name: string(&item["name"]),
                draft: item["draft"].as_bool().unwrap_or(false),
                prerelease: item["prerelease"].as_bool().unwrap_or(false),
                url: string(&item["html_url"]),
                published_at: item["published_at"].as_str().map(str::to_string),
            });
        }
        Ok(releases)
    }

    async fn http_login(&self) -> Result<Option<String>> {
        let value = self.get("user").await?;
        Ok(value["login"].as_str().map(str::to_string))
    }

    async fn get(&self, path: &str) -> Result<serde_json::Value> {
        if let Some(token) = &self.token {
            let response = self
                .http
                .get(format!("https://api.github.com/{path}"))
                .header("accept", "application/vnd.github+json")
                .header("x-github-api-version", "2022-11-28")
                .bearer_auth(token)
                .send()
                .await?;
            return json_response(response).await;
        }
        let output = gh(&["api", path]).await.map_err(GithubError::Message)?;
        serde_json::from_str(&output)
            .map_err(|error| GithubError::Message(format!("invalid GitHub response: {error}")))
    }

    async fn post(&self, path: &str, body: serde_json::Value) -> Result<serde_json::Value> {
        if let Some(token) = &self.token {
            let response = self
                .http
                .post(format!("https://api.github.com/{path}"))
                .header("accept", "application/vnd.github+json")
                .header("x-github-api-version", "2022-11-28")
                .bearer_auth(token)
                .json(&body)
                .send()
                .await?;
            return json_response(response).await;
        }
        let output = gh_input(
            &["api", "-X", "POST", path, "--input", "-"],
            &body.to_string(),
        )
        .await
        .map_err(GithubError::Message)?;
        Ok(serde_json::from_str(&output).unwrap_or(serde_json::Value::Null))
    }

    async fn put(&self, path: &str, body: serde_json::Value) -> Result<serde_json::Value> {
        if let Some(token) = &self.token {
            let response = self
                .http
                .put(format!("https://api.github.com/{path}"))
                .header("accept", "application/vnd.github+json")
                .header("x-github-api-version", "2022-11-28")
                .bearer_auth(token)
                .json(&body)
                .send()
                .await?;
            return json_response(response).await;
        }
        let output = gh_input(
            &["api", "-X", "PUT", path, "--input", "-"],
            &body.to_string(),
        )
        .await
        .map_err(GithubError::Message)?;
        Ok(serde_json::from_str(&output).unwrap_or(serde_json::Value::Null))
    }
}

async fn json_response(response: reqwest::Response) -> Result<serde_json::Value> {
    let status = response.status();
    let text = response.text().await?;
    if !status.is_success() {
        return Err(GithubError::Message(format!(
            "GitHub API {status}: {}",
            text.chars().take(300).collect::<String>()
        )));
    }
    serde_json::from_str(&text)
        .map_err(|error| GithubError::Message(format!("invalid GitHub response: {error}")))
}

fn string(value: &serde_json::Value) -> String {
    value.as_str().unwrap_or("").to_string()
}

async fn gh(args: &[&str]) -> std::result::Result<String, String> {
    let output = tokio::process::Command::new("gh")
        .args(args)
        .env("GH_PROMPT_DISABLED", "1")
        .output()
        .await
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

async fn gh_input(args: &[&str], input: &str) -> std::result::Result<String, String> {
    use tokio::io::AsyncWriteExt;
    let mut child = tokio::process::Command::new("gh")
        .args(args)
        .env("GH_PROMPT_DISABLED", "1")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(input.as_bytes())
            .await
            .map_err(|error| error.to_string())?;
    }
    let output = child
        .wait_with_output()
        .await
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}
