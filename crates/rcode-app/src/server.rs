//! Boots the engine + local HTTP server inside the desktop app.
//!
//! This is the same wiring as the Tauri shell (`rcode-desktop`): one process,
//! one embedded axum server on a random loopback port, one per-process token.
//! The GPUI layer only ever talks to that server over HTTP/SSE.

use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use anyhow::{Context, Result};
use rcode_auth::{CredentialManager, FileVault, KeyringBackend, SecretBackend};
use rcode_core::{load_config, AgentRegistry, Paths};
use rcode_provider::Catalog;
use rcode_schema::Config;
use rcode_server::{bind, generate_token, serve, AppState, CatalogModelFactory};
use rcode_storage::Store;
use rcode_tools::ToolRegistry;

use crate::backend::Backend;

pub struct Booted {
    pub backend: Backend,
    /// Kept alive for the whole process; dropping stops the engine runtime.
    pub runtime: tokio::runtime::Runtime,
}

pub fn boot() -> Result<Booted> {
    let paths = Paths::discover();
    paths.ensure().context("create R-Code directories")?;
    let database = std::env::var_os("RCODE_DB")
        .map(PathBuf::from)
        .unwrap_or_else(|| paths.database());
    let store = Arc::new(Store::open(&database).context("open database")?);
    let config: Config = load_config(Some(&std::env::current_dir()?));
    let credentials = Arc::new(CredentialManager::new(
        store.clone(),
        credential_backend(&paths),
    ));
    let catalog = Arc::new(RwLock::new(Catalog::embedded()));
    let factory = Arc::new(CatalogModelFactory::new(
        catalog.clone(),
        Some(credentials.clone()),
    ));
    let studio = Arc::new(rcode_server::StudioManager::new(paths.workspaces()));
    let token = generate_token();
    let token_for_state = token.clone();

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .worker_threads(4)
        .build()
        .context("create tokio runtime")?;

    let (state, listener) = runtime.block_on(async {
        let mut tools = ToolRegistry::builtin();
        for (name, result) in rcode_mcp::register_tools(&mut tools, &config.mcp).await {
            match result {
                Ok(count) => tracing::info!(server = %name, tools = count, "MCP tools registered"),
                Err(error) => tracing::warn!(server = %name, %error, "MCP server unavailable"),
            }
        }
        rcode_server::studio_tools::register(&mut tools, studio.clone());
        rcode_server::git_tools::register(&mut tools);
        let engine = Arc::new(rcode_agent::AgentEngine::new(
            store.clone(),
            factory,
            tools,
            AgentRegistry::builtin(),
            config.clone(),
        ));
        if let Ok(mut guard) = catalog.write() {
            guard.merge_config(&config);
        }
        let state = AppState::new(store.clone(), engine, token_for_state)
            .with_catalog_arc(catalog.clone())
            .with_config(config.clone())
            .with_credentials(credentials)
            .with_studio_arc(studio);
        tokio::spawn(rcode_server::refresh_catalog(catalog, store, config));
        let listener = bind("127.0.0.1", 0).await?;
        Ok::<_, anyhow::Error>((state, listener))
    })?;
    let address = listener.local_addr()?;

    runtime.spawn(async move {
        if let Err(error) = serve(state, listener).await {
            tracing::error!(%error, "embedded server stopped");
        }
    });

    // The listener is bound when `bind` returns; give the accept loop a moment
    // before the first request so boot is deterministic.
    std::thread::sleep(Duration::from_millis(40));
    let backend = Backend::new(format!("http://{address}"), token, &runtime);
    Ok(Booted { backend, runtime })
}

fn credential_backend(paths: &Paths) -> Arc<dyn SecretBackend> {
    let keyring = KeyringBackend::new("rcode");
    let probe = keyring
        .set("rcode-probe", "1")
        .and_then(|_| keyring.delete("rcode-probe"));
    if probe.is_ok() {
        return Arc::new(KeyringBackend::default());
    }
    if let Ok(passphrase) = std::env::var("RCODE_VAULT_PASSPHRASE") {
        if let Ok(vault) = FileVault::open(paths.vault(), &passphrase) {
            return Arc::new(vault);
        }
    }
    tracing::warn!("no OS keyring available; credentials are kept in memory for this session");
    Arc::new(rcode_auth::MemoryBackend::default())
}
