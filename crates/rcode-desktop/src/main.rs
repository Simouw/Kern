#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! R-Code desktop: one process, one embedded server, one webview.
//! No Electron, no Bun, no Node runtime.

use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use anyhow::{Context, Result};
use rcode_auth::{CredentialManager, FileVault, KeyringBackend, SecretBackend};
use rcode_core::{load_config, AgentRegistry, Paths};
use rcode_provider::Catalog;
use rcode_schema::Config;
use rcode_server::{
    bind, generate_token, serve, AppState, CatalogModelFactory, ReManager, StudioManager,
};
use rcode_storage::Store;
use rcode_tools::ToolRegistry;

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .init();

    let url = match start() {
        Ok(url) => url,
        Err(error) => {
            eprintln!("rcode-desktop: {error:#}");
            return;
        }
    };
    let target = match tauri::Url::parse(&url) {
        Ok(target) => target,
        Err(error) => {
            eprintln!("rcode-desktop: invalid server URL: {error}");
            return;
        }
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            tauri::WebviewWindowBuilder::new(
                app,
                "main",
                tauri::WebviewUrl::External(target.clone()),
            )
            .title("Kern")
            .inner_size(1440.0, 900.0)
            .min_inner_size(960.0, 640.0)
            .on_new_window(|url, _features| {
                if let Err((_status, reason)) =
                    rcode_server::workspace_api::open_external_url(url.as_str())
                {
                    tracing::warn!(%url, %reason, "failed to open external window URL");
                }
                tauri::webview::NewWindowResponse::Deny
            })
            .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to run the Kern desktop shell");
}

/// Starts the embedded server on a random loopback port and returns its URL
/// (including the per-process token).
fn start() -> Result<String> {
    let paths = Paths::discover();
    paths.ensure().context("create R-Code directories")?;
    let database = std::env::var_os("RCODE_DB")
        .map(PathBuf::from)
        .unwrap_or_else(|| paths.database());
    let store = Arc::new(Store::open(&database).context("open database")?);
    let config: Config = load_config(Some(&std::env::current_dir()?));
    let backend = credential_backend(&paths);
    let credentials = Arc::new(CredentialManager::new(store.clone(), backend));
    let catalog = Arc::new(RwLock::new(Catalog::embedded()));
    let factory = Arc::new(CatalogModelFactory::new(
        catalog.clone(),
        Some(credentials.clone()),
    ));
    let studio = Arc::new(StudioManager::new(paths.workspaces()));
    let re = Arc::new(ReManager::new(paths.workspaces().join("re")));
    let token = generate_token();
    let token_for_state = token.clone();

    let runtime = tokio::runtime::Runtime::new().context("create tokio runtime")?;
    let (state, listener) = runtime.block_on(async move {
        let mut tools = ToolRegistry::builtin();
        let mcp_auth = Some(
            Arc::new(rcode_mcp::CredentialTokenProvider::new(credentials.clone()))
                as Arc<dyn rcode_mcp::McpTokenProvider>,
        );
        for (name, result) in
            rcode_mcp::register_tools_with_auth(&mut tools, &config.mcp, mcp_auth).await
        {
            match result {
                Ok(count) => tracing::info!(server = %name, tools = count, "MCP tools registered"),
                Err(error) => tracing::warn!(server = %name, %error, "MCP server unavailable"),
            }
        }
        let t3_enabled = config
            .experimental
            .get("t3")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        let plugin_workspace = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        for (name, result) in rcode_plugin::runtime::register_tools(
            &mut tools,
            &config.plugins,
            t3_enabled,
            &plugin_workspace,
        )
        .await
        {
            match result {
                Ok(count) => {
                    tracing::info!(plugin = %name, tools = count, "plugin tools registered")
                }
                Err(error) => tracing::warn!(plugin = %name, %error, "plugin unavailable"),
            }
        }
        rcode_server::studio_tools::register(&mut tools, studio.clone());
        rcode_server::re_tools::register(&mut tools, re.clone());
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
            .with_studio_arc(studio)
            .with_re_arc(re);
        tokio::spawn(rcode_server::refresh_catalog(catalog, store, config));
        let listener = bind("127.0.0.1", 0).await?;
        let address = listener.local_addr()?;
        tracing::info!(%address, "embedded server listening");
        Ok::<_, anyhow::Error>((state, listener))
    })?;
    let address = listener.local_addr()?;
    let url = format!("http://{address}/?token={token}");

    // Keep the runtime alive for the lifetime of the process.
    std::thread::spawn(move || {
        runtime.block_on(async move {
            let server = tokio::spawn(async move {
                if let Err(error) = serve(state, listener).await {
                    tracing::error!(%error, "embedded server stopped");
                }
            });
            let _ = server.await;
            std::future::pending::<()>().await;
        });
    });
    std::thread::sleep(Duration::from_millis(120));
    Ok(url)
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
    tracing::warn!(
        "no OS keyring available; credentials are kept in memory for this desktop session"
    );
    Arc::new(rcode_auth::MemoryBackend::default())
}
