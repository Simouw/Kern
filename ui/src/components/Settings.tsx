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
import { BrandIcon, BRAND_COLORS, Icon } from "../kern/icons";
import { providerBrand } from "../kern/store";
import {
  ACCENT_OPTIONS,
  kernAccent,
  kernDensity,
  kernLiveLogo,
  kernMotion,
  kernSound,
  kernTheme,
  setKernAccent,
  setKernDensity,
  setKernLiveLogo,
  setKernMotion,
  setKernSound,
  setKernTheme,
} from "../kern/themePrefs";

export type SettingsSection = "appearance" | "spaces" | "permissions" | "mcp" | "plugins" | "providers" | "connection" | "usage" | "shortcuts";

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
  appearance: "Appearance",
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
  const [section, setSection] = createSignal<SettingsSection>(props.initialSection ?? "appearance");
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
  const [editingSpaceId, setEditingSpaceId] = createSignal<string | null>(null);
  const [spaceName, setSpaceName] = createSignal("");
  const [spaceInstructions, setSpaceInstructions] = createSignal("");
  const [spaceAgent, setSpaceAgent] = createSignal("");
  const [spaceModel, setSpaceModel] = createSignal("");
  const [savingSpace, setSavingSpace] = createSignal(false);
  const [mcpServers, setMcpServers] = createSignal<Record<string, McpServerConfig>>({});
  const [mcpStatus, setMcpStatus] = createSignal<Record<string, McpOAuthStatus>>({});
  const [mcpBusy, setMcpBusy] = createSignal<string | null>(null);
  const [plugins, setPlugins] = createSignal<PluginInfo[]>([]);
  const isMacPlatform =
    typeof navigator !== "undefined" && /mac|iphone|ipad|ipod/i.test(navigator.platform || navigator.userAgent);
  const [shortcutPlatform, setShortcutPlatform] = createSignal<"ctrl" | "mac">(isMacPlatform ? "mac" : "ctrl");
  let pollTimer: number | undefined;

  createEffect(() => {
    const next = props.initialSection ?? "appearance";
    setSection(next in SECTION_LABELS ? next : "appearance");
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

  const [copiedField, setCopiedField] = createSignal<string | null>(null);
  let copyTimer: number | undefined;

  async function copyValue(value: string, field: string) {
    if (!value) return;
    try {
      await navigator.clipboard?.writeText(value);
      setCopiedField(field);
      window.clearTimeout(copyTimer);
      copyTimer = window.setTimeout(() => setCopiedField(null), 1800);
      notify("Copied to clipboard", { tone: "success", timeout: 1400 });
    } catch {
      notify("Clipboard copy failed — copy it manually", { tone: "error", timeout: 2200 });
    }
  }

  async function openExternalUrl(url: string) {
    try {
      await api.openUrl(url);
      return;
    } catch {
      // Fallback for non-desktop browser dev mode
    }
    try {
      const opened = window.open(url, "_blank", "noopener,noreferrer");
      if (!opened) {
        notify("Could not open browser automatically — use Copy URL.", { tone: "info", timeout: 2600 });
      }
    } catch {
      notify("Could not open browser automatically — use Copy URL.", { tone: "info", timeout: 2600 });
    }
  }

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
          void openExternalUrl(status.url);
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

  onCleanup(() => {
    window.clearTimeout(pollTimer);
    window.clearTimeout(copyTimer);
  });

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
      { key: "Rolling", meter: u.go.rolling },
      { key: "Weekly", meter: u.go.weekly },
      { key: "Monthly", meter: u.go.monthly },
    ];
  }

  const sectionLabel = createMemo(() => {
    switch (section()) {
      case "appearance":
        return "Appearance";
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
        return props.t("settings.appearance");
    }
  });

  return (
    <div class="settings">
      <header class="settings-head">
        <h1 class="display small">{props.t("settings.title")}</h1>
      </header>

      <div class="settings-layout">
        <nav class="settings-nav" aria-label={props.t("settings.title")}>
          <button classList={{ active: section() === "appearance" }} onClick={() => setSection("appearance")}>
            <Icon name="sun" size={15} /> {props.t("settings.appearance")}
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
          </header>
          <Show when={section() === "appearance"}>
            <section class="settings-block">
              <div class="section-head">
                <p class="micro">Theme & Accent</p>
              </div>
              <div class="form-row">
                <label class="micro">Theme</label>
                <div class="segmented">
                  <button classList={{ active: kernTheme() === "obsidian" }} onClick={() => setKernTheme("obsidian")}>
                    Obsidian
                  </button>
                  <button classList={{ active: kernTheme() === "bone" }} onClick={() => setKernTheme("bone")}>
                    Bone
                  </button>
                </div>
              </div>
              <div class="form-row">
                <label class="micro">Accent color</label>
                <div class="accent-picker" role="group" aria-label="Accent color">
                  <For each={ACCENT_OPTIONS}>
                    {(opt) => (
                      <button
                        type="button"
                        class="accent-swatch"
                        classList={{ active: kernAccent() === opt.id }}
                        aria-label={`${opt.label} accent`}
                        title={opt.label}
                        style={{ background: kernTheme() === "bone" ? opt.lightHex : opt.darkHex }}
                        onClick={() => setKernAccent(opt.id)}
                      />
                    )}
                  </For>
                </div>
              </div>
              <div class="form-row">
                <label class="micro">Density</label>
                <div class="segmented">
                  <button classList={{ active: kernDensity() === "comfortable" }} onClick={() => setKernDensity("comfortable")}>
                    Comfortable
                  </button>
                  <button classList={{ active: kernDensity() === "compact" }} onClick={() => setKernDensity("compact")}>
                    Compact
                  </button>
                </div>
              </div>
              <div class="form-row">
                <label class="micro">Motion</label>
                <div class="segmented">
                  <button classList={{ active: kernMotion() === "full" }} onClick={() => setKernMotion("full")}>
                    Full
                  </button>
                  <button classList={{ active: kernMotion() === "reduced" }} onClick={() => setKernMotion("reduced")}>
                    Reduced
                  </button>
                  <button classList={{ active: kernMotion() === "off" }} onClick={() => setKernMotion("off")}>
                    Off
                  </button>
                </div>
              </div>
              <div class="form-row">
                <label class="micro">Status-reactive emblem</label>
                <div class="segmented">
                  <button classList={{ active: kernLiveLogo() }} onClick={() => setKernLiveLogo(true)}>
                    Active
                  </button>
                  <button classList={{ active: !kernLiveLogo() }} onClick={() => setKernLiveLogo(false)}>
                    Static
                  </button>
                </div>
              </div>
              <div class="form-row">
                <label class="micro">Subtle settle chimes</label>
                <div class="segmented">
                  <button classList={{ active: kernSound() }} onClick={() => setKernSound(true)}>
                    On
                  </button>
                  <button classList={{ active: !kernSound() }} onClick={() => setKernSound(false)}>
                    Off
                  </button>
                </div>
              </div>
            </section>

            <section class="settings-block">
              <div class="section-head">
                <p class="micro">{props.t("settings.language")}</p>
                <span class="settings-count-label">{props.lang === "fr" ? "Français" : "English"}</span>
              </div>
              <div class="form-row">
                <div>
                  <label class="micro" for="lang">
                    {props.t("settings.language")}
                  </label>
                  <p class="micro faint">{props.t("settings.languageHint")}</p>
                </div>
                <div id="lang" class="segmented">
                  <button classList={{ active: props.lang === "fr" }} onClick={() => props.onLanguage("fr")}>
                    Français
                  </button>
                  <button classList={{ active: props.lang === "en" }} onClick={() => props.onLanguage("en")}>
                    English
                  </button>
                </div>
              </div>
            </section>
          </Show>

          <Show when={section() === "spaces"}>
            <section class="settings-block">
              <div class="section-head">
                <p class="micro">Spaces</p>
                <span class="settings-count-label">{spaces().length} projects</span>
              </div>
              <p class="settings-copy">
                A Space is a real folder. Configure default model, agent, and Space instructions injected automatically into every session here.
              </p>
              <div class="provider-list">
                <For each={spaces()} fallback={<p class="notification-empty">No projects yet.</p>}>
                  {(project) => {
                    const editing = () => editingSpaceId() === project.id;
                    const startEdit = () => {
                      if (editing()) {
                        setEditingSpaceId(null);
                        return;
                      }
                      setEditingSpaceId(project.id);
                      setSpaceName(project.name ?? "");
                      setSpaceInstructions(project.instructions ?? "");
                      setSpaceAgent(project.defaultAgent ?? "");
                      setSpaceModel(
                        project.defaultModel?.providerId && project.defaultModel?.modelId
                          ? `${project.defaultModel.providerId}/${project.defaultModel.modelId}`
                          : "",
                      );
                    };
                    const saveEdit = async () => {
                      setSavingSpace(true);
                      try {
                        const updated = await api.updateProject(project.id, {
                          name: spaceName(),
                          instructions: spaceInstructions(),
                          defaultAgent: spaceAgent(),
                          defaultModel: spaceModel(),
                        });
                        setSpaces((list) => list.map((p) => (p.id === updated.id ? updated : p)));
                        setEditingSpaceId(null);
                        notify("Space updated", { tone: "success", timeout: 1800 });
                      } catch (cause) {
                        notify(cause instanceof Error ? cause.message : String(cause), { tone: "error" });
                      } finally {
                        setSavingSpace(false);
                      }
                    };
                    return (
                      <div class="provider-row">
                        <div class="provider-row-main">
                          <div class="provider-meta">
                            <div class="provider-name">
                              <span>{project.name ?? project.worktree.split(/[\\/]/).filter(Boolean).pop()}</span>
                              <Show when={project.instructions}>
                                <span class="rc-status-pill ok">Custom instructions</span>
                              </Show>
                            </div>
                            <div class="provider-subline">
                              <code>{project.worktree}</code>
                            </div>
                          </div>
                          <button class="btn ghost small" onClick={startEdit}>
                            {editing() ? "Close" : "Configure"}
                          </button>
                          <button class="btn ghost small" onClick={() => props.onOpenSpace?.(project.id)}>
                            Open
                          </button>
                        </div>
                        <Show when={editing()}>
                          <div style={{ display: "grid", gap: "8px", "padding-top": "8px", "border-top": "1px solid var(--border-faint)" }}>
                            <label class="studio-field">
                              <span class="micro">Space name</span>
                              <input
                                class="input"
                                value={spaceName()}
                                onInput={(e) => setSpaceName(e.currentTarget.value)}
                                placeholder="Project display name"
                              />
                            </label>
                            <div style={{ display: "grid", "grid-template-columns": "1fr 1fr", gap: "8px" }}>
                              <label class="studio-field">
                                <span class="micro">Default agent</span>
                                <input
                                  class="input"
                                  value={spaceAgent()}
                                  onInput={(e) => setSpaceAgent(e.currentTarget.value)}
                                  placeholder="build or plan"
                                />
                              </label>
                              <label class="studio-field">
                                <span class="micro">Default model</span>
                                <input
                                  class="input"
                                  value={spaceModel()}
                                  onInput={(e) => setSpaceModel(e.currentTarget.value)}
                                  placeholder="provider/model"
                                />
                              </label>
                            </div>
                            <label class="studio-field">
                              <span class="micro">Space instructions</span>
                              <textarea
                                class="input"
                                rows={3}
                                style={{ height: "auto", padding: "8px 10px" }}
                                value={spaceInstructions()}
                                onInput={(e) => setSpaceInstructions(e.currentTarget.value)}
                                placeholder="Conventions, stack choices, or rules injected into every chat in this Space…"
                              />
                            </label>
                            <div style={{ display: "flex", "justify-content": "flex-end", gap: "6px" }}>
                              <button class="btn ghost small" onClick={() => setEditingSpaceId(null)}>
                                Cancel
                              </button>
                              <button
                                class="btn primary small huly-glow"
                                disabled={savingSpace()}
                                onClick={() => void saveEdit()}
                              >
                                {savingSpace() ? "Saving…" : "Save Space"}
                              </button>
                            </div>
                          </div>
                        </Show>
                      </div>
                    );
                  }}
                </For>
              </div>
            </section>
          </Show>

          <Show when={section() === "shortcuts"}>
            <section class="settings-block">
              <div class="section-head">
                <p class="micro">Keyboard shortcuts</p>
                <div class="segmented" role="group" aria-label="Shortcut modifier key">
                  <button
                    type="button"
                    classList={{ active: shortcutPlatform() === "ctrl" }}
                    onClick={() => setShortcutPlatform("ctrl")}
                  >
                    Ctrl (Win / Linux)
                  </button>
                  <button
                    type="button"
                    classList={{ active: shortcutPlatform() === "mac" }}
                    onClick={() => setShortcutPlatform("mac")}
                  >
                    ⌘ (macOS)
                  </button>
                </div>
              </div>
              {(() => {
                const modKey = () => (shortcutPlatform() === "mac" ? "⌘" : "Ctrl");
                return (
                  <>
                    <div class="form-row">
                      <span class="micro">Search chats, projects and actions</span>
                      <span class="shortcut-keys">
                        <kbd class="kbd">{modKey()}</kbd>
                        <kbd class="kbd">K</kbd>
                      </span>
                    </div>
                    <div class="form-row">
                      <span class="micro">New chat</span>
                      <span class="shortcut-keys">
                        <kbd class="kbd">{modKey()}</kbd>
                        <kbd class="kbd">N</kbd>
                      </span>
                    </div>
                    <div class="form-row">
                      <span class="micro">Open Settings</span>
                      <span class="shortcut-keys">
                        <kbd class="kbd">{modKey()}</kbd>
                        <kbd class="kbd">,</kbd>
                      </span>
                    </div>
                    <div class="form-row">
                      <span class="micro">Close active chat tab</span>
                      <span class="shortcut-keys">
                        <kbd class="kbd">{modKey()}</kbd>
                        <kbd class="kbd">W</kbd>
                      </span>
                    </div>
                    <div class="form-row">
                      <span class="micro">Toggle Studio split-view</span>
                      <span class="shortcut-keys">
                        <kbd class="kbd">Shift</kbd>
                        <kbd class="kbd">{modKey()}</kbd>
                        <kbd class="kbd">D</kbd>
                      </span>
                    </div>
                    <div class="form-row">
                      <span class="micro">Toggle Terminal</span>
                      <span class="shortcut-keys">
                        <kbd class="kbd">Shift</kbd>
                        <kbd class="kbd">{modKey()}</kbd>
                        <kbd class="kbd">T</kbd>
                      </span>
                    </div>
                    <div class="form-row">
                      <span class="micro">Send message</span>
                      <span class="shortcut-keys">
                        <kbd class="kbd">Enter</kbd>
                      </span>
                    </div>
                    <div class="form-row">
                      <span class="micro">New line in the composer</span>
                      <span class="shortcut-keys">
                        <kbd class="kbd">Shift</kbd>
                        <kbd class="kbd">Enter</kbd>
                      </span>
                    </div>
                  </>
                );
              })()}
            </section>
          </Show>

          <Show when={section() === "permissions"}>
            <section class="settings-block">
              <div class="section-head">
                <p class="micro">{props.t("settings.permissions")}</p>
                <span class={`rc-status-pill ${neverAsk() ? "warn" : "ok"}`}>
                  <Icon name={neverAsk() ? "alert-triangle" : "shield"} size={12} />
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
                      <div class="provider-row-main">
                        <div class="provider-meta">
                          <span class="provider-name">{name}</span>
                          <div class="provider-subline">
                            <span>{server.type === "remote" ? server.url : "Local stdio bridge"}</span>
                          </div>
                        </div>
                        <Show when={server.type === "remote" && server.oauth}>
                          <span class={`rc-status-pill ${mcpStatus()[name]?.status === "connected" ? "ok" : mcpStatus()[name]?.status === "error" ? "warn" : ""}`}>
                            {mcpStatus()[name]?.status === "connected"
                              ? "Connected"
                              : mcpStatus()[name]?.status === "error"
                                ? "Error"
                                : "Idle"}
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
                          <span class="rc-status-pill">stdio</span>
                        </Show>
                      </div>
                      <Show when={mcpStatus()[name]?.url}>
                        {(authUrl) => (
                          <div class="device-actions">
                            <button
                              type="button"
                              class="btn ghost small"
                              onClick={() => void openExternalUrl(authUrl())}
                            >
                              <Icon name="external-link" size={12} /> {props.t("settings.openAuth")}
                            </button>
                            <button
                              type="button"
                              class="btn ghost small"
                              onClick={() => void copyValue(authUrl(), `mcp-${name}`)}
                            >
                              <Icon name={copiedField() === `mcp-${name}` ? "check" : "copy"} size={12} />
                              {copiedField() === `mcp-${name}` ? "Copied" : "Copy URL"}
                            </button>
                          </div>
                        )}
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
                <span class="settings-count-label">{plugins().filter((plugin) => plugin.enabled).length} enabled</span>
              </div>
              <p class="settings-copy">
                Plugins are declared in rcode.json. T3 Node bridges require experimental.t3 = true and a signed-off portability sheet.
              </p>
              <div class="provider-list">
                <For each={plugins()} fallback={<p class="notification-empty">No plugins configured.</p>}>
                  {(plugin) => (
                    <div class="provider-row">
                      <div class="provider-row-main">
                        <div class="provider-meta">
                          <span class="provider-name">{plugin.id}</span>
                          <div class="provider-subline">
                            <span>
                              {plugin.runtime ?? "Unknown runtime"} · {plugin.manifest ?? "No manifest"} ·{" "}
                              {plugin.capabilities.join(", ") || "No capabilities"}
                            </span>
                          </div>
                        </div>
                        <span class={`rc-status-pill ${plugin.enabled ? "ok" : ""}`}>
                          {plugin.enabled ? "Enabled" : "Disabled"}
                        </span>
                      </div>
                    </div>
                  )}
                </For>
              </div>
            </section>
          </Show>

          <Show when={section() === "providers"}>
            <section class="settings-block settings-providers-block">
              <div class="section-head">
                <p class="micro">{props.t("settings.providers")}</p>
                <div class="row">
                  <span class="settings-count-label">
                    {configuredCount()} connected · {Object.keys(props.providers).length} total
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
                <For each={providerList()} fallback={<p class="settings-copy">{props.t("settings.noProviders")}</p>}>
                  {(provider) => {
                    const isOpen = () => keyFor() === provider.id;
                    const brand = () => providerBrand(provider.id);
                    return (
                      <div class="provider-row provider-row-key" classList={{ configured: Boolean(provider.configured) }}>
                        <div class="provider-row-main">
                          <span class="provider-logo">
                            <BrandIcon name={brand()} size={15} color={BRAND_COLORS[brand()] ?? "currentColor"} />
                          </span>
                          <div class="provider-meta">
                            <div class="provider-name">
                              <span>{provider.name || provider.id}</span>
                              <Show when={provider.configured}>
                                <span class="rc-status-pill ok">
                                  <Icon name="check" size={11} /> Connected
                                </span>
                              </Show>
                            </div>
                            <div class="provider-subline">
                              <span>{provider.modelCount} {props.t("settings.models")}</span>
                              <Show when={provider.env?.length}>
                                <span> · </span>
                                <code>{provider.env!.join(", ")}</code>
                              </Show>
                            </div>
                          </div>
                          <button
                            class="btn ghost small"
                            onClick={() => {
                              setKeyFor((value) => (value === provider.id ? null : provider.id));
                              setProviderStatus((status) => ({ ...status, [provider.id]: "" }));
                            }}
                          >
                            {isOpen() ? props.t("common.cancel") : props.t("settings.configure")}
                          </button>
                        </div>
                        <div class="rc-collapse" data-open={isOpen() ? "true" : "false"}>
                          <div class="rc-collapse-inner">
                            <div class="provider-key provider-key-inline">
                              <input
                                class="input"
                                type="password"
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
                                {savingProvider() === provider.id ? "Saving…" : props.t("settings.save")}
                              </button>
                            </div>
                          </div>
                        </div>
                        <Show when={providerStatus()[provider.id]}>
                          <span class="provider-status-line">{providerStatus()[provider.id]}</span>
                        </Show>
                      </div>
                    );
                  }}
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
                <span class={`rc-status-pill ${opencodeConnected() ? "ok" : ""}`}>
                  <Icon name={opencodeConnected() ? "check" : "info"} size={12} />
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
                          <div class="provider-row-main">
                            <div class="provider-meta">
                              <span class="provider-name">{credential.label}</span>
                              <div class="provider-subline">
                                <span>{credential.method ?? "device"}</span>
                                <Show when={credential.org || credential.integrationID}>
                                  <span>·</span>
                                  <span>{credential.org ?? credential.integrationID}</span>
                                </Show>
                              </div>
                            </div>
                          </div>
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
                    <p class="micro">OpenCode Console</p>
                    <p class="micro faint">{props.t("settings.consoleHint")}</p>
                    <Show
                      when={device()}
                      fallback={
                        <button class="btn primary small auth-connect-btn" onClick={() => void startDevice()}>
                          {props.t("settings.connect")}
                        </button>
                      }
                    >
                      {(start) => (
                        <div class="device">
                          <p class="micro">{props.t("settings.deviceCode")}</p>
                          <div class="device-code-row">
                            <p class="device-code">{start().userCode}</p>
                            <button
                              type="button"
                              class="btn ghost small"
                              onClick={() => void copyValue(start().userCode, "device-code")}
                            >
                              <Icon name={copiedField() === "device-code" ? "check" : "copy"} size={12} />
                              {copiedField() === "device-code" ? "Copied" : "Copy code"}
                            </button>
                          </div>
                          <div class="device-actions">
                            <button
                              type="button"
                              class="btn primary small"
                              onClick={() => void openExternalUrl(start().verificationUri)}
                            >
                              <Icon name="external-link" size={12} /> {props.t("settings.openAuth")}
                            </button>
                            <button
                              type="button"
                              class="btn ghost small"
                              onClick={() => void copyValue(start().verificationUri, "device-url")}
                            >
                              <Icon name={copiedField() === "device-url" ? "check" : "copy"} size={12} />
                              {copiedField() === "device-url" ? "Copied" : "Copy URL"}
                            </button>
                          </div>
                          <div class="device-url-row">
                            <span>{start().verificationUri}</span>
                          </div>
                          <p class="micro faint">{props.t("settings.deviceWaiting")}</p>
                        </div>
                      )}
                    </Show>
                  </div>
                  <div class="auth-card">
                    <p class="micro">{props.t("settings.apiKeyCard")}</p>
                    <p class="micro faint">{props.t("settings.apiKeyHint")}</p>
                    <div class="row auth-key-row">
                      <input
                        class="input"
                        type="password"
                        placeholder="sk-…"
                        value={apiKey()}
                        onInput={(event) => setApiKey(event.currentTarget.value)}
                      />
                      <button
                        class="btn small"
                        disabled={!apiKey().trim()}
                        onClick={() => void saveKey()}
                      >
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
                <div class="row">
                  <button
                    type="button"
                    class="btn ghost small"
                    onClick={() => void api.usage().then(setUsage).catch(() => undefined)}
                  >
                    <Icon name="refresh" size={12} /> Refresh
                  </button>
                  <span class={`rc-status-pill ${usage()?.connected ? "ok" : ""}`}>
                    <Icon name={usage()?.connected ? "check" : "info"} size={12} />
                    {usage()?.connected ? props.t("settings.connected") : props.t("settings.disconnected")}
                  </span>
                </div>
              </div>
              <Show when={usage()?.connected}>
                <Show when={usage()?.org?.name ?? usage()?.org?.id}>
                  {(orgLabel) => (
                    <div class="usage-org-row">
                      <span class="usage-org-name">{orgLabel()}</span>
                      <span class="settings-count-label">Workspace</span>
                    </div>
                  )}
                </Show>
                <Show
                  when={usage() && meterList(usage()!).length > 0}
                  fallback={
                    <p class="usage-empty-hint">
                      No active usage quota meters reported for this workspace
                      {usage()?.budgets?.length ? ` · ${usage()!.budgets!.length} budget rule(s) configured` : "."}
                    </p>
                  }
                >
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
              </Show>
              <Show when={usage() && !usage()?.connected}>
                <p class="usage-empty-hint">{props.t("settings.usageHint")}</p>
                <button class="btn primary small" style={{ "align-self": "flex-start", "margin-bottom": "14px" }} onClick={() => setSection("connection")}>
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
