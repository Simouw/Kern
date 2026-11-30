use std::sync::{Arc, RwLock};

use kern_agent::ModelFactory;
use kern_auth::CredentialManager;
use kern_provider::{build_model, catalog, resolve_endpoint, Catalog, ClientConfig, LanguageModel};
use kern_schema::llm::ProviderError;
use kern_schema::session::ModelRef;
use kern_schema::ModelInfo;
use kern_storage::Store;

/// Loads the embedded catalog and optionally refreshes it from the network.
pub fn load_catalog() -> Catalog {
    Catalog::embedded()
}

/// Refreshes a catalog with ETag caching in the local KV store.
pub async fn refresh_catalog(
    catalog: Arc<RwLock<Catalog>>,
    store: Arc<Store>,
    config: kern_schema::Config,
) {
    if std::env::var("KERN_CATALOG_OFFLINE").is_ok() {
        let mut working = match catalog.read() {
            Ok(catalog) => catalog.clone(),
            Err(_) => return,
        };
        crate::antigravity::register_in_catalog(&mut working).await;
        if let Ok(mut guard) = catalog.write() {
            *guard = working;
        }
        return;
    }
    let cached: Option<(String, String)> =
        store
            .kv_get("catalog.etag")
            .ok()
            .flatten()
            .and_then(|value| {
                let etag = value.get("etag")?.as_str()?.to_string();
                let body = value.get("body")?.as_str()?.to_string();
                Some((etag, body))
            });
    let client = reqwest::Client::new();
    let mut working = match catalog.read() {
        Ok(catalog) => catalog.clone(),
        Err(_) => return,
    };
    let mut incoming = Catalog::embedded();
    incoming.etag = working.etag.clone();
    let mut etag = incoming
        .refresh(
            &client,
            catalog::CATALOG_URL,
            cached
                .as_ref()
                .map(|(etag, body)| (etag.as_str(), body.as_str())),
        )
        .await;
    if etag.is_none() || incoming.models.providers.len() < 20 {
        // models.opencode.ai can be unavailable or serve a reduced catalog;
        // models.dev is the public source with the full provider list
        // (NVIDIA, Groq, xAI, OpenRouter, ...).
        let mut fallback = Catalog::embedded();
        let fallback_etag = fallback
            .refresh(&client, catalog::MODELS_DEV_URL, None)
            .await;
        incoming.merge(fallback.models);
        if etag.is_none() {
            etag = fallback_etag;
        }
    }
    working.merge(incoming.models);
    working.merge_config(&config);
    crate::antigravity::register_in_catalog(&mut working).await;
    if let Ok(mut guard) = catalog.write() {
        *guard = working.clone();
    }
    if let Some(etag) = etag {
        let body = serde_json::to_string(&working.models).unwrap_or_default();
        let _ = store.kv_set(
            "catalog.etag",
            &serde_json::json!({"etag": etag, "body": body}),
        );
    }
}

/// Picks a free model for utility work (session titles, commit messages).
/// Prefers OpenCode Go's `beam-free`, then any model whose id contains `free`.
pub fn free_model(catalog: &Catalog) -> Option<ModelRef> {
    for (provider, model) in [("opencode-go", "beam-free"), ("opencode", "beam-free")] {
        if catalog.model(provider, model).is_some() {
            return Some(ModelRef {
                provider_id: provider.into(),
                model_id: model.into(),
                variant: None,
            });
        }
    }
    for (provider_id, provider) in &catalog.models.providers {
        for model_id in provider.models.keys() {
            if model_id.to_ascii_lowercase().contains("free") {
                return Some(ModelRef {
                    provider_id: provider_id.clone(),
                    model_id: model_id.clone(),
                    variant: None,
                });
            }
        }
    }
    None
}

/// Resolves catalog models and credentials into concrete provider adapters.
pub struct CatalogModelFactory {
    pub catalog: Arc<RwLock<Catalog>>,
    pub credentials: Option<Arc<CredentialManager>>,
    pub http: reqwest::Client,
}

impl CatalogModelFactory {
    pub fn new(catalog: Arc<RwLock<Catalog>>, credentials: Option<Arc<CredentialManager>>) -> Self {
        Self {
            catalog,
            credentials,
            http: reqwest::Client::builder()
                .connect_timeout(std::time::Duration::from_secs(20))
                .build()
                .expect("reqwest client"),
        }
    }

    fn resolve(
        &self,
        model: &ModelRef,
    ) -> Result<(ModelInfo, String, kern_schema::Protocol, ClientConfig), ProviderError> {
        let (provider, info) = {
            let catalog = self
                .catalog
                .read()
                .map_err(|_| ProviderError::Transport("catalog lock poisoned".into()))?;
            let (provider, info) = catalog
                .model(&model.provider_id, &model.model_id)
                .ok_or_else(|| {
                    ProviderError::InvalidRequest(format!(
                        "unknown model {}/{}; refresh the catalog or pick another model",
                        model.provider_id, model.model_id
                    ))
                })?;
            (provider.clone(), info.clone())
        };
        let (base_url, protocol) = resolve_endpoint(&provider, &info);
        if base_url.is_empty() {
            return Err(ProviderError::InvalidRequest(format!(
                "provider {} has no inference base URL",
                provider.id
            )));
        }

        let mut api_key = None;
        for env in &provider.env {
            if let Ok(value) = std::env::var(env) {
                if !value.trim().is_empty() {
                    api_key = Some(value);
                    break;
                }
            }
        }
        let integration = provider
            .integration_id
            .clone()
            .unwrap_or_else(|| provider.id.clone());
        let mut org_id = None;
        if api_key.is_none() {
            if let Some(credentials) = &self.credentials {
                if let Ok(Some(record)) = credentials.load(&integration) {
                    api_key = Some(record.secret.access_token.clone());
                    org_id = record.secret.org_id.clone();
                }
            }
        }
        Ok((
            info,
            base_url,
            protocol,
            ClientConfig {
                api_key,
                org_id,
                ..Default::default()
            },
        ))
    }
}

impl ModelFactory for CatalogModelFactory {
    fn build(&self, model: &ModelRef) -> Result<Arc<dyn LanguageModel>, ProviderError> {
        let (info, base_url, protocol, config) = self.resolve(model)?;
        let adapter = build_model(
            self.http.clone(),
            &model.provider_id,
            info,
            base_url,
            protocol,
            config,
        )?;
        Ok(Arc::from(adapter))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_model_prefers_beam_free() {
        let catalog = load_catalog();
        let model = free_model(&catalog).expect("free model");
        assert_eq!(model.provider_id, "opencode-go");
        assert_eq!(model.model_id, "beam-free");
    }

    #[test]
    fn unknown_model_is_actionable() {
        let factory = CatalogModelFactory::new(Arc::new(RwLock::new(load_catalog())), None);
        let error = factory
            .build(&ModelRef {
                provider_id: "nope".into(),
                model_id: "nope".into(),
                variant: None,
            })
            .err()
            .expect("error");
        assert!(error.to_string().contains("unknown model"));
    }

    #[test]
    fn resolves_console_go_endpoint_with_env_key() {
        std::env::set_var("OPENCODE_API_KEY", "test-key");
        let factory = CatalogModelFactory::new(Arc::new(RwLock::new(load_catalog())), None);
        let (info, base, protocol, config) = factory
            .resolve(&ModelRef {
                provider_id: "opencode-go".into(),
                model_id: "glm-5.3".into(),
                variant: None,
            })
            .expect("resolve");
        assert_eq!(base, catalog::console::GO_OPENAI_BASE);
        assert_eq!(protocol, kern_schema::Protocol::ChatCompletions);
        assert_eq!(config.api_key.as_deref(), Some("test-key"));
        assert_eq!(info.name, "GLM 5.3");
        std::env::remove_var("OPENCODE_API_KEY");
    }
}
