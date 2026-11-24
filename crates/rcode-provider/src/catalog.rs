use std::collections::BTreeMap;
use std::time::Duration;

use rcode_schema::{ModelCatalog, ModelInfo, Protocol, ProviderInfo, Tokens};
use serde_json::Value;

/// Embedded fallback catalog: the app always works offline and without recompiling.
pub const EMBEDDED_MODELS: &str = include_str!("../data/models.json");

/// Default catalog endpoint (models.dev v2 snapshot served by OpenCode).
pub const CATALOG_URL: &str = "https://models.opencode.ai";
/// Public fallback catalog (models.dev).
pub const MODELS_DEV_URL: &str = "https://models.dev/api.json";

/// Console endpoints, kept in one place so they are auditable.
pub mod console {
    pub const DEFAULT_SERVER: &str = "https://opencode.ai/console";
    pub const CLIENT_ID: &str = "opencode-cli";
    pub const GO_OPENAI_BASE: &str = "https://opencode.ai/inference/go/openai/v1";
    pub const GO_ANTHROPIC_BASE: &str = "https://opencode.ai/inference/go/anthropic/v1";
    pub const ZEN_OPENAI_BASE: &str = "https://opencode.ai/inference/openai/v1";
    pub const ZEN_SYSTEMONE_BASE: &str = "https://opencode.ai/inference/systemone/v1";
    pub const ORIGIN: &str = "https://opencode.ai";
}

#[derive(Clone, Debug)]
pub struct Catalog {
    pub models: ModelCatalog,
    pub etag: Option<String>,
}

impl Default for Catalog {
    fn default() -> Self {
        Self::embedded()
    }
}

impl Catalog {
    pub fn embedded() -> Self {
        let models = serde_json::from_str::<ModelCatalog>(EMBEDDED_MODELS)
            .expect("embedded model catalog is valid JSON");
        Self { models, etag: None }
    }

    /// Parses a remote catalog payload. Accepts both `{providers:{...}}` and
    /// models.dev's map-of-providers shape.
    pub fn parse(raw: &str) -> Result<ModelCatalog, serde_json::Error> {
        if let Ok(catalog) = serde_json::from_str::<ModelCatalog>(raw) {
            if !catalog.providers.is_empty() {
                return Ok(catalog);
            }
        }
        let map = serde_json::from_str::<BTreeMap<String, ProviderInfo>>(raw)?;
        Ok(ModelCatalog {
            providers: map,
            fetched_at: Some(chrono::Utc::now().to_rfc3339()),
        })
    }

    pub fn provider(&self, id: &str) -> Option<&ProviderInfo> {
        self.models.providers.get(id)
    }

    pub fn model(&self, provider_id: &str, model_id: &str) -> Option<(&ProviderInfo, &ModelInfo)> {
        self.models.model(provider_id, model_id)
    }

    /// Fetches the remote catalog with an ETag, falling back to the embedded one.
    /// Never fails: a stale catalog is better than no catalog.
    pub async fn refresh(
        &mut self,
        client: &reqwest::Client,
        url: &str,
        cached: Option<(&str, &str)>,
    ) -> Option<String> {
        let mut request = client.get(url).timeout(Duration::from_secs(10));
        if let Some((etag, _)) = cached {
            request = request.header("if-none-match", etag);
        }
        let response = match request.send().await {
            Ok(response) => response,
            Err(error) => {
                tracing::warn!(%error, "model catalog refresh failed; keeping current catalog");
                return None;
            }
        };
        if response.status() == reqwest::StatusCode::NOT_MODIFIED {
            if let Some((_, body)) = cached {
                if let Ok(models) = Self::parse(body) {
                    if !models.providers.is_empty() {
                        self.models = models;
                    }
                }
            }
            return self.etag.clone();
        }
        if !response.status().is_success() {
            tracing::warn!(status = %response.status(), "model catalog refresh rejected");
            return None;
        }
        let etag = response
            .headers()
            .get("etag")
            .and_then(|value| value.to_str().ok())
            .map(str::to_string);
        let body = response.text().await.ok()?;
        match Self::parse(&body) {
            Ok(models) if !models.providers.is_empty() => {
                self.models = models;
                self.etag = etag.clone();
                etag
            }
            Ok(_) => None,
            Err(error) => {
                tracing::warn!(%error, "model catalog payload invalid; keeping current catalog");
                None
            }
        }
    }

    /// Merges a remote catalog into this one, preserving the embedded base URLs,
    /// env names and console integration when the remote entry omits them.
    pub fn merge(&mut self, incoming: ModelCatalog) {
        for (id, mut provider) in incoming.providers {
            if let Some(existing) = self.models.providers.get(&id) {
                if provider.api.is_none() {
                    provider.api = existing.api.clone();
                }
                if provider.env.is_empty() {
                    provider.env = existing.env.clone();
                }
                if provider.integration_id.is_none() {
                    provider.integration_id = existing.integration_id.clone();
                }
                for (model_id, model) in provider.models.iter_mut() {
                    if let Some(old) = existing.models.get(model_id) {
                        if model.api.is_none() {
                            model.api = old.api.clone();
                        }
                        if model.name.is_empty() {
                            model.name = old.name.clone();
                        }
                    }
                }
                for (model_id, old) in &existing.models {
                    provider
                        .models
                        .entry(model_id.clone())
                        .or_insert_with(|| old.clone());
                }
            }
            self.models.providers.insert(id, provider);
        }
        self.models.fetched_at = Some(chrono::Utc::now().to_rfc3339());
    }

    /// Overlays providers declared in `rcode.json`. Their models and endpoints
    /// become selectable exactly like catalog models.
    pub fn merge_config(&mut self, config: &rcode_schema::Config) {
        for (id, provider) in &config.providers {
            let entry = self.models.providers.entry(id.clone()).or_insert_with(|| {
                rcode_schema::ProviderInfo {
                    id: id.clone(),
                    ..Default::default()
                }
            });
            if let Some(name) = &provider.name {
                entry.name = name.clone();
            }
            if let Some(base_url) = &provider.base_url {
                entry.api = Some(base_url.clone());
            }
            if let Some(env) = &provider.api_key_env {
                entry.env = vec![env.clone()];
            }
            for (model_id, model) in &provider.models {
                entry.models.insert(model_id.clone(), model.clone());
            }
        }
    }

    pub fn flat_models(&self) -> Vec<(String, String, ModelInfo)> {
        let mut out = Vec::new();
        for (provider_id, provider) in &self.models.providers {
            for (model_id, model) in &provider.models {
                out.push((provider_id.clone(), model_id.clone(), model.clone()));
            }
        }
        out
    }
}

/// Resolves the inference base URL and protocol for one model.
pub fn resolve_endpoint(provider: &ProviderInfo, model: &ModelInfo) -> (String, Protocol) {
    if let Some(api) = &model.api {
        if !api.url.is_empty() {
            return (api.url.trim_end_matches('/').to_string(), api.protocol);
        }
    }
    if let Some(api) = &provider.api {
        let protocol = match provider.id.as_str() {
            "anthropic" => Protocol::Messages,
            "google" => Protocol::Gemini,
            _ => Protocol::ChatCompletions,
        };
        return (api.trim_end_matches('/').to_string(), protocol);
    }
    (String::new(), Protocol::ChatCompletions)
}

/// Conservative token estimate used when no tokenizer is available (~4 bytes/token).
pub fn estimate_tokens(text: &str) -> u64 {
    (text.len() as u64).div_ceil(4)
}

pub fn estimate_message_tokens(messages: &[rcode_schema::llm::LlmMessage]) -> u64 {
    messages
        .iter()
        .map(|message| estimate_tokens(&message.text()) + message.content.len() as u64 * 4 + 4)
        .sum()
}

pub fn zero_usage() -> Tokens {
    Tokens::default()
}

/// Extracts usage from an OpenAI-compatible `usage` object.
pub fn usage_from_openai(value: &Value) -> Tokens {
    Tokens {
        input: value
            .get("prompt_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        output: value
            .get("completion_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        reasoning: value
            .get("completion_tokens_details")
            .and_then(|details| details.get("reasoning_tokens"))
            .and_then(Value::as_u64)
            .unwrap_or(0),
        cache_read: value
            .get("prompt_tokens_details")
            .and_then(|details| details.get("cached_tokens"))
            .and_then(Value::as_u64)
            .unwrap_or(0),
        cache_write: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_catalog_has_console_providers() {
        let catalog = Catalog::embedded();
        let (provider, model) = catalog
            .model("opencode-go", "deepseek-v4.1-flash")
            .expect("go model");
        assert_eq!(provider.name, "OpenCode Go");
        let (url, protocol) = resolve_endpoint(provider, model);
        assert_eq!(url, console::GO_OPENAI_BASE);
        assert_eq!(protocol, Protocol::ChatCompletions);

        let (provider, model) = catalog
            .model("opencode-go", "claude-haiku-5-5")
            .expect("claude");
        assert_eq!(
            resolve_endpoint(provider, model).0,
            console::GO_ANTHROPIC_BASE
        );
        assert_eq!(resolve_endpoint(provider, model).1, Protocol::Messages);
    }

    #[test]
    fn known_providers_keep_their_wire_protocol() {
        let model = ModelInfo::default();
        let anthropic = ProviderInfo {
            id: "anthropic".into(),
            api: Some("https://api.anthropic.com/v1".into()),
            ..Default::default()
        };
        assert_eq!(
            resolve_endpoint(&anthropic, &model),
            ("https://api.anthropic.com/v1".into(), Protocol::Messages)
        );
        let google = ProviderInfo {
            id: "google".into(),
            api: Some("https://generativelanguage.googleapis.com/v1beta".into()),
            ..Default::default()
        };
        assert_eq!(resolve_endpoint(&google, &model).1, Protocol::Gemini);
    }

    #[test]
    fn parses_models_dev_map_shape() {
        let raw = r#"{"openai":{"id":"openai","name":"OpenAI","models":{"gpt":{"id":"gpt","name":"GPT"}}}}"#;
        let catalog = Catalog::parse(raw).expect("parse");
        assert!(catalog.providers.contains_key("openai"));
    }

    #[test]
    fn usage_and_token_estimates() {
        let usage = usage_from_openai(&serde_json::json!({
            "prompt_tokens": 10,
            "completion_tokens": 5,
            "completion_tokens_details": {"reasoning_tokens": 2},
            "prompt_tokens_details": {"cached_tokens": 3}
        }));
        assert_eq!(usage.input, 10);
        assert_eq!(usage.output, 5);
        assert_eq!(usage.reasoning, 2);
        assert_eq!(usage.cache_read, 3);
        assert_eq!(estimate_tokens("12345678"), 2);
    }
}
