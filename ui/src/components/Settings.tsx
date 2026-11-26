import { createEffect, createMemo, createSignal, For, onCleanup, onMount, Show } from "solid-js";
import {
  api,
  authApi,
  mcpApi,
  pluginApi,
  type McpOAuthStatus,
  type McpServerConfig,
  type PluginInfo,
  loadToken,
  providerApi,
  type AuthState,
  type DeviceStart,
  type Meter,
  type Project,
  type ProviderInfo,
} from "../api";
import type { Lang, T } from "../i18n";
import { notify } from "../toast";
import { Icon } from "../kern/icons";

export type SettingsSection = "general" | "spaces" | "permissions" | "mcp" | "plugins" | "providers" | "connection" | "usage" | "shortcuts";

type Props = {
  t: T;
  lang: Lang;
  providers: Record<string, ProviderInfo>;
  initialSection?: SettingsSection;
  initialProvider?: string;
  onLanguage: (lang: Lang) => void;
  onToken: (token: string) => void;
  onProvidersChanged: () => void;
  onCatalogChanged: () => void;
  onConfigChanged?: () => void;
  onOpenSpace?: (id: string) => void;
};

type Usage = {
  connected: boolean;
  org?: { id?: string; name?: string };
  go?: { rolling: Meter; weekly: Meter; monthly: Meter };
  budgets?: unknown[];
};

const SECTION_LABELS: Record<SettingsSection, string> = {
  general: "General",
  spaces: "Spaces",
  permissions: "Permissions",
  providers: "Providers",
  mcp: "MCP",
  plugins: "Plugins",
  connection: "Connection",
  usage: "Usage",
  shortcuts: "Shortcuts",
};

export default function Settings(props: Props) {
  const [section, setSection] = createSignal<SettingsSection>(props.initialSection ?? "general");
  const [usage, setUsage] = createSignal<Usage | null>(null);
  const [auth, setAuth] = createSignal<AuthState | null>(null);
  const [device, setDevice] = createSignal<DeviceStart | null>(null);
  const [authError, setAuthError] = createSignal("");
  const [apiKey, setApiKey] = createSignal("");
  const [providerQuery, setProviderQuery] = createSignal(props.initialProvider ?? "");
  const [keyFor, setKeyFor] = createSignal<string | null>(null);
  const [providerKeys, setProviderKeys] = createSignal<Record<string, string>>({});
  const [providerStatus, setProviderStatus] = createSignal<Record<string, string>>({});
  const [savingProvider, setSavingProvider] = createSignal<string | null>(null);
  const [customId, setCustomId] = createSignal("");
  const [customName, setCustomName] = createSignal("");
  const [customBase, setCustomBase] = createSignal("");
  const [customProtocol, setCustomProtocol] = createSignal("chat-completions");
  const [customModels, setCustomModels] = createSignal("");
  const [customKey, setCustomKey] = createSignal("");
  const [neverAsk, setNeverAsk] = createSignal(false);
  const [savingPermissions, setSavingPermissions] = createSignal(false);
  const [spaces, setSpaces] = createSignal<Project[]>([]);
  const [mcpServers, setMcpServers] = createSignal<Record<string, McpServerConfig>>({});
  const [mcpStatus, setMcpStatus] = createSignal<Record<string, McpOAuthStatus>>({});
  const [mcpBusy, setMcpBusy] = createSignal<string | null>(null);
  const [plugins, setPlugins] = createSignal<PluginInfo[]>([]);
  let pollTimer: number | undefined;

  createEffect(() => {
    const next = props.initialSection ?? "general";
    setSection(next in SECTION_LABELS ? next : "general");
    if (props.initialProvider) setProviderQuery(props.initialProvider);
  });

  createEffect(() => {
    if (section() !== "spaces") return;
    void api.projects().then(setSpaces).catch(() => setSpaces([]));
  });

  async function loadMcp() {
    try {
      const servers = await mcpApi.servers();
      setMcpServers(servers);
      const statuses: Record<string, McpOAuthStatus> = {};
      await Promise.all(
        Object.entries(servers)
          .filter(([, server]) => server.type === "remote" && server.oauth)
          .map(async ([name]) => {
            statuses[name] = await mcpApi.oauthStatus(name).catch(() => ({ status: "idle" }));
          }),
      );
      setMcpStatus(statuses);
    } catch {
      setMcpServers({});
    }
  }

  createEffect(() => {
    if (section() === "mcp") void loadMcp();
    if (section() === "plugins") {
      void pluginApi.list().then(setPlugins).catch(() => setPlugins([]));
    }
  });

  onMount(() => {
    const timer = window.setInterval(() => {
      if (section() !== "mcp") return;
      for (const [name, server] of Object.entries(mcpServers())) {
        if (server.type !== "remote" || !server.oauth) continue;
        void mcpApi.oauthStatus(name).then((status) => {
          setMcpStatus((all) => ({ ...all, [name]: status }));
        });
      }
    }, 2000);
    onCleanup(() => window.clearInterval(timer));
  });

  async function connectMcp(name: string) {
    setMcpBusy(name);
    try {
      await mcpApi.oauthStart(name);
      let opened = false;
      for (let attempt = 0; attempt < 120; attempt++) {
        await new Promise((resolve) => setTimeout(resolve, 500));
        const status = await mcpApi.oauthStatus(name);
        setMcpStatus((all) => ({ ...all, [name]: status }));
        if (status.url && !opened) {
          opened = true;
          window.open(status.url, "_blank", "noopener,noreferrer");
        }
        if (status.status === "connected" || status.status === "error") {
          notify(
            status.status === "connected" ? `${name} connected.` : status.message ?? `${name} failed.`,
            { tone: status.status === "connected" ? "success" : "error", timeout: 3000 },
          );
          break;
        }
      }
    } catch (cause) {
      notify(String(cause), { tone: "error" });
    } finally {
      setMcpBusy(null);
    }
  }

  async function disconnectMcp(name: string) {
    setMcpBusy(name);
    try {
      await mcpApi.oauthDisconnect(name);
      setMcpStatus((all) => ({ ...all, [name]: { status: "idle" } }));
      notify(`${name} disconnected.`, { tone: "info", timeout: 1800 });
    } catch (cause) {
      notify(String(cause), { tone: "error" });
    } finally {
      setMcpBusy(null);
    }
  }

  const providerList = createMemo(() => {
    const query = providerQuery().trim().toLowerCase();
    return Object.values(props.providers)
      .filter((provider) => (query ? `${provider.id} ${provider.name}`.toLowerCase().includes(query) : true))
      .sort((a, b) => {
        if (Boolean(a.configured) !== Boolean(b.configured)) return a.configured ? -1 : 1;
        return a.name.localeCompare(b.name);
      });
  });

  const configuredCount = () => Object.values(props.providers).filter((provider) => provider.configured).length;
  const opencodeConnected = () =>
    Boolean(auth()?.credentials.some((credential) => credential.integrationID === "opencode"));

  async function refreshCatalog() {
    try {
      await api.refreshModels();
      props.onCatalogChanged();
      notify(props.t("settings.catalogRefreshed"), { tone: "success" });
    } catch (cause) {
      setAuthError(String(cause));
    }
  }

  async function saveProviderKey(provider: ProviderInfo) {
    const value = providerKeys()[provider.id]?.trim();
    if (!value) return;
    setSavingProvider(provider.id);
    try {
      const integration = provider.integrationId || provider.id;
      await authApi.storeKey(value, `${provider.name || provider.id} API key`, integration);
      setProviderKeys((keys) => ({ ...keys, [provider.id]: "" }));
      setProviderStatus((status) => ({ ...status, [provider.id]: props.t("settings.providerSaved") }));
      setKeyFor(null);
      props.onProvidersChanged();
      notify(`${provider.name || provider.id} connected`, { tone: "success" });
    } catch (cause) {
      setProviderStatus((status) => ({ ...status, [provider.id]: String(cause) }));
    } finally {
      setSavingProvider(null);
    }
  }

  async function addCustomProvider() {
    if (!customId().trim() || !customBase().trim() || !customModels().trim()) return;
    try {
      await providerApi.add({
        id: customId().trim(),
        name: customName().trim() || undefined,
        baseUrl: customBase().trim(),
        protocol: customProtocol(),
        apiKey: customKey().trim() || undefined,
        models: customModels()
          .split(",")
          .map((value) => value.trim())
          .filter(Boolean),
      });
      setCustomId("");
      setCustomName("");
      setCustomBase("");
      setCustomModels("");
      setCustomKey("");
      props.onProvidersChanged();
      notify(props.t("settings.providerAdded"), { tone: "success" });
    } catch (cause) {
      setAuthError(String(cause));
    }
  }

  function refreshAuth() {
    void authApi.list().then(setAuth).catch(() => undefined);
  }

  onMount(() => {
    void api.usage().then(setUsage).catch(() => undefined);
    void api.config().then((config) => setNeverAsk(Boolean(config.neverAskPermissions))).catch(() => undefined);
    refreshAuth();
  });

  async function toggleNeverAsk() {
    const next = !neverAsk();
    setSavingPermissions(true);
    try {
      const result = await api.setNeverAskPermissions(next);
      setNeverAsk(Boolean(result.neverAskPermissions));
      props.onConfigChanged?.();
      notify(props.t("settings.neverAskSaved"), { tone: next ? "info" : "success", timeout: 2200 });
    } catch (cause) {
      setAuthError(String(cause));
    } finally {
      setSavingPermissions(false);
    }
  }

  onCleanup(() => window.clearTimeout(pollTimer));

  async function startDevice() {
    setAuthError("");
    try {
      const start = await authApi.start();
      setDevice(start);
      poll(start);
    } catch (cause) {
      setAuthError(String(cause));
    }
  }

  function poll(start: DeviceStart) {
    window.clearTimeout(pollTimer);
    pollTimer = window.setTimeout(async () => {
      try {
        const result = await authApi.poll(start.id);
        if (result.status === "connected") {
          setDevice(null);
          refreshAuth();
          void api.usage().then(setUsage).catch(() => undefined);
          props.onProvidersChanged();
          notify(props.t("settings.connected"), { tone: "success" });
          return;
        }
        poll({ ...start, interval: result.interval ?? start.interval });
      } catch (cause) {
        setDevice(null);
        setAuthError(String(cause));
      }
    }, Math.max(2, start.interval) * 1000);
  }

  async function logout() {
    await authApi.logout("opencode").catch(() => undefined);
    refreshAuth();
    setUsage(null);
    props.onProvidersChanged();
  }

  async function saveKey() {
    if (!apiKey().trim()) return;
    try {
      await authApi.storeKey(apiKey().trim(), "API key (service account)");
      setApiKey("");
      refreshAuth();
      props.onProvidersChanged();
      notify(props.t("settings.providerSaved"), { tone: "success" });
    } catch (cause) {
      setAuthError(String(cause));
    }
  }

  function meterList(u: Usage) {
    if (!u.go) return [];
    return [
      { key: "ROLLING", meter: u.go.rolling },
      { key: "WEEKLY", meter: u.go.weekly },
      { key: "MONTHLY", meter: u.go.monthly },
    ];
  }

  const sectionLabel = createMemo(() => {
    switch (section()) {
      case "spaces":
        return "Spaces";
      case "shortcuts":
        return "Shortcuts";
      case "permissions":
        return props.t("settings.permissions");
      case "providers":
        return props.t("settings.providers");
      case "mcp":
        return "MCP servers";
      case "plugins":
        return "Plugins";
      case "connection":
        return props.t("settings.connection");
      case "usage":
        return props.t("settings.usageNav");
      default:
        return props.t("settings.general");
    }
  });

  return (
    <div class="settings">
      <header class="settings-head">
        <p class="micro">R-CODE · CONFIG</p>
        <h1 class="display small">{props.t("settings.title")}</h1>
      </header>

      <div class="settings-layout">
        <nav class="settings-nav" aria-label={props.t("settings.title")}>
          <button classList={{ active: section() === "general" }} onClick={() => setSection("general")}>
            <Icon name="sliders" size={15} /> {props.t("settings.general")}
          </button>
          <button classList={{ active: section() === "spaces" }} onClick={() => setSection("spaces")}>
            <Icon name="folder" size={15} /> Spaces
          </button>
          <button classList={{ active: section() === "permissions" }} onClick={() => setSection("permissions")}>
            <Icon name="shield" size={15} /> {props.t("settings.permissions")}
          </button>
          <button classList={{ active: section() === "shortcuts" }} onClick={() => setSection("shortcuts")}>
            <Icon name="keyboard" size={15} /> Shortcuts
          </button>
          <button classList={{ active: section() === "mcp" }} onClick={() => setSection("mcp")}>
            <Icon name="cpu" size={15} /> MCP
          </button>
          <button classList={{ active: section() === "plugins" }} onClick={() => setSection("plugins")}>
            <Icon name="layers" size={15} /> Plugins
          </button>
          <button classList={{ active: section() === "providers" }} onClick={() => setSection("providers")}>
            <Icon name="zap" size={15} /> {props.t("settings.providers")}
            <span class="settings-nav-count">{configuredCount()}</span>
          </button>
          <button classList={{ active: section() === "connection" }} onClick={() => setSection("connection")}>
            <Icon name="lock" size={15} /> {props.t("settings.connection")}
          </button>
          <button classList={{ active: section() === "usage" }} onClick={() => setSection("usage")}>
            <Icon name="grid" size={15} /> {props.t("settings.usageNav")}
          </button>
        </nav>

        <div class="settings-content">
          <header class="settings-pane-head">
            <h2>{sectionLabel()}</h2>
            <span class="settings-pane-sub">Kern local</span>
          </header>
          <Show when={section() === "general"}>
            <section class="settings-block">
              <div class="section-head">
                <p class="micro">{props.t("settings.appearance")}</p>
              </div>
              <div class="form-row">
                <label class="micro" for="lang">
                  {props.t("settings.language")}
                </label>
                <div class="segmented">
                  <button classList={{ active: props.lang === "fr" }} onClick={() => props.onLanguage("fr")}>
                    FR
                  </button>
                  <button classList={{ active: props.lang === "en" }} onClick={() => props.onLanguage("en")}>
                    EN
                  </button>
                </div>
              </div>
              <div class="form-row">
                <span class="micro">{props.t("settings.about")}</span>
                <p class="micro faint">{props.t("settings.version")}</p>
              </div>
            </section>
          </Show>

          <Show when={section() === "spaces"}>
            <section class="settings-block">
              <div class="section-head">
                <p class="micro">Spaces</p>
                <span class="micro faint">{spaces().length} projects</span>
              </div>
              <p class="settings-copy">
                A Space is a real folder. Kern reads and edits files there, inside the workspace only.
              </p>
              <div class="provider-list">
                <For each={spaces()} fallback={<p class="notification-empty">No projects yet.</p>}>
                  {(project) => (
                    <div class="provider-row">
                      <div class="provider-meta">
                        <span class="provider-name">{project.name ?? project.worktree.split(/[\\/]/).filter(Boolean).pop()}</span>
                        <span class="micro faint">{project.worktree}</span>
                      </div>
                      <button class="btn ghost small" onClick={() => props.onOpenSpace?.(project.id)}>
                        Open
                      </button>
                    </div>
                  )}
                </For>
              </div>
            </section>
          </Show>

          <Show when={section() === "shortcuts"}>
            <section class="settings-block">
              <div class="section-head">
                <p class="micro">Keyboard shortcuts</p>
                <span class="micro faint">⌘ on macOS · Ctrl elsewhere</span>
              </div>
              <div class="form-row"><span class="micro">Search chats, projects and actions</span><kbd class="kbd">⌘ K</kbd></div>
              <div class="form-row"><span class="micro">New chat</span><kbd class="kbd">⌘ N</kbd></div>
              <div class="form-row"><span class="micro">Open Settings</span><kbd class="kbd">⌘ ,</kbd></div>
              <div class="form-row"><span class="micro">Close the active chat tab</span><kbd class="kbd">⌘ W</kbd></div>
              <div class="form-row"><span class="micro">Open Studio</span><kbd class="kbd">Shift ⌘ D</kbd></div>
              <div class="form-row"><span class="micro">Send message</span><kbd class="kbd">Enter</kbd></div>
              <div class="form-row"><span class="micro">New line in the composer</span><kbd class="kbd">⇧ Enter</kbd></div>
            </section>
          </Show>

          <Show when={section() === "permissions"}>
            <section class="settings-block">
              <div class="section-head">
                <p class="micro">{props.t("settings.permissions")}</p>
                <span class="badge" classList={{ warn: neverAsk() }}>
                  <span class="status-dot" classList={{ ok: !neverAsk(), warn: neverAsk() }} />
                  {neverAsk() ? props.t("settings.neverAskOn") : props.t("settings.neverAskOff")}
                </span>
              </div>
              <p class="settings-copy">{props.t("settings.neverAskHint")}</p>
              <div class="form-row permission-toggle-row">
                <div>
                  <span class="micro">{props.t("settings.neverAsk")}</span>
                  <p class="micro faint">{props.t("settings.neverAskToggleHint")}</p>
                </div>
                <button
                  class="rc-switch"
                  classList={{ on: neverAsk() }}
                  role="switch"
                  aria-checked={neverAsk()}
                  aria-label={props.t("settings.neverAsk")}
                  disabled={savingPermissions()}
                  onClick={() => void toggleNeverAsk()}
                >
                  <span />
                </button>
              </div>
              <Show when={neverAsk()}>
                <div class="rc-permission-warning">
                  <Icon name="alert" size={15} />
                  <p>{props.t("settings.neverAskWarning")}</p>
                </div>
              </Show>
              <div class="rc-permission-facts">
                <div><Icon name="check" size={13} /><span>{props.t("settings.neverAskFactDeny")}</span></div>
                <div><Icon name="check" size={13} /><span>{props.t("settings.neverAskFactPath")}</span></div>
                <div><Icon name="check" size={13} /><span>{props.t("settings.neverAskFactSecrets")}</span></div>
              </div>
            </section>
          </Show>

          <Show when={section() === "mcp"}>
            <section class="settings-block">
              <div class="section-head">
                <p class="micro">MCP servers</p>
                <button class="btn ghost small" onClick={() => void loadMcp()}>
                  <Icon name="refresh" size={13} /> Refresh
                </button>
              </div>
              <p class="settings-copy">
                Remote servers with OAuth are authorized in your browser. Tokens stay in the local credential vault.
              </p>
              <div class="provider-list">
                <For each={Object.entries(mcpServers())} fallback={<p class="notification-empty">No MCP servers configured.</p>}>
                  {([name, server]) => (
                    <div class="provider-row">
                      <div class="provider-meta">
                        <span class="provider-name">{name}</span>
                        <span class="micro faint">
                          {server.type === "remote" ? server.url : "local stdio"}
                        </span>
                      </div>
                      <Show when={server.type === "remote" && server.oauth}>
                        <span class={`mission-badge ${mcpStatus()[name]?.status === "connected" ? "success" : mcpStatus()[name]?.status === "error" ? "attention" : "idle"}`}>
                          {mcpStatus()[name]?.status ?? "idle"}
                        </span>
                        <button
                          class="btn ghost small"
                          disabled={mcpBusy() === name}
                          onClick={() =>
                            mcpStatus()[name]?.status === "connected"
                              ? void disconnectMcp(name)
                              : void connectMcp(name)
                          }
                        >
                          {mcpStatus()[name]?.status === "connected" ? "Disconnect" : "Connect"}
                        </button>
                      </Show>
                      <Show when={server.type === "local"}>
                        <span class="micro faint">stdio</span>
                      </Show>
                    </div>
                  )}
                </For>
              </div>
            </section>
          </Show>

          <Show when={section() === "plugins"}>
            <section class="settings-block">
              <div class="section-head">
                <p class="micro">Plugins</p>
                <span class="micro faint">{plugins().filter((plugin) => plugin.enabled).length} enabled</span>
              </div>
              <p class="settings-copy">
                Plugins are declared in rcode.json. T3 Node bridges require experimental.t3 = true and a signed-off portability sheet.
              </p>
              <div class="provider-list">
                <For each={plugins()} fallback={<p class="notification-empty">No plugins configured.</p>}>
                  {(plugin) => (
                    <div class="provider-row">
                      <div class="provider-meta">
                        <span class="provider-name">{plugin.id}</span>
                        <span class="micro faint">
                          {plugin.runtime ?? "runtime?"} · {plugin.manifest ?? "no manifest"} · {plugin.capabilities.join(", ") || "no capabilities"}
                        </span>
                      </div>
                      <span class={`mission-badge ${plugin.enabled ? "success" : "idle"}`}>
                        {plugin.enabled ? "enabled" : "disabled"}
                      </span>
                    </div>
                  )}
                </For>
              </div>
            </section>
          </Show>

          <Show when={section() === "providers"}>
            <section class="settings-block">
              <div class="section-head">
                <p class="micro">{props.t("settings.providers")}</p>
                <div class="row">
                  <span class="micro faint">
                    {props.t("settings.connectedCount", {
                      active: configuredCount(),
                      total: Object.keys(props.providers).length,
                    })}
                  </span>
                  <button class="btn ghost small" onClick={() => void refreshCatalog()}>
                    <Icon name="refresh" size={13} /> {props.t("settings.refreshCatalog")}
                  </button>
                </div>
              </div>
              <p class="settings-copy settings-provider-hint">{props.t("settings.providerHint")}</p>
              <div class="search-field provider-search-x">
                <Icon name="search" size={14} />
                <input
                  value={providerQuery()}
                  placeholder={props.t("settings.filterProviders")}
                  onInput={(event) => setProviderQuery(event.currentTarget.value)}
                />
              </div>
              <div class="provider-list">
                <For each={providerList()} fallback={<p class="micro faint">{props.t("settings.noProviders")}</p>}>
                  {(provider) => (
                    <div class="provider-row provider-row-key" classList={{ configured: Boolean(provider.configured) }}>
                      <div class="provider-meta">
                        <span class="provider-name">
                          <span class="status-dot" classList={{ ok: Boolean(provider.configured) }} />
                          {provider.name || provider.id}
                          <Show when={provider.configured}>
                            <span class="provider-active-label">{props.t("provider.active")}</span>
                          </Show>
                        </span>
                        <span class="micro faint">
                          {provider.id} · {provider.modelCount} {props.t("settings.models")}
                          {provider.env?.length ? ` · ${provider.env.join(", ")}` : ""}
                        </span>
                      </div>
                      <button
                        class="btn ghost small"
                        onClick={() => {
                          setKeyFor((value) => (value === provider.id ? null : provider.id));
                          setProviderStatus((status) => ({ ...status, [provider.id]: "" }));
                        }}
                      >
                        {keyFor() === provider.id ? props.t("common.cancel") : props.t("settings.configure")}
                      </button>
                      <Show when={keyFor() === provider.id}>
                        <div class="provider-key provider-key-inline">
                          <input
                            class="input"
                            type="password"
                            autofocus
                            placeholder={props.t("settings.apiKey")}
                            value={providerKeys()[provider.id] ?? ""}
                            onInput={(event) =>
                              setProviderKeys((keys) => ({ ...keys, [provider.id]: event.currentTarget.value }))
                            }
                            onKeyDown={(event) => {
                              if (event.key === "Enter") void saveProviderKey(provider);
                              if (event.key === "Escape") setKeyFor(null);
                            }}
                          />
                          <button
                            class="btn primary small"
                            disabled={savingProvider() === provider.id || !(providerKeys()[provider.id] ?? "").trim()}
                            onClick={() => void saveProviderKey(provider)}
                          >
                            {savingProvider() === provider.id ? "…" : props.t("settings.save")}
                          </button>
                        </div>
                      </Show>
                      <Show when={providerStatus()[provider.id]}>
                        <span class="micro ok-text provider-status-line">{providerStatus()[provider.id]}</span>
                      </Show>
                    </div>
                  )}
                </For>
              </div>

              <details class="custom-provider">
                <summary class="micro">{props.t("settings.addProvider")}</summary>
                <div class="custom-grid">
                  <label class="micro faint">
                    {props.t("settings.customId")}
                    <input class="input" placeholder="nvidia" value={customId()} onInput={(event) => setCustomId(event.currentTarget.value)} />
                  </label>
                  <label class="micro faint">
                    {props.t("settings.customName")}
                    <input class="input" placeholder="NVIDIA" value={customName()} onInput={(event) => setCustomName(event.currentTarget.value)} />
                  </label>
                  <label class="micro faint">
                    {props.t("settings.customBase")}
                    <input class="input" placeholder="https://integrate.api.nvidia.com/v1" value={customBase()} onInput={(event) => setCustomBase(event.currentTarget.value)} />
                  </label>
                  <label class="micro faint">
                    {props.t("settings.customProtocol")}
                    <select class="select" value={customProtocol()} onChange={(event) => setCustomProtocol(event.currentTarget.value)}>
                      <option value="chat-completions">chat-completions</option>
                      <option value="responses">responses</option>
                      <option value="messages">messages (Anthropic)</option>
                      <option value="openai-compatible">openai-compatible</option>
                      <option value="anthropic-compatible">anthropic-compatible</option>
                    </select>
                  </label>
                  <label class="micro faint custom-wide">
                    {props.t("settings.customModels")}
                    <input class="input" placeholder="meta/llama-3.1-70b-instruct" value={customModels()} onInput={(event) => setCustomModels(event.currentTarget.value)} />
                  </label>
                  <label class="micro faint">
                    {props.t("settings.customKey")}
                    <input class="input" type="password" value={customKey()} onInput={(event) => setCustomKey(event.currentTarget.value)} />
                  </label>
                </div>
                <button class="btn primary small" onClick={() => void addCustomProvider()}>
                  {props.t("settings.add")}
                </button>
              </details>
            </section>
          </Show>

          <Show when={section() === "connection"}>
            <section class="settings-block">
              <div class="section-head">
                <p class="micro">{props.t("settings.auth")}</p>
                <span class="badge" classList={{ live: opencodeConnected() }}>
                  <span class="status-dot" classList={{ ok: opencodeConnected() }} />
                  {opencodeConnected() ? props.t("settings.connected") : props.t("settings.disconnected")}
                </span>
              </div>

              <Show
                when={!opencodeConnected()}
                fallback={
                  <div class="form-row">
                    <For each={auth()?.credentials ?? []}>
                      {(credential) => (
                        <div class="provider-row">
                          <span class="provider-name">{credential.label}</span>
                          <span class="micro faint">{credential.method ?? "device"}</span>
                          <span class="micro">{credential.org ?? credential.integrationID}</span>
                        </div>
                      )}
                    </For>
                    <button class="btn ghost small" onClick={() => void logout()}>
                      {props.t("settings.disconnect")}
                    </button>
                  </div>
                }
              >
                <div class="auth-grid">
                  <div class="auth-card">
                    <p class="micro">OPENCODE CONSOLE</p>
                    <p class="micro faint">{props.t("settings.consoleHint")}</p>
                    <Show
                      when={device()}
                      fallback={
                        <button class="btn primary small" onClick={() => void startDevice()}>
                          {props.t("settings.connect")}
                        </button>
                      }
                    >
                      {(start) => (
                        <div class="device">
                          <p class="micro">{props.t("settings.deviceCode")}</p>
                          <p class="device-code">{start().userCode}</p>
                          <a class="btn ghost small" href={start().verificationUri} target="_blank" rel="noreferrer">
                            {props.t("settings.openAuth")}
                          </a>
                          <p class="micro faint">{props.t("settings.deviceWaiting")}</p>
                        </div>
                      )}
                    </Show>
                  </div>
                  <div class="auth-card">
                    <p class="micro">{props.t("settings.apiKeyCard")}</p>
                    <p class="micro faint">{props.t("settings.apiKeyHint")}</p>
                    <div class="row">
                      <input
                        class="input"
                        type="password"
                        placeholder="sk-…"
                        value={apiKey()}
                        onInput={(event) => setApiKey(event.currentTarget.value)}
                      />
                      <button class="btn ghost small" onClick={() => void saveKey()}>
                        {props.t("settings.save")}
                      </button>
                    </div>
                  </div>
                </div>
              </Show>
              <Show when={authError()}>
                <p class="error-text">{authError()}</p>
              </Show>
            </section>
          </Show>

          <Show when={section() === "usage"}>
            <section class="settings-block">
              <div class="section-head">
                <p class="micro">{props.t("settings.usage")}</p>
                <span class="badge" classList={{ live: usage()?.connected }}>
                  <span class="status-dot" classList={{ ok: usage()?.connected }} />
                  {usage()?.connected ? props.t("settings.connected") : props.t("settings.disconnected")}
                </span>
              </div>
              <Show when={usage()?.connected}>
                <p class="micro faint">{usage()?.org?.name ?? usage()?.org?.id ?? ""}</p>
                <div class="meters">
                  <For each={usage() ? meterList(usage()!) : []}>
                    {(entry) => (
                      <div class="meter-row">
                        <span class="micro">{entry.key}</span>
                        <div class="meter">
                          <span style={{ width: `${Math.min(100, entry.meter.percent)}%` }} />
                        </div>
                        <span class="micro tabular">{entry.meter.percent.toFixed(1)}%</span>
                        <span class="micro faint">{entry.meter.status}</span>
                      </div>
                    )}
                  </For>
                </div>
              </Show>
              <Show when={usage() && !usage()?.connected}>
                <p class="micro faint">{props.t("settings.usageHint")}</p>
                <button class="btn primary small" onClick={() => setSection("connection")}>
                  {props.t("settings.connect")}
                </button>
              </Show>
            </section>
          </Show>
        </div>
      </div>
    </div>
  );
}
