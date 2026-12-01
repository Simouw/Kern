use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{bail, Context, Result};
use async_trait::async_trait;
use clap::{Args, Parser, Subcommand};
use kern_agent::{AgentEngine, ApprovalRequest, Approver, RunOptions};
use kern_auth::{
    ConsoleClient, CredentialManager, CredentialRecord, FileVault, KeyringBackend, Secret,
    SecretBackend,
};
use kern_core::{load_config, AgentRegistry, Paths};
use kern_mcp::tool_definitions;
use kern_provider::Catalog;
use kern_schema::{Message, MessageId, Part, PartData, PartId, Role, Session};
use kern_server::{
    bind, generate_token, refresh_catalog, serve, AppState, CatalogModelFactory, ReManager,
    StudioManager,
};
use kern_storage::import::{self, ImportOptions};
use kern_storage::Store;
use kern_tools::ToolRegistry;
use serde_json::json;
use tokio_util::sync::CancellationToken;

#[derive(Parser)]
#[command(
    name = "kern",
    version,
    about = "Kern — local coding agent, UI workbench, internal MCP, and Rust engine"
)]
struct Cli {
    /// Override the SQLite database path.
    #[arg(long, global = true, env = "KERN_DB")]
    db: Option<PathBuf>,
    #[arg(long, global = true)]
    verbose: bool,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Run the local HTTP server (headless or for the desktop shell).
    Serve(ServeArgs),
    /// Run one prompt headlessly in a workspace.
    Run(RunArgs),
    /// List models from the catalog.
    Models {
        #[arg(long)]
        json: bool,
    },
    /// Manage provider credentials.
    Auth {
        #[command(subcommand)]
        command: AuthCommands,
    },
    /// Import an OpenCode database (read-only source).
    Migrate(MigrateArgs),
    /// Diagnose the local installation.
    Doctor,
    /// Show OpenCode Console / Go usage.
    Usage,
    /// List built-in internal MCP skills and external servers configured in `kern.json`.
    Mcp,
    /// Run Kern's built-in internal MCP server over stdio JSON-RPC 2.0.
    McpServer {
        #[arg(long)]
        dir: Option<PathBuf>,
    },
}

#[derive(Args)]
struct ServeArgs {
    #[arg(long, default_value = "127.0.0.1")]
    host: String,
    #[arg(long, default_value_t = 0)]
    port: u16,
    /// Serve a built UI directory.
    #[arg(long)]
    ui: Option<PathBuf>,
    /// Fixed session token (default: random per process).
    #[arg(long, env = "KERN_TOKEN", hide_env_values = true)]
    token: Option<String>,
    /// Required to bind a non-loopback interface.
    #[arg(long)]
    allow_remote: bool,
    /// Do not fetch the remote model catalog.
    #[arg(long, env = "KERN_CATALOG_OFFLINE")]
    offline: bool,
    /// Open the UI in a browser.
    #[arg(long)]
    open: bool,
}

#[derive(Args)]
struct RunArgs {
    /// Prompt text.
    #[arg(required = true)]
    prompt: Vec<String>,
    #[arg(long)]
    dir: Option<PathBuf>,
    /// `provider/model[#variant]`.
    #[arg(long)]
    model: Option<String>,
    #[arg(long, default_value = "build")]
    agent: String,
    /// Approve every permission request (non-interactive).
    #[arg(long)]
    yes: bool,
    #[arg(long)]
    max_steps: Option<u32>,
}

#[derive(Subcommand)]
enum AuthCommands {
    /// Connect a provider (device flow or API key).
    Login {
        #[arg(default_value = "opencode")]
        provider: String,
        #[arg(long)]
        server: Option<String>,
        /// Store an API key instead of using the device flow.
        #[arg(long, env = "OPENCODE_API_KEY", hide_env_values = true)]
        api_key: Option<String>,
        #[arg(long)]
        no_open: bool,
    },
    /// List stored credentials (never prints secrets).
    List,
    /// Remove stored credentials for a provider.
    Logout { provider: String },
}

#[derive(Args)]
struct MigrateArgs {
    /// Source OpenCode database (default: ~/.local/share/opencode/opencode.db).
    #[arg(long)]
    source: Option<PathBuf>,
    #[arg(long)]
    dry_run: bool,
    #[arg(long)]
    apply: bool,
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    init_tracing(cli.verbose);
    if let Err(error) = run(cli).await {
        eprintln!("kern: {error}");
        std::process::exit(1);
    }
}

fn init_tracing(verbose: bool) {
    let level = if verbose { "debug" } else { "info" };
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(level));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .with_writer(std::io::stderr)
        .try_init();
}

async fn run(cli: Cli) -> Result<()> {
    let paths = Paths::discover();
    paths.ensure().context("create Kern directories")?;
    let database = cli.db.clone().unwrap_or_else(|| paths.database());
    let store =
        Arc::new(Store::open(&database).with_context(|| format!("open {}", database.display()))?);
    let config = load_config(Some(&std::env::current_dir()?));
    let credentials = credential_backend(&paths)
        .ok()
        .map(|backend| Arc::new(CredentialManager::new(store.clone(), backend)));

    match cli.command {
        Commands::Serve(args) => cmd_serve(args, store, config, paths, credentials).await,
        Commands::Run(args) => cmd_run(args, store, config, credentials).await,
        Commands::Models { json } => cmd_models(json, config).await,
        Commands::Auth { command } => cmd_auth(command, store, paths).await,
        Commands::Migrate(args) => cmd_migrate(args, store),
        Commands::Doctor => cmd_doctor(&paths, &database, &store, &config).await,
        Commands::Usage => cmd_usage(store, paths).await,
        Commands::Mcp => cmd_mcp(&config).await,
        Commands::McpServer { dir } => cmd_mcp_server(dir, &paths).await,
    }
}

async fn engine(
    store: Arc<Store>,
    credentials: Option<Arc<CredentialManager>>,
    config: kern_schema::Config,
    studio: Option<Arc<StudioManager>>,
    re: Option<Arc<ReManager>>,
) -> Result<(Arc<AgentEngine>, Arc<std::sync::RwLock<Catalog>>)> {
    let catalog = Arc::new(std::sync::RwLock::new(Catalog::embedded()));
    if let Ok(mut guard) = catalog.write() {
        guard.merge_config(&config);
    }
    let mcp_auth = credentials.as_ref().map(|credentials| {
        Arc::new(kern_mcp::CredentialTokenProvider::new(credentials.clone()))
            as Arc<dyn kern_mcp::McpTokenProvider>
    });
    let factory = Arc::new(CatalogModelFactory::new(catalog.clone(), credentials));
    let mut tools = ToolRegistry::builtin();
    for (name, result) in
        kern_mcp::register_tools_with_auth(&mut tools, &config.mcp, mcp_auth).await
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
    let plugin_workspace =
        std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    for (name, result) in kern_plugin::runtime::register_tools(
        &mut tools,
        &config.plugins,
        t3_enabled,
        &plugin_workspace,
    )
    .await
    {
        match result {
            Ok(count) => tracing::info!(plugin = %name, tools = count, "plugin tools registered"),
            Err(error) => tracing::warn!(plugin = %name, %error, "plugin unavailable"),
        }
    }
    if let Some(studio) = &studio {
        kern_server::studio_tools::register(&mut tools, studio.clone());
        kern_server::git_tools::register(&mut tools);
    }
    if let Some(re) = &re {
        kern_server::re_tools::register(&mut tools, re.clone());
    }
    Ok((
        Arc::new(AgentEngine::new(
            store,
            factory,
            tools,
            AgentRegistry::builtin(),
            config,
        )),
        catalog,
    ))
}

async fn cmd_serve(
    args: ServeArgs,
    store: Arc<Store>,
    config: kern_schema::Config,
    paths: Paths,
    credentials: Option<Arc<CredentialManager>>,
) -> Result<()> {
    let loopback = matches!(args.host.as_str(), "127.0.0.1" | "localhost" | "::1");
    if !loopback && !args.allow_remote {
        bail!(
            "refusing to bind {host}; pass --allow-remote to listen beyond loopback",
            host = args.host
        );
    }
    let studio = Arc::new(StudioManager::new(paths.workspaces()));
    let re = Arc::new(ReManager::new(paths.workspaces().join("re")));
    let (engine, catalog) = engine(
        store.clone(),
        credentials.clone(),
        config.clone(),
        Some(studio.clone()),
        Some(re.clone()),
    )
    .await?;
    if let Ok(mut guard) = catalog.write() {
        guard.merge_config(&config);
    }
    let token = args.token.unwrap_or_else(generate_token);
    let ui = args.ui.or_else(|| {
        let default = PathBuf::from("ui/dist");
        default.exists().then_some(default)
    });
    let mut state = AppState::new(store.clone(), engine, token.clone())
        .with_catalog_arc(catalog)
        .with_config(config.clone())
        .with_re_arc(re)
        .with_credentials(credentials.clone().unwrap_or_else(|| {
            Arc::new(CredentialManager::new(
                store.clone(),
                Arc::new(kern_auth::MemoryBackend::default()),
            ))
        }));
    if let Some(ui) = ui {
        state = state.with_ui(ui);
    }

    if !args.offline {
        let catalog = state.catalog.clone();
        let store_for_catalog = store.clone();
        tokio::spawn(async move {
            refresh_catalog(catalog, store_for_catalog, config).await;
        });
    }

    let listener = bind(&args.host, args.port).await?;
    let address = listener.local_addr()?;
    let url = format!("http://{address}/?token={token}");
    println!("Kern server: {url}");
    println!("session token: {token}");
    if args.open {
        let _ = open::that(&url);
    }
    serve(state, listener).await?;
    Ok(())
}

struct CliApprover {
    allow_all: bool,
}

#[async_trait]
impl Approver for CliApprover {
    async fn ask(&self, request: &ApprovalRequest) -> bool {
        if self.allow_all {
            return true;
        }
        if !std::io::stdin().is_terminal() {
            eprintln!(
                "denied {} (non-interactive; use --yes to approve)",
                request.title
            );
            return false;
        }
        eprintln!("\npermission requested: {}", request.title);
        eprint!("allow? [y/N] ");
        use std::io::Write;
        let _ = std::io::stderr().flush();
        let mut line = String::new();
        if std::io::stdin().read_line(&mut line).is_err() {
            return false;
        }
        matches!(line.trim(), "y" | "Y" | "yes")
    }
}

async fn cmd_run(
    args: RunArgs,
    store: Arc<Store>,
    config: kern_schema::Config,
    credentials: Option<Arc<CredentialManager>>,
) -> Result<()> {
    let directory = args.dir.clone().unwrap_or(std::env::current_dir()?);
    let project = store.project_for_directory(&directory)?;
    let mut session = Session::new(project.id.clone(), project.worktree.clone());
    session.agent = Some(args.agent.clone());
    if let Some(model) = &args.model {
        session.model = Some(
            kern_schema::Config::parse_model_ref(model)
                .context("model must be `provider/model[#variant]`")?,
        );
    } else if let Some(model) = &config.model {
        session.model = kern_schema::Config::parse_model_ref(model);
    }
    store.create_session(&session)?;
    simulate_user_message(&store, &session, &args.prompt.join(" "))?;

    let never_ask = config.never_ask_permissions;
    let re = Arc::new(ReManager::new(directory.join(".kern/re")));
    let (engine, _catalog) = engine(store.clone(), credentials, config, None, Some(re)).await?;
    let mut options = RunOptions::new(session.id.clone());
    options.never_ask = never_ask;
    options.agent = Some(args.agent);
    options.model = session.model.clone();
    options.max_steps = args.max_steps;
    options.approver = Arc::new(CliApprover {
        allow_all: args.yes,
    });
    options.cancel = CancellationToken::new();
    let outcome = engine.run(options).await?;

    // Print the last assistant text so headless runs are useful in CI.
    let parts = store.list_session_parts(&session.id)?;
    let messages = store.list_messages(&session.id)?;
    let last_assistant = messages
        .iter()
        .rev()
        .find(|message| message.role == Role::Assistant);
    if let Some(message) = last_assistant {
        let text: String = parts
            .iter()
            .filter(|part| part.message_id == message.id)
            .filter_map(|part| part.data.as_text())
            .collect::<Vec<_>>()
            .join("\n");
        if !text.trim().is_empty() {
            println!("{text}");
        }
    }
    eprintln!(
        "\n[session {} · {} step(s) · {} tokens · ${:.4}{}]",
        session.id,
        outcome.steps,
        outcome.tokens.total(),
        outcome.cost,
        if outcome.interrupted {
            " · interrupted"
        } else {
            ""
        }
    );
    Ok(())
}

fn simulate_user_message(store: &Store, session: &Session, text: &str) -> Result<()> {
    let now = kern_schema::now_ms();
    let message = Message {
        id: MessageId::new(),
        session_id: session.id.clone(),
        role: Role::User,
        seq: store.next_seq(&session.id)?,
        time_created: now,
        time_updated: now,
        model: None,
        agent: None,
    };
    store.add_message(&message)?;
    store.put_part(&Part {
        id: PartId::new(),
        message_id: message.id.clone(),
        session_id: session.id.clone(),
        ordinal: 0,
        data: PartData::Text { text: text.into() },
        time_created: now,
        time_updated: now,
    })?;
    Ok(())
}

async fn cmd_models(json: bool, config: kern_schema::Config) -> Result<()> {
    let mut catalog = Catalog::embedded();
    if std::env::var_os("KERN_CATALOG_OFFLINE").is_none() {
        let client = reqwest::Client::new();
        catalog
            .refresh(&client, kern_provider::catalog::CATALOG_URL, None)
            .await;
        if catalog.models.providers.len() < 20 {
            let mut fallback = Catalog::embedded();
            fallback
                .refresh(&client, kern_provider::catalog::MODELS_DEV_URL, None)
                .await;
            catalog.merge(fallback.models);
        }
    }
    catalog.merge_config(&config);
    let mut models = catalog.flat_models();
    models.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    if json {
        let values: Vec<_> = models
            .into_iter()
            .map(|(provider, id, model)| {
                json!({
                    "id": format!("{provider}/{id}"),
                    "providerID": provider,
                    "modelID": id,
                    "name": model.name,
                    "context": model.limit.context,
                    "output": model.limit.output,
                    "reasoning": model.reasoning,
                    "toolCall": model.tool_call,
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&values)?);
        return Ok(());
    }
    for (provider, id, model) in models {
        println!(
            "{provider}/{id}\t{}\t{}k ctx{}",
            model.name,
            model.limit.context / 1000,
            if model.reasoning { "\treasoning" } else { "" }
        );
    }
    Ok(())
}

fn credential_backend(paths: &Paths) -> Result<Arc<dyn SecretBackend>> {
    if keyring_available() {
        return Ok(Arc::new(KeyringBackend::default()));
    }
    let passphrase = std::env::var("KERN_VAULT_PASSPHRASE").ok().or_else(|| {
        if std::io::stdin().is_terminal() {
            rpassword::prompt_password("Vault passphrase: ").ok()
        } else {
            None
        }
    });
    let Some(passphrase) = passphrase else {
        bail!("no OS keyring available; set KERN_VAULT_PASSPHRASE to use the encrypted vault");
    };
    Ok(Arc::new(FileVault::open(paths.vault(), &passphrase)?))
}

fn keyring_available() -> bool {
    let backend = KeyringBackend::new("kern-probe");
    let usable = backend
        .set("probe", "1")
        .and_then(|_| backend.get("probe"))
        .map(|value| value.as_deref() == Some("1"))
        .unwrap_or(false);
    let _ = backend.delete("probe");
    usable
}

async fn cmd_auth(command: AuthCommands, store: Arc<Store>, paths: Paths) -> Result<()> {
    let backend = credential_backend(&paths)?;
    let manager = Arc::new(CredentialManager::new(store, backend));
    match command {
        AuthCommands::List => {
            let metas = manager.list()?;
            if metas.is_empty() {
                println!("No credentials stored.");
            }
            for meta in metas {
                let org = meta
                    .metadata
                    .get("orgName")
                    .and_then(|value| value.as_str())
                    .unwrap_or("-");
                println!(
                    "{}\t{}\t{}\t{}\t{}",
                    meta.integration_id,
                    meta.label,
                    meta.method_id.as_deref().unwrap_or("-"),
                    if meta.active { "active" } else { "inactive" },
                    org
                );
            }
            Ok(())
        }
        AuthCommands::Logout { provider } => {
            let metas = manager.list()?;
            let mut removed = 0;
            for meta in metas {
                if meta.integration_id == provider {
                    manager.remove(&meta.id)?;
                    removed += 1;
                }
            }
            println!("removed {removed} credential(s) for {provider}");
            Ok(())
        }
        AuthCommands::Login {
            provider,
            server,
            api_key,
            no_open,
        } => {
            let server = server
                .unwrap_or_else(|| kern_provider::catalog::console::DEFAULT_SERVER.to_string());
            if let Some(key) = api_key {
                let secret = Secret {
                    access_token: key,
                    refresh_token: None,
                    expires_at: None,
                    org_id: None,
                    org_name: None,
                    server: Some(server.clone()),
                };
                save_credential(
                    &manager,
                    &provider,
                    &format!("{provider} API key"),
                    "key",
                    secret,
                )?;
                println!("{provider} API key stored.");
                return Ok(());
            }
            if provider != "opencode" {
                bail!("provider `{provider}` needs --api-key (only opencode has a device flow)");
            }
            let client = ConsoleClient::new(server.clone());
            let code = client.request_device_code().await?;
            println!(
                "Open this URL to approve Kern:\n  {}",
                code.verification_uri_complete
            );
            println!("Code: {}", code.user_code);
            if !no_open {
                let _ = open::that(&code.verification_uri_complete);
            }
            let token = client.wait_for_token(&code, |_| {}).await?;
            let (user, orgs) = match client.user(&token.access_token).await {
                Ok(user) => (
                    Some(user),
                    client.orgs(&token.access_token).await.unwrap_or_default(),
                ),
                Err(_) => (None, Vec::new()),
            };
            let org = kern_auth::console::pick_org(&orgs, token.org_id.as_deref());
            let mut secret = kern_auth::console::secret_from_token(
                token,
                &server,
                org.as_ref().map(|org| org.name.clone()),
            );
            if secret.org_id.is_none() {
                secret.org_id = org.as_ref().map(|org| org.id.clone());
            }
            let label = user
                .as_ref()
                .map(|user| user.email.clone())
                .unwrap_or_else(|| "OpenCode Console account".into());
            save_credential(&manager, "opencode", &label, "device", secret)?;
            println!("Connected to OpenCode Console.");
            Ok(())
        }
    }
}

fn save_credential(
    manager: &CredentialManager,
    integration: &str,
    label: &str,
    method: &str,
    secret: Secret,
) -> Result<()> {
    let record = CredentialRecord {
        id: format!("{integration}-{}", ulid::Ulid::new()),
        integration_id: integration.into(),
        label: label.into(),
        method_id: Some(method.into()),
        active: true,
        secret,
    };
    manager.save(&record)?;
    Ok(())
}

fn cmd_migrate(args: MigrateArgs, store: Arc<Store>) -> Result<()> {
    let source = args
        .source
        .or_else(import::default_source_db)
        .context("no OpenCode database found; pass --source")?;
    if args.apply && args.dry_run {
        bail!("choose either --dry-run or --apply");
    }
    let report = if args.apply {
        import::apply(&store, &source, &ImportOptions::default())?
    } else {
        import::inspect(&source)?
    };
    print!("{report}");
    if let Some(config) = import::default_source_config() {
        println!(
            "OpenCode config detected at {}: provider/MCP config import is manual in this build (see docs/MIGRATION.md).",
            config.display()
        );
    }
    Ok(())
}

async fn cmd_doctor(
    paths: &Paths,
    database: &Path,
    store: &Store,
    config: &kern_schema::Config,
) -> Result<()> {
    let checks = [
        ("config", "ok".to_string()),
        ("database", database.display().to_string()),
        (
            "database.readable",
            store
                .list_projects()
                .map(|p| format!("{} project(s)", p.len()))
                .unwrap_or_else(|error| format!("error: {error}")),
        ),
        (
            "ui",
            if PathBuf::from("ui/dist/index.html").exists() {
                "built".into()
            } else {
                "not built (cd ui && npm install && npm run build)".into()
            },
        ),
        (
            "keyring",
            if keyring_available() {
                "available".into()
            } else {
                "unavailable; encrypted vault fallback".into()
            },
        ),
        (
            "vault.passphrase",
            if std::env::var("KERN_VAULT_PASSPHRASE").is_ok() {
                "set".into()
            } else {
                "unset".into()
            },
        ),
        (
            "opencode.database",
            import::default_source_db()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| "not found (import optional)".into()),
        ),
        (
            "plugins.enabled",
            config
                .plugins
                .iter()
                .filter(|plugin| plugin.enabled)
                .count()
                .to_string(),
        ),
    ];
    for (name, value) in checks {
        println!("{name:24} {value}");
    }
    let catalog = if std::env::var_os("KERN_CATALOG_OFFLINE").is_some() {
        "disabled (KERN_CATALOG_OFFLINE)".to_string()
    } else {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(4))
            .build()?;
        client
            .head(kern_provider::CATALOG_URL)
            .send()
            .await
            .map(|response| format!("HTTP {}", response.status().as_u16()))
            .unwrap_or_else(|error| format!("unreachable ({error})"))
    };
    println!("{:24} {catalog}", "catalog");
    println!("{:24} {}", "paths.config", paths.config.display());
    Ok(())
}

async fn cmd_usage(store: Arc<Store>, paths: Paths) -> Result<()> {
    let backend = credential_backend(&paths)?;
    let manager = CredentialManager::new(store, backend);
    let Some(record) = manager.load("opencode")? else {
        bail!("not connected to OpenCode Console; run `rcode auth login opencode`");
    };
    let server = record
        .secret
        .server
        .clone()
        .unwrap_or_else(|| kern_provider::catalog::console::DEFAULT_SERVER.to_string());
    let client = ConsoleClient::new(server);
    let Some(record) = manager.ensure_fresh("opencode", &client, 60_000).await? else {
        bail!("OpenCode credential expired; reconnect");
    };
    let Some(org) = record.secret.org_id.clone() else {
        bail!("no workspace selected; reconnect with an OpenCode Console account");
    };
    match client.go_usage(&record.secret.access_token, &org).await? {
        Some(usage) => {
            for (name, meter) in [
                ("rolling", &usage.rolling),
                ("weekly", &usage.weekly),
                ("monthly", &usage.monthly),
            ] {
                println!(
                    "{name:8} {:5.1}%  {}{}  resets {}",
                    meter.percent,
                    meter.status,
                    if meter.status == "rate-limited" {
                        " (limited)"
                    } else {
                        ""
                    },
                    meter.resets_at
                );
            }
        }
        None => println!("No Go subscription in workspace {org} (or not permitted)."),
    }
    let budgets = client
        .budgets(&record.secret.access_token, Some(&org))
        .await
        .unwrap_or_default();
    println!("{} budget(s)", budgets.len());
    Ok(())
}

async fn cmd_mcp(config: &kern_schema::Config) -> Result<()> {
    let cwd = std::env::current_dir().ok();
    let builtin = kern_mcp::internal::builtin_mcp_info(cwd.as_deref());
    println!(
        "{}: built-in internal MCP active ({} skill(s): {} RE, {} UI)",
        builtin.name, builtin.skill_count, builtin.re_skill_count, builtin.ui_skill_count
    );
    for tool in &builtin.tools {
        println!("  {tool}");
    }
    if let Some(rea_cli) = &builtin.host_rea_cli {
        println!("  host rea binary detected: {rea_cli}");
    }
    if config.mcp.servers.is_empty() {
        println!("No external MCP servers configured.");
        return Ok(());
    }
    for (name, server) in &config.mcp.servers {
        match kern_mcp::connect(name, server).await {
            Ok(client) => match client.list_tools().await {
                Ok(tools) => {
                    println!("{name}: {} tool(s)", tools.len());
                    for tool in tool_definitions(name, &tools) {
                        println!("  {}", tool.name);
                    }
                }
                Err(error) => println!("{name}: connected but tools/list failed: {error}"),
            },
            Err(error) => println!("{name}: {error}"),
        }
    }
    Ok(())
}

async fn cmd_mcp_server(dir: Option<PathBuf>, paths: &Paths) -> Result<()> {
    let workspace = dir
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from("."));
    let mut tools = ToolRegistry::builtin();
    let studio = Arc::new(StudioManager::new(paths.workspaces()));
    let re = Arc::new(ReManager::new(paths.workspaces().join("re")));
    kern_server::studio_tools::register(&mut tools, studio);
    kern_server::re_tools::register(&mut tools, re);
    kern_server::git_tools::register(&mut tools);
    kern_mcp::internal::run_stdio_server(workspace, tools)
        .await
        .map_err(|err| anyhow::anyhow!(err))
}
