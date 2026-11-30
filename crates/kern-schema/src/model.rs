use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Wire protocol a provider speaks. Ported from OpenCode's `models.dev` catalog.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Protocol {
    #[default]
    ChatCompletions,
    Responses,
    Messages,
    Gemini,
    #[serde(rename = "systemone")]
    SystemOne,
    OpenaiCompatible,
    AnthropicCompatible,
}

impl Protocol {
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "chat-completions" | "chat" | "openai-chat" => Protocol::ChatCompletions,
            "responses" => Protocol::Responses,
            "messages" | "anthropic" => Protocol::Messages,
            "gemini" | "google" => Protocol::Gemini,
            "systemone" => Protocol::SystemOne,
            "openai-compatible" => Protocol::OpenaiCompatible,
            "anthropic-compatible" => Protocol::AnthropicCompatible,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderInfo {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub env: Vec<String>,
    #[serde(default)]
    pub api: Option<String>,
    #[serde(default)]
    pub doc: Option<String>,
    /// Console integration that owns this provider (`opencode` for `opencode-go`).
    #[serde(default)]
    pub integration_id: Option<String>,
    #[serde(default)]
    pub models: BTreeMap<String, ModelInfo>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelApi {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub protocol: Protocol,
    /// Optional request/response compatibility flags from the catalog.
    #[serde(default)]
    pub compatibility: Option<serde_json::Value>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelCost {
    #[serde(default)]
    pub input: f64,
    #[serde(default)]
    pub output: f64,
    #[serde(default)]
    pub cache_read: f64,
    #[serde(default)]
    pub cache_write: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelLimit {
    #[serde(default)]
    pub context: u64,
    #[serde(default)]
    pub output: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelModalities {
    #[serde(default)]
    pub input: Vec<String>,
    #[serde(default)]
    pub output: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelVariant {
    pub id: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub reasoning_effort: Option<String>,
    #[serde(default)]
    pub thinking: Option<serde_json::Value>,
    #[serde(default)]
    pub service_tier: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub family: Option<String>,
    #[serde(default)]
    pub api: Option<ModelApi>,
    #[serde(default)]
    pub cost: ModelCost,
    #[serde(default)]
    pub limit: ModelLimit,
    #[serde(default)]
    pub modalities: ModelModalities,
    #[serde(default)]
    pub reasoning: bool,
    #[serde(default)]
    pub tool_call: bool,
    #[serde(default)]
    pub attachment: bool,
    #[serde(default)]
    pub variants: Vec<ModelVariant>,
    #[serde(default)]
    pub release_date: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelCatalog {
    #[serde(default)]
    pub providers: BTreeMap<String, ProviderInfo>,
    #[serde(default)]
    pub fetched_at: Option<String>,
}

impl ModelCatalog {
    pub fn model(&self, provider_id: &str, model_id: &str) -> Option<(&ProviderInfo, &ModelInfo)> {
        let provider = self.providers.get(provider_id)?;
        let model = provider.models.get(model_id)?;
        Some((provider, model))
    }
}

/// Computes a request cost from catalog pricing (USD per million tokens).
pub fn cost_for(model: &ModelInfo, usage: &crate::Tokens) -> f64 {
    let c = &model.cost;
    (usage.input as f64 * c.input
        + usage.output as f64 * c.output
        + usage.cache_read as f64 * c.cache_read
        + usage.cache_write as f64 * c.cache_write)
        / 1_000_000.0
}
