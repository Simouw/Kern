import { createEffect, createMemo, createSignal, For, onCleanup, onMount, Show } from "solid-js";
import {
  api,
  authApi,
  mcpApi,
  pluginApi,
  providerApi,
  type AgentInfo,
  type AuthState,
  type BuiltinMcpInfo,
  type DeviceStart,
  type McpOAuthStatus,
  type McpServerConfig,
  type Meter,
  type ModelInfo,
  type PluginInfo,
  type Project,
  type ProviderInfo,
  type ProviderQuota,
  type ProviderUsageEntry,
  type UsageReport,
} from "../api";
import type { Lang, T } from "../i18n";
import { notify } from "../toast";
import { BrandIcon, BRAND_COLORS, Icon, type IconName } from "../kern/icons";
import { pickFolder } from "../kern/FolderPickerModal";
import { openProject, providerBrand } from "../kern/store";
import { isTourCompleted, startTour } from "../kern/tour/TourController";
import { TOURS } from "../kern/tour/tours";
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

export type SettingsSection =
  | "appearance"
  | "spaces"
  | "permissions"
  | "mcp"
  | "plugins"
  | "providers"
  | "connection"
  | "usage"
  | "shortcuts";

type Props = {
  t: T;
  lang: Lang;
  providers: Record<string, ProviderInfo>;
  models?: ModelInfo[];
  agents?: AgentInfo[];
  initialSection?: SettingsSection;
  initialProvider?: string;
  onSectionChange?: (section: SettingsSection) => void;
  onLanguage: (lang: Lang) => void;
  onToken: (token: string) => void;
  onProvidersChanged: () => void;
  onCatalogChanged: () => void;
  onConfigChanged?: () => void;
  onOpenSpace?: (id: string) => void;
};

type NavItem = {
  id: SettingsSection;
  icon: IconName;
  label: (t: T) => string;
};

type NavGroup = {
  label: (t: T) => string;
  items: NavItem[];
};

const LAST_SECTION_KEY = "kern.settings.lastSection";

const VALID_SECTIONS = new Set<SettingsSection>([
  "appearance",
  "spaces",
  "permissions",
  "shortcuts",
  "mcp",
  "plugins",
  "providers",
  "connection",
  "usage",
]);

const NAV_GROUPS: NavGroup[] = [
  {
    label: (t) => t("settings.groupInterface"),
    items: [
      { id: "appearance", icon: "sun", label: (t) => t("settings.appearance") },
      { id: "shortcuts", icon: "info", label: (t) => t("settings.helpNav") },
    ],
  },
  {
    label: (t) => t("settings.groupWorkspace"),
    items: [
      { id: "spaces", icon: "folder", label: (t) => t("kern.spaces") },
      { id: "permissions", icon: "shield", label: (t) => t("settings.permissions") },
      { id: "mcp", icon: "cpu", label: () => "MCP" },
      { id: "plugins", icon: "layers", label: (t) => t("settings.pluginsNav") },
    ],
  },
  {
    label: (t) => t("settings.groupAccounts"),
    items: [
      { id: "connection", icon: "lock", label: (t) => t("settings.connection") },
      { id: "providers", icon: "zap", label: (t) => t("settings.providers") },
      { id: "usage", icon: "grid-2x2", label: (t) => t("settings.usageNav") },
    ],
  },
];

const FLAT_NAV: SettingsSection[] = NAV_GROUPS.flatMap((group) => group.items.map((item) => item.id));

type SearchEntry = {
  section: SettingsSection;
  title: (t: T) => string;
  keywords: string;
};

const SETTINGS_SEARCH_INDEX: SearchEntry[] = [
  { section: "appearance", title: (t) => t("settings.theme"), keywords: "theme obsidian bone dark light mode apparence" },
  { section: "appearance", title: (t) => t("settings.accentColor"), keywords: "accent color couleur ember cobalt jade violet amber crimson" },
  { section: "appearance", title: (t) => t("settings.density"), keywords: "density comfortable compact densite" },
  { section: "appearance", title: (t) => t("settings.language"), keywords: "language langue francais english fr en" },
  { section: "appearance", title: (t) => t("settings.motion"), keywords: "motion animation reduced off mouvement" },
  { section: "appearance", title: (t) => t("settings.statusEmblem"), keywords: "emblem logo status actif statique" },
  { section: "appearance", title: (t) => t("settings.chimes"), keywords: "chimes sound audio son" },
  { section: "shortcuts", title: (t) => t("settings.helpGettingStarted"), keywords: "help getting started tour onboarding guide replay aide visite tutoriel" },
  { section: "shortcuts", title: (t) => t("settings.keyboardShortcuts"), keywords: "shortcuts keyboard raccourcis clavier cmd ctrl" },
  { section: "spaces", title: (t) => t("kern.spaces"), keywords: "spaces projects instructions default model agent espace projet" },
  { section: "permissions", title: (t) => t("settings.neverAsk"), keywords: "permissions never ask approval full access supervised autorisations" },
  { section: "mcp", title: (t) => t("settings.mcpServers"), keywords: "mcp servers stdio oauth remote tools" },
  { section: "plugins", title: (t) => t("settings.pluginsNav"), keywords: "plugins extensions runtime t3 wasm quickjs" },
  { section: "connection", title: (t) => t("settings.antigravityTitle"), keywords: "antigravity agy google ai oauth login gemini claude" },
  { section: "connection", title: (t) => t("settings.console"), keywords: "opencode console device flow auth connexion" },
  { section: "connection", title: (t) => t("settings.apiKeyCard"), keywords: "service api key token" },
  { section: "providers", title: (t) => t("settings.providers"), keywords: "providers models openai anthropic google groq custom api key" },
  { section: "usage", title: (t) => t("settings.usage"), keywords: "usage quota rolling weekly monthly meters" },
];

function readInitialSection(propSection?: SettingsSection): SettingsSection {
  if (propSection && VALID_SECTIONS.has(propSection) && propSection !== "appearance") {
    return propSection;
  }
  try {
    const saved = localStorage.getItem(LAST_SECTION_KEY) as SettingsSection | null;
    if (saved && VALID_SECTIONS.has(saved)) return saved;
  } catch {
    // Ignore storage access failures.
  }
  return propSection && VALID_SECTIONS.has(propSection) ? propSection : "appearance";
}

export default function Settings(props: Props) {
  const [section, setSection] = createSignal<SettingsSection>(readInitialSection(props.initialSection));
  const [settingsQuery, setSettingsQuery] = createSignal("");
  const [usage, setUsage] = createSignal<UsageReport | null>(null);
  const [usageDays, setUsageDays] = createSignal<number>(30);
  const [usageLoading, setUsageLoading] = createSignal(false);
  const [expandedUsageModels, setExpandedUsageModels] = createSignal<Record<string, boolean>>({});
  const [auth, setAuth] = createSignal<AuthState | null>(null);
  const [device, setDevice] = createSignal<DeviceStart | null>(null);
  const [paneError, setPaneError] = createSignal("");
  const [apiKey, setApiKey] = createSignal("");
  const [providerQuery, setProviderQuery] = createSignal(props.initialProvider ?? "");
  const [providerFilter, setProviderFilter] = createSignal<"all" | "active">("all");
  const [keyFor, setKeyFor] = createSignal<string | null>(null);
  const [providerKeys, setProviderKeys] = createSignal<Record<string, string>>({});
  const [providerStatus, setProviderStatus] = createSignal<Record<string, string>>({});
  const [savingProvider, setSavingProvider] = createSignal<string | null>(null);
  const [customOpen, setCustomOpen] = createSignal(false);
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
  const [builtinMcp, setBuiltinMcp] = createSignal<BuiltinMcpInfo | null>(null);
  const [showBuiltinSkills, setShowBuiltinSkills] = createSignal(false);
  const [mcpStatus, setMcpStatus] = createSignal<Record<string, McpOAuthStatus>>({});
  const [mcpBusy, setMcpBusy] = createSignal<string | null>(null);
  const [plugins, setPlugins] = createSignal<PluginInfo[]>([]);
  const isMacPlatform =
    typeof navigator !== "undefined" && /mac|iphone|ipad|ipod/i.test(navigator.platform || navigator.userAgent);
  const [shortcutPlatform, setShortcutPlatform] = createSignal<"ctrl" | "mac">(isMacPlatform ? "mac" : "ctrl");
  const [agyStatus, setAgyStatus] = createSignal<{ installed: boolean; binary?: string | null; modelCount: number } | null>(null);
  const [agyLoggingIn, setAgyLoggingIn] = createSignal(false);
  let pollTimer: number | undefined;
  let searchInputRef: HTMLInputElement | undefined;
  let contentRef: HTMLDivElement | undefined;
  const navRefs = new Map<SettingsSection, HTMLButtonElement>();

  function selectSection(next: SettingsSection) {
    setSection(next);
    setPaneError("");
    props.onSectionChange?.(next);
    try {
      localStorage.setItem(LAST_SECTION_KEY, next);
    } catch {
      // Ignore storage failures.
    }
    if (contentRef) {
      contentRef.scrollTop = 0;
    }
  }

  createEffect(() => {
    if (props.initialSection && VALID_SECTIONS.has(props.initialSection) && props.initialSection !== "appearance") {
      setSection(props.initialSection);
    }
    if (props.initialProvider) setProviderQuery(props.initialProvider);
  });

  createEffect(() => {
    if (section() !== "spaces") return;
    void api.projects().then(setSpaces).catch(() => setSpaces([]));
  });

  async function loadMcp() {
    try {
      const [servers, builtin] = await Promise.all([
        mcpApi.servers(),
        mcpApi.builtin().catch(() => null),
      ]);
      setBuiltinMcp(builtin);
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
    if (section() !== "connection" && section() !== "providers") return;
    void authApi.antigravityStatus().then(setAgyStatus).catch(() => setAgyStatus(null));
  });

  async function loginAntigravity() {
    setAgyLoggingIn(true);
    setPaneError("");
    try {
      await authApi.antigravityLogin();
      const status = await authApi.antigravityStatus();
      setAgyStatus(status);
      props.onCatalogChanged();
      notify(props.t("settings.antigravityConnected"), { tone: "success" });
    } catch (cause) {
      setPaneError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setAgyLoggingIn(false);
    }
  }

  async function refreshUsage(days = usageDays()) {
    setUsageLoading(true);
    try {
      const next = await api.usage(days > 0 ? days : undefined);
      setUsage(next);
    } catch {
      // ignore transient refresh failure
    } finally {
      setUsageLoading(false);
    }
  }

  createEffect(() => {
    if (section() === "usage") {
      void refreshUsage(usageDays());
    }
  });

  createEffect(() => {
    if (section() === "mcp") void loadMcp();
    if (section() === "plugins") {
      void pluginApi.list().then(setPlugins).catch(() => setPlugins([]));
    }
  });

  onMount(() => {
    void api.usage().then(setUsage).catch(() => undefined);
    void api.config().then((config) => setNeverAsk(Boolean(config.neverAskPermissions))).catch(() => undefined);
    void authApi.antigravityStatus().then(setAgyStatus).catch(() => setAgyStatus(null));
    refreshAuth();

    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "/" && !event.metaKey && !event.ctrlKey && !event.altKey) {
        const target = event.target as HTMLElement | null;
        const tag = target?.tagName;
        if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || target?.isContentEditable) return;
        event.preventDefault();
        searchInputRef?.focus();
      }
    };
    window.addEventListener("keydown", onKeyDown);

    const timer = window.setInterval(() => {
      if (section() !== "mcp" || document.hidden) return;
      for (const [name, server] of Object.entries(mcpServers())) {
        if (server.type !== "remote" || !server.oauth) continue;
        void mcpApi.oauthStatus(name).then((status) => {
          setMcpStatus((all) => ({ ...all, [name]: status }));
        });
      }
    }, 2000);
    onCleanup(() => {
      window.removeEventListener("keydown", onKeyDown);
      window.clearInterval(timer);
    });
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
      notify(props.t("settings.copyToClipboard"), { tone: "success", timeout: 1400 });
    } catch {
      notify(props.t("settings.clipboardFailed"), { tone: "error", timeout: 2200 });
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
        notify(props.t("settings.browserOpenFailed"), { tone: "info", timeout: 2600 });
      }
    } catch {
      notify(props.t("settings.browserOpenFailed"), { tone: "info", timeout: 2600 });
    }
  }

  async function connectMcp(name: string) {
    setMcpBusy(name);
    setPaneError("");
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
      setPaneError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setMcpBusy(null);
    }
  }

  async function disconnectMcp(name: string) {
    setMcpBusy(name);
    setPaneError("");
    try {
      await mcpApi.oauthDisconnect(name);
      setMcpStatus((all) => ({ ...all, [name]: { status: "idle" } }));
      notify(`${name} disconnected.`, { tone: "info", timeout: 1800 });
    } catch (cause) {
      setPaneError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setMcpBusy(null);
    }
  }

  const searchMatches = createMemo(() => {
    const q = settingsQuery().trim().toLowerCase();
    if (!q) return [];
    return SETTINGS_SEARCH_INDEX.filter((entry) => {
      const title = entry.title(props.t).toLowerCase();
      return title.includes(q) || entry.keywords.includes(q) || entry.section.includes(q);
    }).slice(0, 8);
  });

  const providerList = createMemo(() => {
    const query = providerQuery().trim().toLowerCase();
    const activeOnly = providerFilter() === "active";
    return Object.values(props.providers)
      .filter((provider) => (activeOnly ? Boolean(provider.configured) : true))
      .filter((provider) => (query ? `${provider.id} ${provider.name}`.toLowerCase().includes(query) : true))
      .sort((a, b) => {
        if (Boolean(a.configured) !== Boolean(b.configured)) return a.configured ? -1 : 1;
        return (a.name || a.id).localeCompare(b.name || b.id);
      });
  });

  const configuredProviders = createMemo(() =>
    providerList().filter((provider) => Boolean(provider.configured)),
  );
  const catalogProviders = createMemo(() =>
    providerList().filter((provider) => !provider.configured),
  );

  const configuredCount = () => Object.values(props.providers).filter((provider) => provider.configured).length;
  const opencodeConnected = () =>
    Boolean(auth()?.credentials.some((credential) => credential.integrationID === "opencode"));

  const activeAccentLabel = createMemo(
    () => ACCENT_OPTIONS.find((opt) => opt.id === kernAccent())?.label ?? kernAccent(),
  );

  async function refreshCatalog() {
    setPaneError("");
    try {
      await api.refreshModels();
      props.onCatalogChanged();
      notify(props.t("settings.catalogRefreshed"), { tone: "success" });
    } catch (cause) {
      setPaneError(cause instanceof Error ? cause.message : String(cause));
    }
  }

  async function saveProviderKey(provider: ProviderInfo) {
    const value = providerKeys()[provider.id]?.trim();
    if (!value) return;
    setSavingProvider(provider.id);
    setPaneError("");
    try {
      const integration = provider.integrationId || provider.id;
      await authApi.storeKey(value, `${provider.name || provider.id} API key`, integration);
      setProviderKeys((keys) => ({ ...keys, [provider.id]: "" }));
      setProviderStatus((status) => ({ ...status, [provider.id]: props.t("settings.providerSaved") }));
      setKeyFor(null);
      refreshAuth();
      props.onProvidersChanged();
      notify(`${provider.name || provider.id} connected`, { tone: "success" });
    } catch (cause) {
      setProviderStatus((status) => ({ ...status, [provider.id]: String(cause) }));
    } finally {
      setSavingProvider(null);
    }
  }

  async function removeProviderKey(provider: ProviderInfo) {
    setSavingProvider(provider.id);
    setPaneError("");
    try {
      const integration = provider.integrationId || provider.id;
      await authApi.logout(integration);
      setProviderStatus((status) => ({ ...status, [provider.id]: props.t("settings.keyRemoved") }));
      setKeyFor(null);
      refreshAuth();
      props.onProvidersChanged();
      notify(props.t("settings.keyRemoved"), { tone: "info" });
    } catch (cause) {
      setProviderStatus((status) => ({ ...status, [provider.id]: String(cause) }));
    } finally {
      setSavingProvider(null);
    }
  }

  async function addCustomProvider() {
    setPaneError("");
    if (!customId().trim() || !customBase().trim() || !customModels().trim()) {
      setPaneError(props.t("settings.customRequiredError"));
      return;
    }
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
      setCustomOpen(false);
      props.onProvidersChanged();
      notify(props.t("settings.providerAdded"), { tone: "success" });
    } catch (cause) {
      setPaneError(cause instanceof Error ? cause.message : String(cause));
    }
  }

  function refreshAuth() {
    void authApi.list().then(setAuth).catch(() => undefined);
  }

  async function toggleNeverAsk() {
    const next = !neverAsk();
    setSavingPermissions(true);
    setPaneError("");
    try {
      const result = await api.setNeverAskPermissions(next);
      setNeverAsk(Boolean(result.neverAskPermissions));
      props.onConfigChanged?.();
      notify(props.t("settings.neverAskSaved"), { tone: next ? "info" : "success", timeout: 2200 });
    } catch (cause) {
      setPaneError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSavingPermissions(false);
    }
  }

  onCleanup(() => {
    window.clearTimeout(pollTimer);
    window.clearTimeout(copyTimer);
  });

  async function startDevice() {
    setPaneError("");
    try {
      const start = await authApi.start();
      setDevice(start);
      poll(start);
    } catch (cause) {
      setPaneError(cause instanceof Error ? cause.message : String(cause));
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
          void refreshUsage(usageDays());
          props.onProvidersChanged();
          notify(props.t("settings.connected"), { tone: "success" });
          return;
        }
        poll({ ...start, interval: result.interval ?? start.interval });
      } catch (cause) {
        setDevice(null);
        setPaneError(cause instanceof Error ? cause.message : String(cause));
      }
    }, Math.max(2, start.interval) * 1000);
  }

  async function logout() {
    setPaneError("");
    await authApi.logout("opencode").catch(() => undefined);
    refreshAuth();
    void refreshUsage(usageDays());
    props.onProvidersChanged();
  }

  async function saveKey() {
    if (!apiKey().trim()) return;
    setPaneError("");
    try {
      await authApi.storeKey(apiKey().trim(), "API key (service account)");
      setApiKey("");
      refreshAuth();
      props.onProvidersChanged();
      notify(props.t("settings.providerSaved"), { tone: "success" });
    } catch (cause) {
      setPaneError(cause instanceof Error ? cause.message : String(cause));
    }
  }

  function formatTokens(n: number) {
    if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(2)}M`;
    if (n >= 1_000) return `${(n / 1_000).toFixed(n >= 100_000 ? 0 : 1)}k`;
    return String(n);
  }

  function formatUsd(cost: number) {
    if (!Number.isFinite(cost) || cost <= 0) return "$0.00";
    return cost >= 0.01 ? `$${cost.toFixed(2)}` : `$${cost.toFixed(4)}`;
  }

  function usageMethodLabel(entry: ProviderUsageEntry) {
    switch (entry.connectionMethod) {
      case "cli":
        return props.t("settings.usageMethodCli");
      case "device":
        return props.t("settings.usageMethodDevice");
      case "key":
        return props.t("settings.usageMethodKey");
      case "env":
        return props.t("settings.usageMethodEnv");
      default:
        return props.t("settings.usageMethodPast");
    }
  }

  function opencodeMeters(go?: { rolling: Meter; weekly: Meter; monthly: Meter } | null) {
    if (!go) return [];
    return [
      { key: props.t("settings.rolling"), meter: go.rolling },
      { key: props.t("settings.weekly"), meter: go.weekly },
      { key: props.t("settings.monthly"), meter: go.monthly },
    ];
  }

  const sectionLabel = createMemo(() => {
    switch (section()) {
      case "appearance":
        return props.t("settings.appearance");
      case "spaces":
        return props.t("kern.spaces");
      case "shortcuts":
        return props.t("settings.helpNav");
      case "permissions":
        return props.t("settings.permissions");
      case "providers":
        return props.t("settings.providers");
      case "mcp":
        return props.t("settings.mcpServers");
      case "plugins":
        return props.t("settings.pluginsNav");
      case "connection":
        return props.t("settings.connection");
      case "usage":
        return props.t("settings.usageNav");
      default:
        return props.t("settings.appearance");
    }
  });

  function onNavKeyDown(event: KeyboardEvent, currentId: SettingsSection) {
    const idx = FLAT_NAV.indexOf(currentId);
    if (idx === -1) return;
    let nextIdx: number | null = null;
    if (event.key === "ArrowDown" || event.key === "ArrowRight") {
      nextIdx = (idx + 1) % FLAT_NAV.length;
    } else if (event.key === "ArrowUp" || event.key === "ArrowLeft") {
      nextIdx = (idx - 1 + FLAT_NAV.length) % FLAT_NAV.length;
    } else if (event.key === "Home") {
      nextIdx = 0;
    } else if (event.key === "End") {
      nextIdx = FLAT_NAV.length - 1;
    }
    if (nextIdx === null) return;
    event.preventDefault();
    const target = FLAT_NAV[nextIdx];
    selectSection(target);
    navRefs.get(target)?.focus();
  }

  function renderProviderRow(provider: ProviderInfo) {
    const isOpen = () => keyFor() === provider.id;
    const isAgy = () => provider.id === "antigravity";
    const brand = () => providerBrand(provider.id);
    const inputId = `provider-key-${provider.id}`;
    return (
      <div class="provider-row provider-row-key" classList={{ configured: Boolean(provider.configured) }}>
        <div class="provider-row-main">
          <span class="provider-logo">
            <BrandIcon name={brand()} size={15} color={BRAND_COLORS[brand()] ?? "currentColor"} />
          </span>
          <div class="provider-meta">
            <div class="provider-name">
              <span>{provider.name || provider.id}</span>
            </div>
            <div class="provider-subline">
              <span>
                {provider.modelCount} {provider.modelCount === 1 ? props.t("settings.modelOne") : props.t("settings.models")}
              </span>
              <Show when={provider.configured}>
                <span> · </span>
                <span>{props.t("settings.connected")}</span>
              </Show>
              <Show when={provider.env?.length}>
                <span> · </span>
                <code>{provider.env!.join(", ")}</code>
              </Show>
            </div>
          </div>
          <button
            type="button"
            class="btn ghost small"
            aria-expanded={isOpen()}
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
            <Show
              when={!isAgy()}
              fallback={
                <div class="provider-key provider-key-inline">
                  <span class="micro faint" style={{ flex: 1 }}>
                    {props.t("settings.antigravityManageHint")}
                  </span>
                  <button
                    type="button"
                    class="btn primary small"
                    onClick={() => selectSection("connection")}
                  >
                    {props.t("settings.openConnection")}
                  </button>
                </div>
              }
            >
              <div class="provider-key provider-key-inline">
                <label class="visually-hidden" for={inputId}>
                  {`${provider.name || provider.id} ${props.t("settings.apiKey")}`}
                </label>
                <input
                  id={inputId}
                  class="input"
                  type="password"
                  autocomplete="off"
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
                  type="button"
                  class="btn primary small"
                  disabled={savingProvider() === provider.id || !(providerKeys()[provider.id] ?? "").trim()}
                  onClick={() => void saveProviderKey(provider)}
                >
                  {savingProvider() === provider.id ? props.t("settings.saving") : props.t("settings.save")}
                </button>
                <Show when={provider.configured && !provider.envReady}>
                  <button
                    type="button"
                    class="btn ghost small"
                    disabled={savingProvider() === provider.id}
                    onClick={() => void removeProviderKey(provider)}
                  >
                    {props.t("settings.disconnectKey")}
                  </button>
                </Show>
              </div>
            </Show>
          </div>
        </div>
        <Show when={providerStatus()[provider.id]}>
          <span class="provider-status-line">{providerStatus()[provider.id]}</span>
        </Show>
      </div>
    );
  }

  return (
    <div class="settings">
      <header class="settings-head">
        <h1 class="display small">{props.t("settings.title")}</h1>
      </header>

      <div class="settings-layout">
        <aside class="settings-sidebar" aria-label={props.t("settings.title")}>
          <div class="settings-search">
            <Icon name="search" size={14} />
            <label class="visually-hidden" for="settings-quick-search">
              {props.t("settings.searchPlaceholder")}
            </label>
            <input
              id="settings-quick-search"
              ref={searchInputRef}
              type="search"
              value={settingsQuery()}
              placeholder={props.t("settings.searchPlaceholder")}
              onInput={(e) => setSettingsQuery(e.currentTarget.value)}
              onKeyDown={(e) => {
                if (e.key === "Escape" && settingsQuery()) {
                  e.stopPropagation();
                  setSettingsQuery("");
                } else if (e.key === "Enter" && searchMatches().length > 0) {
                  e.preventDefault();
                  selectSection(searchMatches()[0].section);
                  setSettingsQuery("");
                }
              }}
            />
            <Show when={settingsQuery()}>
              <button
                type="button"
                class="settings-search-clear"
                aria-label={props.t("settings.clearSearch")}
                onClick={() => setSettingsQuery("")}
              >
                <Icon name="x" size={12} />
              </button>
            </Show>
          </div>

          <Show
            when={settingsQuery().trim().length === 0}
            fallback={
              <div class="settings-search-results" role="list">
                <For
                  each={searchMatches()}
                  fallback={
                    <p class="settings-search-empty">
                      {props.t("settings.searchNoMatch", { query: settingsQuery().trim() })}
                    </p>
                  }
                >
                  {(entry) => (
                    <button
                      type="button"
                      class="settings-search-hit"
                      onClick={() => {
                        selectSection(entry.section);
                        setSettingsQuery("");
                      }}
                    >
                      <span class="settings-search-hit-title">{entry.title(props.t)}</span>
                      <span class="settings-search-hit-pane">{SECTION_LABELS_LOCALE(entry.section, props.t)}</span>
                    </button>
                  )}
                </For>
              </div>
            }
          >
            <nav class="settings-nav" role="tablist" aria-label={props.t("settings.title")}>
              <For each={NAV_GROUPS}>
                {(group) => (
                  <div class="settings-nav-group">
                    <span class="settings-nav-group-label">{group.label(props.t)}</span>
                    <For each={group.items}>
                      {(item) => {
                        const isActive = () => section() === item.id;
                        return (
                          <button
                            ref={(el) => navRefs.set(item.id, el)}
                            type="button"
                            role="tab"
                            id={`settings-tab-${item.id}`}
                            aria-selected={isActive()}
                            tabIndex={isActive() ? 0 : -1}
                            classList={{ active: isActive() }}
                            onClick={() => selectSection(item.id)}
                            onKeyDown={(e) => onNavKeyDown(e, item.id)}
                          >
                            <Icon name={item.icon} size={15} />
                            <span>{item.label(props.t)}</span>
                            <Show when={item.id === "providers"}>
                              <span class="settings-nav-count tabular">{configuredCount()}</span>
                            </Show>
                          </button>
                        );
                      }}
                    </For>
                  </div>
                )}
              </For>
            </nav>
          </Show>
        </aside>

        <div
          ref={contentRef}
          class="settings-content"
          role="tabpanel"
          aria-labelledby={`settings-tab-${section()}`}
        >
          <header class="settings-pane-head">
            <h2 id="settings-dialog-title">{sectionLabel()}</h2>
          </header>

          <Show when={paneError()}>
            <div class="settings-error-banner" role="alert">
              <Icon name="alert-triangle" size={14} />
              <span>{paneError()}</span>
              <button
                type="button"
                class="btn ghost tiny"
                onClick={() => setPaneError("")}
                aria-label={props.t("common.dismiss")}
              >
                <Icon name="x" size={12} />
              </button>
            </div>
          </Show>

          <Show when={section() === "appearance"}>
            <section class="settings-block">
              <div class="section-head">
                <p class="micro">{props.t("settings.themeAccent")}</p>
                <span class="settings-count-label">
                  {kernTheme() === "obsidian" ? "Obsidian" : "Bone"} · {activeAccentLabel()}
                </span>
              </div>
              <div class="form-row">
                <span id="settings-theme-label" class="micro">{props.t("settings.theme")}</span>
                <div class="segmented" role="group" aria-labelledby="settings-theme-label">
                  <button type="button" classList={{ active: kernTheme() === "obsidian" }} onClick={() => setKernTheme("obsidian")}>
                    Obsidian
                  </button>
                  <button type="button" classList={{ active: kernTheme() === "bone" }} onClick={() => setKernTheme("bone")}>
                    Bone
                  </button>
                </div>
              </div>
              <div class="form-row">
                <div>
                  <span id="settings-accent-label" class="micro">{props.t("settings.accentColor")}</span>
                  <p class="micro faint">{props.t("settings.activeAccent", { name: activeAccentLabel() })}</p>
                </div>
                <div class="accent-picker" role="group" aria-labelledby="settings-accent-label">
                  <For each={ACCENT_OPTIONS}>
                    {(opt) => {
                      const active = () => kernAccent() === opt.id;
                      return (
                        <button
                          type="button"
                          class="accent-swatch"
                          classList={{ active: active() }}
                          aria-label={`${opt.label} accent`}
                          aria-pressed={active()}
                          title={opt.label}
                          style={{ background: kernTheme() === "bone" ? opt.lightHex : opt.darkHex }}
                          onClick={() => setKernAccent(opt.id)}
                        >
                          <Show when={active()}>
                            <Icon name="check" size={11} />
                          </Show>
                        </button>
                      );
                    }}
                  </For>
                </div>
              </div>
              <div class="form-row">
                <span id="settings-density-label" class="micro">{props.t("settings.density")}</span>
                <div class="segmented" role="group" aria-labelledby="settings-density-label">
                  <button type="button" classList={{ active: kernDensity() === "comfortable" }} onClick={() => setKernDensity("comfortable")}>
                    {props.t("settings.comfortable")}
                  </button>
                  <button type="button" classList={{ active: kernDensity() === "compact" }} onClick={() => setKernDensity("compact")}>
                    {props.t("settings.compact")}
                  </button>
                </div>
              </div>
              <div class="form-row">
                <div>
                  <span id="settings-lang-label" class="micro">{props.t("settings.language")}</span>
                  <p class="micro faint">{props.t("settings.languageHint")}</p>
                </div>
                <div id="lang" class="segmented" role="group" aria-labelledby="settings-lang-label">
                  <button type="button" classList={{ active: props.lang === "fr" }} onClick={() => props.onLanguage("fr")}>
                    Français
                  </button>
                  <button type="button" classList={{ active: props.lang === "en" }} onClick={() => props.onLanguage("en")}>
                    English
                  </button>
                </div>
              </div>
            </section>

            <section class="settings-block">
              <div class="section-head">
                <p class="micro">{props.t("settings.behaviorFeedback")}</p>
              </div>
              <div class="form-row">
                <span id="settings-motion-label" class="micro">{props.t("settings.motion")}</span>
                <div class="segmented" role="group" aria-labelledby="settings-motion-label">
                  <button type="button" classList={{ active: kernMotion() === "full" }} onClick={() => setKernMotion("full")}>
                    {props.t("settings.full")}
                  </button>
                  <button type="button" classList={{ active: kernMotion() === "reduced" }} onClick={() => setKernMotion("reduced")}>
                    {props.t("settings.reduced")}
                  </button>
                  <button type="button" classList={{ active: kernMotion() === "off" }} onClick={() => setKernMotion("off")}>
                    {props.t("settings.off")}
                  </button>
                </div>
              </div>
              <div class="form-row">
                <span id="settings-emblem-label" class="micro">{props.t("settings.statusEmblem")}</span>
                <div class="segmented" role="group" aria-labelledby="settings-emblem-label">
                  <button type="button" classList={{ active: kernLiveLogo() }} onClick={() => setKernLiveLogo(true)}>
                    {props.t("settings.active")}
                  </button>
                  <button type="button" classList={{ active: !kernLiveLogo() }} onClick={() => setKernLiveLogo(false)}>
                    {props.t("settings.static")}
                  </button>
                </div>
              </div>
              <div class="form-row">
                <span id="settings-chimes-label" class="micro">{props.t("settings.chimes")}</span>
                <div class="segmented" role="group" aria-labelledby="settings-chimes-label">
                  <button type="button" classList={{ active: kernSound() }} onClick={() => setKernSound(true)}>
                    {props.t("settings.on")}
                  </button>
                  <button type="button" classList={{ active: !kernSound() }} onClick={() => setKernSound(false)}>
                    {props.t("settings.off")}
                  </button>
                </div>
              </div>
            </section>
          </Show>

          <Show when={section() === "spaces"}>
            <section class="settings-block">
              <div class="section-head">
                <p class="micro">{props.t("kern.spaces")}</p>
                <div class="row">
                  <span class="settings-count-label tabular">
                    {spaces().length === 1 ? props.t("settings.spaceOne") : props.t("settings.spacesCount", { count: spaces().length })}
                  </span>
                  <button
                    type="button"
                    class="btn primary small"
                    onClick={() => {
                      void pickFolder().then(async (picked) => {
                        if (!picked) return;
                        try {
                          await openProject(picked);
                          setSpaces(await api.projects());
                        } catch (cause) {
                          setPaneError(cause instanceof Error ? cause.message : String(cause));
                        }
                      });
                    }}
                  >
                    <Icon name="plus" size={12} /> {props.t("kern.addProjectConfirm")}
                  </button>
                </div>
              </div>
              <p class="settings-copy">{props.t("settings.spacesHint")}</p>
              <div class="provider-list">
                <For each={spaces()} fallback={<p class="notification-empty">{props.t("kern.noProjects")}</p>}>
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
                      setPaneError("");
                      try {
                        const updated = await api.updateProject(project.id, {
                          name: spaceName(),
                          instructions: spaceInstructions(),
                          defaultAgent: spaceAgent(),
                          defaultModel: spaceModel(),
                        });
                        setSpaces((list) => list.map((p) => (p.id === updated.id ? updated : p)));
                        setEditingSpaceId(null);
                        notify(props.t("settings.spaceUpdated"), { tone: "success", timeout: 1800 });
                      } catch (cause) {
                        setPaneError(cause instanceof Error ? cause.message : String(cause));
                      } finally {
                        setSavingSpace(false);
                      }
                    };
                    const modelIds = () =>
                      (props.models ?? []).map((m) => `${m.providerID}/${m.modelID}`);
                    const agentNames = () =>
                      (props.agents ?? []).map((a) => a.name);
                    return (
                      <div class="provider-row">
                        <div class="provider-row-main">
                          <div class="provider-meta">
                            <div class="provider-name">
                              <span>{project.name ?? project.worktree.split(/[\\/]/).filter(Boolean).pop()}</span>
                            </div>
                            <div class="provider-subline">
                              <code>{project.worktree}</code>
                              <Show when={project.instructions}>
                                <span> · {props.t("settings.customInstructions")}</span>
                              </Show>
                            </div>
                          </div>
                          <button type="button" class="btn ghost small" aria-expanded={editing()} onClick={startEdit}>
                            {editing() ? props.t("settings.close") : props.t("settings.configureSpace")}
                          </button>
                          <button type="button" class="btn ghost small" onClick={() => props.onOpenSpace?.(project.id)}>
                            {props.t("kern.open")}
                          </button>
                        </div>
                        <Show when={editing()}>
                          <div class="space-edit-form">
                            <label class="studio-field">
                              <span class="micro">{props.t("settings.spaceName")}</span>
                              <input
                                class="input"
                                value={spaceName()}
                                onInput={(e) => setSpaceName(e.currentTarget.value)}
                                placeholder={props.t("settings.projectDisplayName")}
                              />
                            </label>
                            <div class="space-edit-grid">
                              <label class="studio-field">
                                <span class="micro">{props.t("settings.defaultAgent")}</span>
                                <Show
                                  when={agentNames().length > 0}
                                  fallback={
                                    <input
                                      class="input"
                                      value={spaceAgent()}
                                      onInput={(e) => setSpaceAgent(e.currentTarget.value)}
                                      placeholder="build"
                                    />
                                  }
                                >
                                  <select
                                    class="select"
                                    value={spaceAgent()}
                                    onChange={(e) => setSpaceAgent(e.currentTarget.value)}
                                  >
                                    <option value="">{props.t("settings.inheritDefault")}</option>
                                    <For each={props.agents ?? []}>
                                      {(agent) => <option value={agent.name}>{agent.name}</option>}
                                    </For>
                                    <Show when={spaceAgent() && !agentNames().includes(spaceAgent())}>
                                      <option value={spaceAgent()}>{spaceAgent()}</option>
                                    </Show>
                                  </select>
                                </Show>
                              </label>
                              <label class="studio-field">
                                <span class="micro">{props.t("settings.defaultModel")}</span>
                                <Show
                                  when={modelIds().length > 0}
                                  fallback={
                                    <input
                                      class="input"
                                      value={spaceModel()}
                                      onInput={(e) => setSpaceModel(e.currentTarget.value)}
                                      placeholder="provider/model"
                                    />
                                  }
                                >
                                  <select
                                    class="select"
                                    value={spaceModel()}
                                    onChange={(e) => setSpaceModel(e.currentTarget.value)}
                                  >
                                    <option value="">{props.t("settings.inheritDefault")}</option>
                                    <For each={props.models ?? []}>
                                      {(model) => {
                                        const val = `${model.providerID}/${model.modelID}`;
                                        return (
                                          <option value={val}>
                                            {model.name ? `${model.name} (${model.providerID})` : val}
                                          </option>
                                        );
                                      }}
                                    </For>
                                    <Show when={spaceModel() && !modelIds().includes(spaceModel())}>
                                      <option value={spaceModel()}>{spaceModel()}</option>
                                    </Show>
                                  </select>
                                </Show>
                              </label>
                            </div>
                            <label class="studio-field">
                              <span class="micro">{props.t("settings.spaceInstructions")}</span>
                              <textarea
                                class="input"
                                rows={3}
                                value={spaceInstructions()}
                                onInput={(e) => setSpaceInstructions(e.currentTarget.value)}
                                placeholder={props.t("settings.spaceInstructionsPlaceholder")}
                              />
                            </label>
                            <div class="space-edit-actions">
                              <button type="button" class="btn ghost small" onClick={() => setEditingSpaceId(null)}>
                                {props.t("common.cancel")}
                              </button>
                              <button
                                type="button"
                                class="btn primary small shell-glow"
                                disabled={savingSpace()}
                                onClick={() => void saveEdit()}
                              >
                                {savingSpace() ? props.t("settings.saving") : props.t("settings.saveSpace")}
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
                <p class="micro">{props.t("settings.helpGettingStarted")}</p>
              </div>
              <div class="form-row">
                <div>
                  <span class="micro">{TOURS.core.title(props.t)}</span>
                  <p class="micro faint">
                    {TOURS.core.description(props.t)} · {TOURS.core.durationLabel(props.t)}
                    {isTourCompleted("core") ? ` · ${props.t("tour.completedLabel")}` : ""}
                  </p>
                </div>
                <button
                  type="button"
                  class="btn primary small shell-glow"
                  onClick={() => void startTour("core")}
                >
                  <Icon name="play" size={12} /> {props.t("settings.replayGuidedTour")}
                </button>
              </div>
              <div class="form-row">
                <div>
                  <span class="micro">{TOURS.models.title(props.t)}</span>
                  <p class="micro faint">
                    {TOURS.models.description(props.t)} · {TOURS.models.durationLabel(props.t)}
                  </p>
                </div>
                <button
                  type="button"
                  class="btn ghost small"
                  onClick={() => void startTour("models")}
                >
                  {props.t("settings.startTour")}
                </button>
              </div>
              <div class="form-row">
                <div>
                  <span class="micro">{TOURS.workbench.title(props.t)}</span>
                  <p class="micro faint">
                    {TOURS.workbench.description(props.t)} · {TOURS.workbench.durationLabel(props.t)}
                  </p>
                </div>
                <button
                  type="button"
                  class="btn ghost small"
                  onClick={() => void startTour("workbench")}
                >
                  {props.t("settings.startTour")}
                </button>
              </div>
            </section>

            <section class="settings-block">
              <div class="section-head">
                <p class="micro">{props.t("settings.shortcutsNavGroup")}</p>
                <div class="segmented" role="group" aria-label={props.t("settings.shortcutModifier")}>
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
                      <span class="micro">{props.t("settings.searchChatsActions")}</span>
                      <span class="shortcut-keys">
                        <kbd class="kbd">{modKey()}</kbd>
                        <kbd class="kbd">K</kbd>
                      </span>
                    </div>
                    <div class="form-row">
                      <span class="micro">{props.t("settings.newChat")}</span>
                      <span class="shortcut-keys">
                        <kbd class="kbd">{modKey()}</kbd>
                        <kbd class="kbd">N</kbd>
                      </span>
                    </div>
                    <div class="form-row">
                      <span class="micro">{props.t("settings.openSettings")}</span>
                      <span class="shortcut-keys">
                        <kbd class="kbd">{modKey()}</kbd>
                        <kbd class="kbd">,</kbd>
                      </span>
                    </div>
                    <div class="form-row">
                      <span class="micro">{props.t("settings.closeActiveTab")}</span>
                      <span class="shortcut-keys">
                        <kbd class="kbd">{modKey()}</kbd>
                        <kbd class="kbd">W</kbd>
                      </span>
                    </div>
                  </>
                );
              })()}
            </section>

            <section class="settings-block">
              <div class="section-head">
                <p class="micro">{props.t("settings.shortcutsPanelsGroup")}</p>
              </div>
              {(() => {
                const modKey = () => (shortcutPlatform() === "mac" ? "⌘" : "Ctrl");
                return (
                  <>
                    <div class="form-row">
                      <span class="micro">{props.t("settings.toggleStudioSplit")}</span>
                      <span class="shortcut-keys">
                        <kbd class="kbd">Shift</kbd>
                        <kbd class="kbd">{modKey()}</kbd>
                        <kbd class="kbd">D</kbd>
                      </span>
                    </div>
                    <div class="form-row">
                      <span class="micro">{props.t("settings.toggleTerminal")}</span>
                      <span class="shortcut-keys">
                        <kbd class="kbd">Shift</kbd>
                        <kbd class="kbd">{modKey()}</kbd>
                        <kbd class="kbd">T</kbd>
                      </span>
                    </div>
                  </>
                );
              })()}
            </section>

            <section class="settings-block">
              <div class="section-head">
                <p class="micro">{props.t("settings.shortcutsComposerGroup")}</p>
              </div>
              <div class="form-row">
                <span class="micro">{props.t("settings.sendMessage")}</span>
                <span class="shortcut-keys">
                  <kbd class="kbd">Enter</kbd>
                </span>
              </div>
              <div class="form-row">
                <span class="micro">{props.t("settings.newLine")}</span>
                <span class="shortcut-keys">
                  <kbd class="kbd">Shift</kbd>
                  <kbd class="kbd">Enter</kbd>
                </span>
              </div>
            </section>
          </Show>

          <Show when={section() === "permissions"}>
            <section class="settings-block">
              <div class="section-head">
                <p class="micro">{props.t("settings.permissions")}</p>
                <span class="settings-count-label">
                  {neverAsk() ? props.t("settings.neverAskOn") : props.t("settings.neverAskOff")}
                </span>
              </div>
              <p class="settings-copy">{props.t("settings.neverAskHint")}</p>
              <label for="perm-never-ask" class="form-row permission-toggle-row">
                <div>
                  <span class="micro">{props.t("settings.neverAsk")}</span>
                  <p class="micro faint">{props.t("settings.neverAskToggleHint")}</p>
                </div>
                <input
                  id="perm-never-ask"
                  ref={(el) => el.setAttribute("switch", "")}
                  type="checkbox"
                  class="rc-native-switch"
                  checked={neverAsk()}
                  disabled={savingPermissions()}
                  onChange={() => void toggleNeverAsk()}
                />
              </label>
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
                <p class="micro">{props.t("settings.mcpBuiltin")}</p>
                <Show when={builtinMcp()}>
                  <span class="settings-count-label">{props.t("settings.mcpBuiltinActive")}</span>
                </Show>
              </div>
              <Show when={builtinMcp()}>
                {(info) => (
                  <>
                    <p class="settings-copy">
                      {props.t("settings.mcpBuiltinDesc", {
                        uiCount: info().uiSkillCount,
                        total: info().skillCount,
                      })}
                    </p>
                    <p class="micro faint">
                      {props.t("settings.mcpBuiltinTools", { list: info().tools.join(", ") })}
                    </p>
                    <Show when={info().hostReaCli}>
                      <p class="micro faint">
                        {props.t("settings.mcpHostRea")}
                      </p>
                    </Show>
                    <div class="form-row">
                      <span class="micro faint">
                        {info().skillCount} skills · {info().reSkillCount} RE · {info().uiSkillCount} UI
                      </span>
                      <button
                        type="button"
                        class="btn ghost small"
                        onClick={() => setShowBuiltinSkills((v) => !v)}
                      >
                        {showBuiltinSkills() ? props.t("settings.hideSkills") : props.t("settings.showSkills")}
                      </button>
                    </div>
                    <Show when={showBuiltinSkills()}>
                      <div class="provider-list">
                        <For each={info().skills}>
                          {(sk) => (
                            <div class="provider-row">
                              <div class="provider-row-main">
                                <div class="provider-meta">
                                  <span class="provider-name">{sk.displayName}</span>
                                  <div class="provider-subline">
                                    <span>{sk.category === "re" ? "RE" : "UI"} · {sk.fileCount} docs</span>
                                  </div>
                                </div>
                              </div>
                            </div>
                          )}
                        </For>
                      </div>
                    </Show>
                  </>
                )}
              </Show>
            </section>

            <section class="settings-block">
              <div class="section-head">
                <p class="micro">{props.t("settings.mcpExternal")}</p>
                <button type="button" class="btn ghost small" onClick={() => void loadMcp()}>
                  <Icon name="refresh" size={13} /> {props.t("settings.refresh")}
                </button>
              </div>
              <p class="settings-copy">
                {props.t("settings.mcpExternalHint")} · {props.t("settings.remoteOauthHint")}
              </p>
              <div class="provider-list">
                <For each={Object.entries(mcpServers())} fallback={<p class="notification-empty">{props.t("settings.noMcp")}</p>}>
                  {([name, server]) => (
                    <div class="provider-row">
                      <div class="provider-row-main">
                        <div class="provider-meta">
                          <span class="provider-name">{name}</span>
                          <div class="provider-subline">
                            <span>{server.type === "remote" ? server.url : props.t("settings.localStdio")}</span>
                          </div>
                        </div>
                        <Show when={server.type === "remote" && server.oauth}>
                          <span class="settings-count-label">
                            {mcpStatus()[name]?.status === "connected"
                              ? props.t("settings.connectedState")
                              : mcpStatus()[name]?.status === "error"
                                ? props.t("settings.errorState")
                                : props.t("settings.idleState")}
                          </span>
                          <button
                            type="button"
                            class="btn ghost small"
                            disabled={mcpBusy() === name}
                            onClick={() =>
                              mcpStatus()[name]?.status === "connected"
                                ? void disconnectMcp(name)
                                : void connectMcp(name)
                            }
                          >
                            {mcpStatus()[name]?.status === "connected" ? props.t("settings.disconnect") : props.t("settings.connect")}
                          </button>
                        </Show>
                        <Show when={server.type === "local"}>
                          <span class="settings-count-label">stdio</span>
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
                              {copiedField() === `mcp-${name}` ? props.t("settings.copied") : props.t("settings.copyUrl")}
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
                <p class="micro">{props.t("settings.pluginsNav")}</p>
                <span class="settings-count-label tabular">
                  {props.t("settings.pluginsEnabled", { count: plugins().filter((plugin) => plugin.enabled).length })}
                </span>
              </div>
              <p class="settings-copy">{props.t("settings.pluginsHint")}</p>
              <div class="provider-list">
                <For each={plugins()} fallback={<p class="notification-empty">{props.t("settings.noPlugins")}</p>}>
                  {(plugin) => (
                    <div class="provider-row">
                      <div class="provider-row-main">
                        <div class="provider-meta">
                          <span class="provider-name">{plugin.id}</span>
                          <div class="provider-subline">
                            <span>
                              {plugin.runtime ?? props.t("settings.unknownRuntime")} · {plugin.manifest ?? props.t("settings.noManifest")} ·{" "}
                              {plugin.capabilities.join(", ") || props.t("settings.noCapabilities")}
                            </span>
                          </div>
                        </div>
                        <span class="settings-count-label">
                          {plugin.enabled ? props.t("settings.enabled") : props.t("settings.disabled")}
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
                  <span class="settings-count-label tabular">
                    {props.t("settings.totalProviders", { connected: configuredCount(), total: Object.keys(props.providers).length })}
                  </span>
                  <button type="button" class="btn ghost small" onClick={() => void refreshCatalog()}>
                    <Icon name="refresh" size={13} /> {props.t("settings.refreshCatalog")}
                  </button>
                </div>
              </div>
              <p class="settings-copy settings-provider-hint">{props.t("settings.providerHint")}</p>
              <div class="provider-toolbar" data-tour="settings-providers-toolbar">
                <div class="search-field provider-search-x">
                  <Icon name="search" size={14} />
                  <label class="visually-hidden" for="provider-filter-input">
                    {props.t("settings.filterProviders")}
                  </label>
                  <input
                    id="provider-filter-input"
                    value={providerQuery()}
                    placeholder={props.t("settings.filterProviders")}
                    onInput={(event) => setProviderQuery(event.currentTarget.value)}
                  />
                </div>
                <div class="segmented" role="group" aria-label={props.t("settings.providers")}>
                  <button
                    type="button"
                    classList={{ active: providerFilter() === "all" }}
                    onClick={() => setProviderFilter("all")}
                  >
                    {props.t("settings.filterAll")}
                  </button>
                  <button
                    type="button"
                    classList={{ active: providerFilter() === "active" }}
                    onClick={() => setProviderFilter("active")}
                  >
                    {props.t("settings.filterActive")} ({configuredCount()})
                  </button>
                </div>
              </div>

              <Show
                when={providerList().length > 0}
                fallback={<p class="settings-copy">{props.t("settings.noProviders")}</p>}
              >
                <Show when={configuredProviders().length > 0 && catalogProviders().length > 0 && providerFilter() === "all"}>
                  <p class="provider-group-label">{props.t("settings.connectedGroup")}</p>
                </Show>
                <div class="provider-list">
                  <For each={configuredProviders()}>{renderProviderRow}</For>
                </div>
                <Show when={catalogProviders().length > 0}>
                  <Show when={configuredProviders().length > 0 && providerFilter() === "all"}>
                    <p class="provider-group-label">{props.t("settings.catalogGroup")}</p>
                  </Show>
                  <div class="provider-list">
                    <For each={catalogProviders()}>{renderProviderRow}</For>
                  </div>
                </Show>
              </Show>

              <div class="custom-provider">
                <button
                  type="button"
                  class="btn ghost small custom-provider-trigger"
                  aria-expanded={customOpen()}
                  onClick={() => setCustomOpen((open) => !open)}
                >
                  <Icon name={customOpen() ? "chevron-down" : "plus"} size={13} />
                  {props.t("settings.addProvider")}
                </button>
                <Show when={customOpen()}>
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
                      <input class="input" type="password" autocomplete="off" value={customKey()} onInput={(event) => setCustomKey(event.currentTarget.value)} />
                    </label>
                  </div>
                  <button type="button" class="btn primary small" onClick={() => void addCustomProvider()}>
                    {props.t("settings.add")}
                  </button>
                </Show>
              </div>
            </section>
          </Show>

          <Show when={section() === "connection"}>
            <section class="settings-block" data-tour="settings-connection-card">
              <div class="section-head">
                <p class="micro">{props.t("settings.auth")}</p>
                <span class="settings-count-label">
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
                    <button type="button" class="btn ghost small" onClick={() => void logout()}>
                      {props.t("settings.disconnect")}
                    </button>
                  </div>
                }
              >
                <div class="auth-grid">
                  <div class="auth-card">
                    <p class="micro">{props.t("settings.console")}</p>
                    <p class="micro faint">{props.t("settings.consoleHint")}</p>
                    <Show
                      when={device()}
                      fallback={
                        <button type="button" class="btn primary small auth-connect-btn" onClick={() => void startDevice()}>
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
                              {copiedField() === "device-code" ? props.t("settings.copied") : props.t("settings.copyCode")}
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
                              {copiedField() === "device-url" ? props.t("settings.copied") : props.t("settings.copyUrl")}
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
                      <label class="visually-hidden" for="service-api-key">
                        {props.t("settings.apiKeyCard")}
                      </label>
                      <input
                        id="service-api-key"
                        class="input"
                        type="password"
                        autocomplete="off"
                        placeholder="sk-…"
                        value={apiKey()}
                        onInput={(event) => setApiKey(event.currentTarget.value)}
                      />
                      <button
                        type="button"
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

              <div class="auth-card auth-card-standalone">
                <div class="section-head">
                  <p class="micro">{props.t("settings.antigravityTitle")}</p>
                  <span class="settings-count-label">
                    {agyStatus()?.installed
                      ? props.t("settings.antigravityReadyBadge", { count: agyStatus()?.modelCount ?? 0 })
                      : props.t("settings.antigravityUnavailable")}
                  </span>
                </div>
                <p class="micro faint">
                  {agyStatus()?.installed
                    ? props.t("settings.antigravityDetected", { path: agyStatus()?.binary ?? "agy" })
                    : props.t("settings.antigravityMissing")}
                </p>
                <Show when={agyStatus()?.installed}>
                  <button
                    type="button"
                    class="btn primary small auth-connect-btn"
                    disabled={agyLoggingIn()}
                    onClick={() => void loginAntigravity()}
                  >
                    {agyLoggingIn() ? props.t("settings.antigravityLoggingIn") : props.t("settings.antigravityLogin")}
                  </button>
                </Show>
              </div>
            </section>
          </Show>

          <Show when={section() === "usage"}>
            <section class="settings-block">
              <div class="section-head usage-section-head">
                <div>
                  <p class="micro">{props.t("settings.usage")}</p>
                  <p class="settings-copy" style={{ margin: "4px 0 0" }}>
                    {props.t("settings.usageOverviewSub")}
                  </p>
                </div>
                <div class="row">
                  <div class="segmented" role="group" aria-label={props.t("settings.usagePeriod")}>
                    {(
                      [
                        [1, props.t("settings.period24h")],
                        [7, props.t("settings.period7d")],
                        [30, props.t("settings.period30d")],
                        [0, props.t("settings.periodAll")],
                      ] as [number, string][]
                    ).map(([days, label]) => (
                      <button
                        type="button"
                        classList={{ active: usageDays() === days }}
                        onClick={() => setUsageDays(days)}
                      >
                        {label}
                      </button>
                    ))}
                  </div>
                  <button
                    type="button"
                    class="btn ghost small"
                    disabled={usageLoading()}
                    onClick={() => void refreshUsage(usageDays())}
                  >
                    <Icon name="refresh" size={12} /> {props.t("settings.refresh")}
                  </button>
                </div>
              </div>

              <div class="usage-kpi-grid">
                <div class="usage-kpi-card">
                  <span class="usage-kpi-label">{props.t("settings.usageTotalTokens")}</span>
                  <strong class="usage-kpi-value tabular">
                    {formatTokens(usage()?.summary?.totalTokenCount ?? 0)}
                  </strong>
                  <span class="usage-kpi-sub tabular">
                    {formatTokens(usage()?.summary?.totalTokens.input ?? 0)} {props.t("settings.usageIn")} ·{" "}
                    {formatTokens(usage()?.summary?.totalTokens.output ?? 0)} {props.t("settings.usageOut")}
                  </span>
                </div>
                <div class="usage-kpi-card">
                  <span class="usage-kpi-label">{props.t("settings.usageEstCost")}</span>
                  <strong class="usage-kpi-value tabular">
                    {formatUsd(usage()?.summary?.totalCost ?? 0)}
                  </strong>
                  <span class="usage-kpi-sub">
                    {props.t("settings.usageCostNote")}
                  </span>
                </div>
                <div class="usage-kpi-card">
                  <span class="usage-kpi-label">{props.t("settings.usageTurns")}</span>
                  <strong class="usage-kpi-value tabular">
                    {usage()?.summary?.totalRequests ?? 0}
                  </strong>
                  <span class="usage-kpi-sub tabular">
                    {props.t("settings.usageSessionsCount", {
                      count: usage()?.summary?.totalSessions ?? 0,
                    })}
                  </span>
                </div>
                <div class="usage-kpi-card">
                  <span class="usage-kpi-label">{props.t("settings.usageActiveProviders")}</span>
                  <strong class="usage-kpi-value tabular">
                    {usage()?.summary?.connectedProviders ?? 0}
                  </strong>
                  <span class="usage-kpi-sub tabular">
                    {props.t("settings.usageUsedCount", {
                      count: usage()?.summary?.usedProviders ?? 0,
                    })}
                  </span>
                </div>
              </div>

              <Show
                when={(usage()?.providers?.length ?? 0) > 0}
                fallback={
                  <div class="usage-empty-panel">
                    <p class="usage-empty-hint">{props.t("settings.usageHint")}</p>
                    <div class="row">
                      <button
                        type="button"
                        class="btn primary small"
                        onClick={() => selectSection("providers")}
                      >
                        {props.t("settings.connect")}
                      </button>
                      <button
                        type="button"
                        class="btn ghost small"
                        onClick={() => selectSection("connection")}
                      >
                        {props.t("settings.openConnection")}
                      </button>
                    </div>
                  </div>
                }
              >
                <div class="usage-providers-list">
                  <For each={usage()?.providers ?? []}>
                    {(entry) => {
                      const brand = () => providerBrand(entry.id);
                      const showAllModels = () => Boolean(expandedUsageModels()[entry.id]);
                      const visibleModels = () =>
                        showAllModels() ? entry.models : entry.models.slice(0, 4);
                      const cacheTotal = () =>
                        entry.tokens.cacheRead + entry.tokens.cacheWrite;
                      return (
                        <article class="usage-provider-card">
                          <div class="usage-provider-head">
                            <div class="usage-provider-ident">
                              <span class="provider-brand" style={{ color: BRAND_COLORS[brand()] ?? "var(--text-secondary)" }}>
                                <BrandIcon name={brand()} size={16} color={BRAND_COLORS[brand()] ?? "currentColor"} />
                              </span>
                              <div class="usage-provider-copy">
                                <div class="usage-provider-title-row">
                                  <span class="usage-provider-name">{entry.name}</span>
                                </div>
                                <span class="usage-provider-meta">
                                  {usageMethodLabel(entry)}
                                  {entry.connectionDetail ? ` · ${entry.connectionDetail}` : ""}
                                </span>
                              </div>
                            </div>
                            <div class="usage-provider-totals">
                              <Show
                                when={entry.requests > 0 || entry.totalTokens > 0}
                                fallback={
                                  <span class="usage-ready-label">
                                    {entry.configured
                                      ? props.t("settings.usageReady")
                                      : props.t("settings.disconnected")}
                                  </span>
                                }
                              >
                                <span class="usage-total-tokens tabular">
                                  {formatTokens(entry.totalTokens)} {props.t("settings.usageTokensShort")}
                                </span>
                                <span class="usage-total-cost tabular">
                                  {entry.cost > 0 ? formatUsd(entry.cost) : `${entry.requests} ${props.t("settings.usageTurnsShort")}`}
                                </span>
                              </Show>
                            </div>
                          </div>

                          {/* Live remote quota / balance when supported by provider */}
                          <Show when={entry.quota}>
                            {(q) => (
                              <div class="usage-quota-box">
                                <Show when={q().kind === "opencode" ? (q() as Extract<ProviderQuota, { kind: "opencode" }>) : undefined}>
                                  {(oc) => (
                                    <>
                                      <Show when={oc().org?.name ?? oc().org?.id}>
                                        {(orgLabel) => (
                                          <div class="usage-org-row">
                                            <span class="usage-org-name">{orgLabel()}</span>
                                            <span class="settings-count-label">{props.t("settings.workspace")}</span>
                                          </div>
                                        )}
                                      </Show>
                                      <Show when={opencodeMeters(oc().go).length > 0}>
                                        <div class="meters">
                                          <For each={opencodeMeters(oc().go)}>
                                            {(m) => (
                                              <div class="meter-row">
                                                <span class="micro">{m.key}</span>
                                                <div class="meter">
                                                  <span style={{ width: `${Math.min(100, m.meter.percent)}%` }} />
                                                </div>
                                                <span class="micro tabular">{m.meter.percent.toFixed(1)}%</span>
                                                <span class="micro faint">{m.meter.status}</span>
                                              </div>
                                            )}
                                          </For>
                                        </div>
                                      </Show>
                                    </>
                                  )}
                                </Show>

                                <Show when={q().kind === "openrouter" ? (q() as Extract<ProviderQuota, { kind: "openrouter" }>) : undefined}>
                                  {(or) => {
                                    const pct = () => {
                                      if (or().limit && or().limit! > 0 && or().usage != null) {
                                        return Math.min(100, (or().usage! / or().limit!) * 100);
                                      }
                                      if (or().totalCredits && or().totalCredits! > 0 && or().totalUsage != null) {
                                        return Math.min(100, (or().totalUsage! / or().totalCredits!) * 100);
                                      }
                                      return null;
                                    };
                                    return (
                                      <div class="usage-remote-stats">
                                        <div class="usage-remote-row">
                                          <span class="micro">{props.t("settings.usageAccountQuota")}</span>
                                          <span class="micro tabular">
                                            {or().limit != null
                                              ? `${formatUsd(or().limitRemaining ?? Math.max(0, or().limit! - (or().usage ?? 0)))} ${props.t("settings.usageRemaining")} / ${formatUsd(or().limit!)}`
                                              : or().totalCredits != null
                                                ? `${formatUsd(Math.max(0, or().totalCredits! - (or().totalUsage ?? 0)))} ${props.t("settings.usageRemaining")}`
                                                : `${formatUsd(or().usage ?? 0)} ${props.t("settings.usageSpent")}`}
                                            {or().limitReset ? ` · ${or().limitReset}` : ""}
                                          </span>
                                        </div>
                                        <Show when={pct() !== null}>
                                          <div class="meter">
                                            <span style={{ width: `${pct()!}%` }} />
                                          </div>
                                        </Show>
                                      </div>
                                    );
                                  }}
                                </Show>

                                <Show when={q().kind === "deepseek" ? (q() as Extract<ProviderQuota, { kind: "deepseek" }>) : undefined}>
                                  {(ds) => (
                                    <div class="usage-remote-stats">
                                      <div class="usage-remote-row">
                                        <span class="micro">{props.t("settings.usageAccountBalance")}</span>
                                        <span class="micro tabular">
                                          {ds().balances.length > 0
                                            ? ds()
                                                .balances.map((b) => `${b.totalBalance} ${b.currency}`)
                                                .join(" · ")
                                            : ds().isAvailable
                                              ? props.t("settings.connected")
                                              : props.t("settings.disconnected")}
                                        </span>
                                      </div>
                                    </div>
                                  )}
                                </Show>
                              </div>
                            )}
                          </Show>

                          <Show
                            when={entry.requests > 0 || entry.totalTokens > 0}
                            fallback={
                              <p class="usage-provider-idle">
                                {entry.configured ? props.t("settings.usageNoActivity") : props.t("settings.usageHint")}
                              </p>
                            }
                          >
                            <div class="usage-stats-strip">
                              <div class="usage-stat-cell">
                                <span>{props.t("settings.usageTurns")}</span>
                                <strong class="tabular">{entry.requests}</strong>
                              </div>
                              <div class="usage-stat-cell">
                                <span>{props.t("settings.usageInput")}</span>
                                <strong class="tabular">{formatTokens(entry.tokens.input)}</strong>
                              </div>
                              <div class="usage-stat-cell">
                                <span>{props.t("settings.usageOutput")}</span>
                                <strong class="tabular">{formatTokens(entry.tokens.output)}</strong>
                              </div>
                              <Show when={cacheTotal() > 0}>
                                <div class="usage-stat-cell">
                                  <span>{props.t("settings.usageCache")}</span>
                                  <strong class="tabular">{formatTokens(cacheTotal())}</strong>
                                </div>
                              </Show>
                              <Show when={entry.tokens.reasoning > 0}>
                                <div class="usage-stat-cell">
                                  <span>{props.t("settings.usageReasoning")}</span>
                                  <strong class="tabular">{formatTokens(entry.tokens.reasoning)}</strong>
                                </div>
                              </Show>
                            </div>

                            <Show when={entry.models.length > 0}>
                              <div class="usage-models-list">
                                <For each={visibleModels()}>
                                  {(m) => (
                                    <div class="usage-model-row">
                                      <span class="usage-model-name" title={m.id}>{m.name}</span>
                                      <span class="usage-model-stat tabular">
                                        {m.requests}× · {formatTokens(m.totalTokens)} tok
                                        {m.cost > 0 ? ` · ${formatUsd(m.cost)}` : ""}
                                      </span>
                                    </div>
                                  )}
                                </For>
                                <Show when={entry.models.length > 4}>
                                  <button
                                    type="button"
                                    class="link-btn usage-more-models"
                                    onClick={() =>
                                      setExpandedUsageModels((prev) => ({
                                        ...prev,
                                        [entry.id]: !prev[entry.id],
                                      }))
                                    }
                                  >
                                    {showAllModels()
                                      ? props.t("settings.showLess")
                                      : props.t("settings.usageShowAllModels", { count: entry.models.length })}
                                  </button>
                                </Show>
                              </div>
                            </Show>
                          </Show>

                          <Show when={!entry.configured}>
                            <div class="usage-provider-foot">
                              <button
                                type="button"
                                class="btn ghost small"
                                onClick={() => selectSection(entry.id === "opencode" || entry.id === "antigravity" ? "connection" : "providers")}
                              >
                                {props.t("settings.connect")}
                              </button>
                            </div>
                          </Show>
                        </article>
                      );
                    }}
                  </For>
                </div>
              </Show>
            </section>
          </Show>
        </div>
      </div>
    </div>
  );
}

function SECTION_LABELS_LOCALE(section: SettingsSection, t: T): string {
  switch (section) {
    case "appearance":
      return t("settings.appearance");
    case "spaces":
      return t("kern.spaces");
    case "shortcuts":
      return t("settings.helpNav");
    case "permissions":
      return t("settings.permissions");
    case "providers":
      return t("settings.providers");
    case "mcp":
      return "MCP";
    case "plugins":
      return t("settings.pluginsNav");
    case "connection":
      return t("settings.connection");
    case "usage":
      return t("settings.usageNav");
  }
}
