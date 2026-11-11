use std::sync::{Arc, RwLock};

use rcode_agent::ModelFactory;
use rcode_auth::CredentialManager;
use rcode_provider::{
    build_model, catalog, resolve_endpoint, Catalog, ClientConfig, LanguageModel,
};
use rcode_schema::llm::ProviderError;
use rcode_schema::session::ModelRef;
use rcode_schema::ModelInfo;
use rcode_storage::Store;

/// Loads the embedded catalog and optionally refreshes it from the network.
pub fn load_catalog() -> Catalog {
    Catalog::embedded()
}

/// Refreshes a catalog with ETag caching in the local KV store.
pub async fn refresh_catalog(catalog: Arc<RwLock<Catalog>>, store: Arc<Store>) {
    if std::env::var("RCODE_CATALOG_OFFLINE").is_ok() {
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
    let etag = working
        .refresh(
            &client,
            catalog::CATALOG_URL,
            cached
                .as_ref()
                .map(|(etag, body)| (etag.as_str(), body.as_str())),
        )
        .await;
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
    ) -> Result<(ModelInfo, String, rcode_schema::Protocol, ClientConfig), ProviderError> {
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
        assert_eq!(protocol, rcode_schema::Protocol::ChatCompletions);
        assert_eq!(config.api_key.as_deref(), Some("test-key"));
        assert_eq!(info.name, "GLM 5.3");
        std::env::remove_var("OPENCODE_API_KEY");
    }
}
