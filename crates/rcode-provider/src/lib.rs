//! Native provider runtime: catalog, protocol adapters, streaming.
//!
//! No JavaScript SDK is involved. Supported today: OpenAI Chat Completions
//! (including OpenAI-compatible endpoints) and Anthropic Messages. Other
//! protocols fail loudly with `ProviderError::Unsupported`.

pub mod anthropic;
pub mod catalog;
pub mod openai;

use std::collections::BTreeMap;
use std::pin::Pin;

use async_trait::async_trait;
use futures::Stream;
use rcode_schema::llm::LlmRequest;
pub use rcode_schema::llm::ProviderError;
use rcode_schema::{LlmEvent, ModelInfo, Protocol, RCODE_VERSION};
use tokio_util::sync::CancellationToken;

pub use catalog::{estimate_tokens, resolve_endpoint, usage_from_openai, Catalog, CATALOG_URL};
pub use openai::OpenAiModel;

pub type LlmStream = Pin<Box<dyn Stream<Item = Result<LlmEvent, ProviderError>> + Send>>;

/// A resolved language model. Implementations are stateless and shareable.
#[async_trait]
pub trait LanguageModel: Send + Sync {
    async fn stream(
        &self,
        request: LlmRequest,
        cancel: CancellationToken,
    ) -> Result<LlmStream, ProviderError>;

    fn info(&self) -> &ModelInfo;

    fn protocol(&self) -> Protocol;
}

/// Authentication and transport settings for one provider call.
#[derive(Clone, Default)]
pub struct ClientConfig {
    pub api_key: Option<String>,
    pub headers: BTreeMap<String, String>,
    /// Organization/workspace identifier for Console and Go inference.
    pub org_id: Option<String>,
    pub user_agent: Option<String>,
}

impl std::fmt::Debug for ClientConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClientConfig")
            .field("api_key", &self.api_key.as_ref().map(|_| "<redacted>"))
            .field("headers", &self.headers.keys().collect::<Vec<_>>())
            .field("org_id", &self.org_id)
            .finish()
    }
}

impl ClientConfig {
    pub fn with_key(key: impl Into<String>) -> Self {
        Self {
            api_key: Some(key.into()),
            ..Default::default()
        }
    }

    /// Honest user agent: R-Code is compatible, not a clone.
    pub fn user_agent(&self) -> String {
        self.user_agent
            .clone()
            .unwrap_or_else(|| format!("R-Code/{RCODE_VERSION} (OpenCode-compatible)"))
    }

    /// Headers for an inference request. Go endpoints use `x-opencode-org-id`;
    /// Console management endpoints use `x-org-id`.
    pub fn inference_headers(&self, base_url: &str) -> BTreeMap<String, String> {
        let mut headers = self.headers.clone();
        if let Some(org) = &self.org_id {
            if base_url.contains("/inference/go/") {
                headers.insert("x-opencode-org-id".into(), org.clone());
            } else if base_url.contains("opencode.ai") {
                headers.insert("x-org-id".into(), org.clone());
            }
        }
        headers
    }
}

/// Builds a model adapter from the catalog, routing on the model's protocol.
pub fn build_model(
    client: reqwest::Client,
    provider_id: &str,
    info: ModelInfo,
    base_url: String,
    protocol: Protocol,
    config: ClientConfig,
) -> Result<Box<dyn LanguageModel>, ProviderError> {
    match protocol {
        Protocol::ChatCompletions | Protocol::OpenaiCompatible | Protocol::SystemOne => {
            Ok(Box::new(OpenAiModel::new(
                client,
                provider_id.to_string(),
                info,
                base_url,
                config,
            )))
        }
        Protocol::Messages | Protocol::AnthropicCompatible => Ok(Box::new(
            anthropic::AnthropicModel::new(client, provider_id.to_string(), info, base_url, config),
        )),
        other => Err(ProviderError::Unsupported(format!(
            "{} for {provider_id}",
            protocol_name(other)
        ))),
    }
}

pub fn protocol_name(protocol: Protocol) -> &'static str {
    match protocol {
        Protocol::ChatCompletions => "chat-completions",
        Protocol::Responses => "responses",
        Protocol::Messages => "messages",
        Protocol::Gemini => "gemini",
        Protocol::SystemOne => "systemone",
        Protocol::OpenaiCompatible => "openai-compatible",
        Protocol::AnthropicCompatible => "anthropic-compatible",
    }
}

/// Maps HTTP failures to typed provider errors. 401/403 are never retried.
pub fn map_status(status: u16, body: String) -> ProviderError {
    match status {
        401 | 403 => ProviderError::Auth(body),
        404 => ProviderError::InvalidRequest(format!("endpoint not found: {body}")),
        408 => ProviderError::Transport(body),
        429 => ProviderError::RateLimit(body),
        400..=499 => {
            if body.to_ascii_lowercase().contains("context")
                && (body.to_ascii_lowercase().contains("length")
                    || body.to_ascii_lowercase().contains("window"))
            {
                ProviderError::Context(body)
            } else {
                ProviderError::InvalidRequest(body)
            }
        }
        _ => ProviderError::Http { status, body },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_mapping_is_actionable() {
        assert!(matches!(
            map_status(401, "no".into()),
            ProviderError::Auth(_)
        ));
        assert!(matches!(
            map_status(429, "slow".into()),
            ProviderError::RateLimit(_)
        ));
        assert!(matches!(
            map_status(400, "maximum context length exceeded".into()),
            ProviderError::Context(_)
        ));
        assert!(!map_status(401, "no".into()).is_retryable());
        assert!(map_status(503, "down".into()).is_retryable());
    }

    #[test]
    fn console_headers_do_not_leak_the_key() {
        let config = ClientConfig {
            api_key: Some("sk-secret".into()),
            org_id: Some("org_1".into()),
            ..Default::default()
        };
        assert!(!format!("{config:?}").contains("sk-secret"));
        let headers = config.inference_headers(catalog::console::GO_OPENAI_BASE);
        assert_eq!(
            headers.get("x-opencode-org-id").map(String::as_str),
            Some("org_1")
        );
        let headers = config.inference_headers(catalog::console::DEFAULT_SERVER);
        assert_eq!(headers.get("x-org-id").map(String::as_str), Some("org_1"));
    }
}
