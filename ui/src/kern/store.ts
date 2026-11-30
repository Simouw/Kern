import { createEffect, createSignal } from "solid-js";
import {
  api,
  eventSource,
  studioApi,
  loadToken,
  saveToken,
  Unauthorized,
  type AgentInfo,
  type InboxEntry,
  type ModelInfo,
  type PermissionRequest,
  type Project,
  type ProviderInfo,
  type QueueEntry,
  type Session,
  type SessionState,
  type StudioAttachment,
  type StudioCompatibility,
  type TimelineItem,
} from "../api";
import { askText, confirmDialog } from "../dialog";
import { playSettleChime } from "./effects";
import type { FilePeekTarget } from "./FilePeek";
import { initOnboardingOnBoot, readOnboardingState } from "./tour/TourController";
import { readStore, writeStore } from "../lib";
import { notify } from "../toast";
import { translator, type Lang, type T } from "../i18n";

const LANG_KEY = "kern.lang";

function initialLang(): Lang {
  try {
    return localStorage.getItem(LANG_KEY) === "fr" ? "fr" : "en";
  } catch {
    return "en";
  }
}

export const [lang, setLangSignal] = createSignal<Lang>(initialLang());

export function setLang(value: Lang) {
  setLangSignal(value);
  try {
    localStorage.setItem(LANG_KEY, value);
  } catch {
    /* local preference only */
  }
}

// Read the language signal inside the translator so every t("…") call in a
// running Solid computation re-renders when the setting changes.
export const t: T = (key, variables) => translator(lang())(key, variables);

export type View = "chat" | "settings" | "git" | "re";
export type SortMode = "date" | "project";
export type MobileTab = "chats" | "chat" | "inbox" | "spaces" | "settings";
export type InboxFilter = "needs" | "working" | "review" | "all";

const FAVORITES_KEY = "kern.favorites";
const TABS_KEY = "kern.tabs";
const LAST_SESSION_KEY = "kern.lastSession";
const SORT_KEY = "kern.sort";
const STUDIO_OPEN_KEY = "kern.studioOpen";

const sortFromStore = (): SortMode => {
  try {
    return localStorage.getItem(SORT_KEY) === "project" ? "project" : "date";
  } catch {
    return "date";
  }
};

const initialParams = new URLSearchParams(window.location.search);
const requestedSession = initialParams.get("session");

export const [hasToken, setHasToken] = createSignal(Boolean(loadToken()));
export const [ready, setReady] = createSignal(false);
export const [bootError, setBootError] = createSignal("");
export const [error, setError] = createSignal("");

export const [projects, setProjects] = createSignal<Project[]>([]);
export const [sessions, setSessions] = createSignal<Session[]>([]);
export const [models, setModels] = createSignal<ModelInfo[]>([]);
export const [providers, setProviders] = createSignal<Record<string, ProviderInfo>>({});
export const [agents, setAgents] = createSignal<AgentInfo[]>([]);
export const [neverAsk, setNeverAsk] = createSignal(false);
export const [inbox, setInbox] = createSignal<InboxEntry[]>([]);

export const [spaceId, setSpaceId] = createSignal<string>("");
export const [current, setCurrent] = createSignal<Session | null>(null);
export const [tabsByProject, setTabsByProject] = createSignal<Record<string, string[]>>({});
export const [favorites, setFavorites] = createSignal<string[]>(readStore<string[]>(FAVORITES_KEY, []));
export const [sortMode, setSortModeSignal] = createSignal<SortMode>(sortFromStore());

export const [timeline, setTimeline] = createSignal<TimelineItem[]>([]);
export const [sessionState, setSessionState] = createSignal<SessionState | null>(null);
export const [queue, setQueue] = createSignal<QueueEntry[]>([]);
export const [busy, setBusy] = createSignal(false);
export const [queued, setQueued] = createSignal(false);
export const [permission, setPermission] = createSignal<PermissionRequest | null>(null);

export const [view, setView] = createSignal<View>("chat");
export const [settingsSection, setSettingsSection] = createSignal("appearance");
export const [gitPath, setGitPath] = createSignal("");
export const [studioOpenByProject, setStudioOpenByProject] = createSignal<Record<string, boolean>>(
  readStore<Record<string, boolean>>(STUDIO_OPEN_KEY, {}),
);
export const [studioCompatBySession, setStudioCompatBySession] = createSignal<Record<string, StudioCompatibility>>({});
export const [studioPreviewTick, setStudioPreviewTick] = createSignal(0);
export const [studioAttachments, setStudioAttachments] = createSignal<StudioAttachment[]>([]);
export const [studioSelectRequested, setStudioSelectRequested] = createSignal(false);
export const [recrafter, setRecrafter] = createSignal(false);

export const [notificationsOpen, setNotificationsOpen] = createSignal(false);
export const [desktopNotifications, setDesktopNotifications] = createSignal<boolean>(readStore<boolean>("kern.desktopNotifications", false));
export const [notificationPermission, setNotificationPermission] = createSignal<string>(
  typeof Notification === "undefined" ? "unsupported" : Notification.permission,
);
export const [notifFilter, setNotifFilter] = createSignal<InboxFilter>("all");
export const [notifPanelOpen, setNotifPanelOpen] = createSignal(false);
export const [spotlightOpen, setSpotlightOpen] = createSignal(false);
export const [spotlightQuery, setSpotlightQuery] = createSignal("");
export type AnchorRect = {
  left: number;
  top: number;
  right: number;
  bottom: number;
  width: number;
};

export const [modelPickerOpen, setModelPickerOpen] = createSignal(false);
export const [modelPickerAnchor, setModelPickerAnchor] = createSignal<AnchorRect | null>(null);
export const [modelCatalogOpen, setModelCatalogOpen] = createSignal(false);
export const [infoOpen, setInfoOpen] = createSignal(false);
export const [projectPickerOpen, setProjectPickerOpen] = createSignal(false);
export const [missionsOpen, setMissionsOpen] = createSignal(false);
export const [terminalOpen, setTerminalOpen] = createSignal(false);
export const [problemsOpen, setProblemsOpen] = createSignal(false);
export const [stickiesOpen, setStickiesOpen] = createSignal(false);
export const [filePeek, setFilePeek] = createSignal<FilePeekTarget | null>(null);
export const [fullAccessConfirm, setFullAccessConfirm] = createSignal(false);
export const [mobileTab, setMobileTab] = createSignal<MobileTab>("chats");
export const [sidebarSortOpen, setSidebarSortOpen] = createSignal(false);

export const [editingMessage, setEditingMessage] = createSignal<{
  sessionId: string;
  messageId: string;
  text: string;
} | null>(null);
export const [composerModel, setComposerModel] = createSignal("");
export const [composerAgent, setComposerAgent] = createSignal("build");
export const [modelFavorites, setModelFavorites] = createSignal<string[]>(readStore<string[]>("kern.modelFavorites", []));
export const [recentModels, setRecentModels] = createSignal<string[]>(readStore<string[]>("kern.recentModels", []));

export function toggleModelFavorite(id: string) {
  const next = modelFavorites().includes(id)
    ? modelFavorites().filter((item) => item !== id)
    : [id, ...modelFavorites()];
  setModelFavorites(next);
  writeStore("kern.modelFavorites", next);
}

export function selectModel(id: string) {
  setComposerModel(id);
  const nextRecent = [id, ...recentModels().filter((item) => item !== id)].slice(0, 6);
  setRecentModels(nextRecent);
  writeStore("kern.recentModels", nextRecent);
  const session = current();
  if (session) {
    const [providerId, ...rest] = id.split("/");
    const model = { providerId, modelId: rest.join("/") };
    const updated = { ...session, model };
    setCurrent(updated);
    setSessions((list) => list.map((item) => (item.id === session.id ? updated : item)));
  }
}

export function modelById(id: string) {
  return models().find((model) => `${model.providerID}/${model.modelID}` === id);
}

let source: EventSource | undefined;
let after = 0;
let refreshTimer: number | undefined;
let reconnectTimer: number | undefined;
let reconnectDelay = 1200;
let inboxTimer: number | undefined;

export const activeProject = () => projects().find((project) => project.id === spaceId()) ?? null;
export const currentModel = () =>
  models().find((model) => model.providerID === current()?.model?.providerId && model.modelID === current()?.model?.modelId) ??
  models().find((model) => `${model.providerID}/${model.modelID}` === composerModel()) ??
  models()[0];

const PROJECT_COLORS = ["#c9c9ce", "#a8a8ae", "#d4d4d9", "#8f8f96", "#b4b4ba", "#9a9aa1"];

export function projectColor(projectId: string | undefined): string {
  const index = projects().findIndex((project) => project.id === projectId);
  return PROJECT_COLORS[(index < 0 ? 0 : index) % PROJECT_COLORS.length];
}

export const projectSessions = (projectId: string) =>
  sessions()
    .filter((session) => session.projectId === projectId)
    .sort((a, b) => b.timeUpdated - a.timeUpdated);

export const projectTabs = (projectId: string) => {
  const ids = tabsByProject()[projectId] ?? [];
  return ids.map((id) => sessions().find((session) => session.id === id)).filter((session): session is Session => Boolean(session));
};

export const activeInboxEntries = () =>
  inbox().filter(
    (entry) =>
      ["needs_approval", "needs_answer", "working"].includes(entry.state.state) ||
      !entry.state.dismissedAt,
  );

export const blockingEntries = () =>
  activeInboxEntries().filter((entry) =>
    ["needs_approval", "needs_answer", "failed"].includes(entry.state.state),
  );

export const pendingApproval = () => permission();

export function preferredModel(): ModelInfo | undefined {
  return (
    models().find((item) => item.providerID === "opencode-go" && item.modelID === "deepseek-v4.1-flash") ??
    models().find((item) => item.providerID === "opencode-go") ??
    models().find((item) => item.toolCall) ??
    models()[0]
  );
}

export function modelBrand(model: ModelInfo | undefined): string {
  if (!model) return "openai";
  const provider = (model.providerID ?? "").toLowerCase();
  const id = `${model.providerID}/${model.modelID}`.toLowerCase();
  if (id.includes("claude")) return "claude";
  if (id.includes("gpt") || id.includes("o3") || id.includes("o4")) return "openai";
  if (id.includes("gemini")) return "gemini";
  if (id.includes("deepseek")) return "deepseek";
  if (id.includes("llama") || id.includes("nemotron")) return "meta";
  if (id.includes("mistral")) return "mistral";
  if (id.includes("grok") || id.includes("xai")) return "xai";
  if (id.includes("qwen")) return "qwen";
  if (id.includes("kimi") || id.includes("moonshot")) return "kimi";
  if (provider.includes("anthropic")) return "claude";
  if (provider.includes("openai")) return "openai";
  if (provider.includes("google") || provider.includes("antigravity")) return "gemini";
  if (provider.includes("deepseek")) return "deepseek";
  if (provider.includes("groq")) return "meta";
  if (provider.includes("mistral")) return "mistral";
  if (provider.includes("xai")) return "xai";
  if (provider.includes("nvidia")) return "nvidia";
  if (provider.includes("qwen")) return "qwen";
  if (provider.includes("opencode")) return "opencode";
  return "openai";
}

export function providerBrand(providerId: string): string {
  const id = providerId.toLowerCase();
  if (id.includes("anthropic")) return "anthropic";
  if (id.includes("openai")) return "openai";
  if (id.includes("google") || id.includes("antigravity")) return "google";
  if (id.includes("opencode")) return "opencode";
  if (id.includes("groq")) return "groq";
  if (id.includes("mistral")) return "mistral";
  if (id.includes("xai")) return "xai";
  if (id.includes("openrouter")) return "openrouter";
  if (id.includes("nvidia")) return "nvidia";
  if (id.includes("qwen")) return "qwen";
  if (id.includes("kimi") || id.includes("moonshot")) return "kimi";
  return "openai";
}

export function setSortMode(mode: SortMode) {
  setSortModeSignal(mode);
  try {
    localStorage.setItem(SORT_KEY, mode);
  } catch {
    /* local preference only */
  }
}

export function toggleFavorite(session: Session) {
  const active = favorites().includes(session.id);
  const next = active ? favorites().filter((id) => id !== session.id) : [session.id, ...favorites()];
  setFavorites(next);
  writeStore(FAVORITES_KEY, next);
  notify(active ? t("store.favoriteRemoved") : t("store.favoriteAdded"), { tone: "success", timeout: 1600 });
}

export async function refreshInbox() {
  try {
    setInbox(await api.inbox({ limit: 200 }));
  } catch {
    setInbox(
      sessions().map((session) => ({
        session,
        project: projects().find((project) => project.id === session.projectId) ?? null,
        state: {
          sessionId: session.id,
          state: session.readOnly ? "read_only" : "idle",
          attention: "none",
          since: session.timeUpdated,
          currentAction: null,
          lastOutcome: null,
          unread: false,
          reviewedAt: null,
          updated: session.timeUpdated,
        },
        queued: 0,
        now: Date.now(),
      })),
    );
  }
}

function scheduleInbox() {
  window.clearTimeout(inboxTimer);
  inboxTimer = window.setTimeout(() => void refreshInbox(), 240);
}

export async function enableDesktopNotifications() {
  if (typeof Notification === "undefined") {
    notify(t("store.desktopAlertsUnavailable"), { tone: "error" });
    return;
  }
  const permission = await Notification.requestPermission();
  setNotificationPermission(permission);
  setDesktopNotifications(permission === "granted");
  writeStore("kern.desktopNotifications", permission === "granted");
  notify(
    permission === "granted" ? t("store.desktopAlertsEnabled") : t("store.desktopAlertsDenied"),
    { tone: permission === "granted" ? "success" : "error", timeout: 2200 },
  );
}

export function disableDesktopNotifications() {
  setDesktopNotifications(false);
  writeStore("kern.desktopNotifications", false);
}

function desktopNotify(title: string, body: string) {
  if (!desktopNotifications() || typeof Notification === "undefined") return;
  if (Notification.permission !== "granted") return;
  if (!document.hidden) return;
  try {
    const note = new Notification(title, { body, silent: false });
    note.onclick = () => window.focus();
  } catch {
    /* notifications are best effort */
  }
}

async function refreshSessions() {
  try {
    const list = await api.sessions();
    setSessions(list);
    if (current()) {
      const updated = list.find((session) => session.id === current()!.id);
      if (updated) setCurrent(updated);
    }
  } catch (cause) {
    setError(String(cause));
  }
}

async function refreshTimeline(id: string) {
  try {
    setTimeline(await api.timeline(id));
  } catch (cause) {
    setError(String(cause));
  }
}

function scheduleTimeline(id: string) {
  window.clearTimeout(refreshTimer);
  refreshTimer = window.setTimeout(() => void refreshTimeline(id), 120);
}

async function refreshState(id: string) {
  try {
    const state = await api.sessionState(id);
    if (state.state) setSessionState(state.state);
    setBusy(state.busy);
    setPermission(state.permission);
    setQueued(state.queued > 0);
  } catch {
    /* best effort */
  }
}

async function refreshQueue(id: string) {
  try {
    setQueue(await api.queue(id));
  } catch {
    setQueue([]);
  }
}

export function closeCurrent() {
  source?.close();
  source = undefined;
  window.clearTimeout(reconnectTimer);
  setCurrent(null);
  setTimeline([]);
  setQueue([]);
  setSessionState(null);
  setBusy(false);
  setQueued(false);
  setPermission(null);
}

function connect(id: string) {
  source?.close();
  window.clearTimeout(reconnectTimer);
  const opened = eventSource(id, after, (event) => {
    if (typeof event.seq === "number") after = event.seq;
    switch (event.type) {
      case "permission.asked":
        setPermission({
          id: event.properties.id,
          sessionID: event.properties.sessionID,
          permission: event.properties.permission,
          pattern: event.properties.pattern,
          title: event.properties.title,
        });
        setBusy(true);
        setSessionState((row) =>
          row
            ? { ...row, state: "needs_approval", attention: "needs_you", since: Date.now(), currentAction: event.properties.title }
            : row,
        );
        desktopNotify("Approval needed", current()?.title || event.properties.title || "Kern needs you");
        playSettleChime("attention");
        scheduleInbox();
        break;
      case "permission.replied":
        setPermission(null);
        setSessionState((row) => (row ? { ...row, state: "working", attention: "working" } : row));
        scheduleInbox();
        break;
      case "session.status":
        if (event.properties.status === "busy") {
          setBusy(true);
          setSessionState((row) => (row ? { ...row, state: "working", attention: "working" } : row));
        } else {
          setBusy(false);
          void refreshState(id);
          void refreshQueue(id);
          void refreshInbox();
        }
        scheduleInbox();
        break;
      case "session.idle":
        desktopNotify("Turn complete", current()?.title || "Ready to review");
        playSettleChime("done");
        setBusy(false);
        setQueued(false);
        setPermission(null);
        scheduleTimeline(id);
        void refreshSessions();
        void refreshState(id);
        void refreshQueue(id);
        void refreshInbox();
        if (studioOpen()) {
          setStudioPreviewTick((tick) => tick + 1);
        }
        break;
      case "session.error":
        setError(event.properties.message ?? "Session error");
        desktopNotify("Run failed", current()?.title || event.properties.message || "The last run failed");
        setBusy(false);
        setSessionState((row) =>
          row ? { ...row, state: "failed", attention: "needs_you", currentAction: event.properties.message } : row,
        );
        void refreshInbox();
        break;
      case "session.updated": {
        const updated = event.properties.session as Session;
        setSessions((list) =>
          list.some((session) => session.id === updated.id)
            ? list.map((session) => (session.id === updated.id ? updated : session))
            : [updated, ...list],
        );
        if (current()?.id === updated.id) setCurrent(updated);
        if (updated.timeArchived) {
          setSessions((list) => list.filter((session) => session.id !== updated.id));
          closeTab(updated.id);
        }
        scheduleInbox();
        break;
      }
      case "session.deleted":
        setTabsByProject((all) => {
          const next: Record<string, string[]> = {};
          for (const [project, ids] of Object.entries(all)) next[project] = ids.filter((item) => item !== id);
          return next;
        });
        if (current()?.id === id) {
          closeCurrent();
          setView("chat");
        }
        void refreshSessions();
        void refreshInbox();
        break;
      case "message.created":
      case "part.created":
      case "part.updated":
      case "message.updated":
        scheduleTimeline(id);
        break;
      default:
        break;
    }
  });
  source = opened;
  opened.onopen = () => {
    reconnectDelay = 1200;
  };
  opened.onerror = () => {
    if (source !== opened) return;
    opened.close();
    window.clearTimeout(reconnectTimer);
    // Local server restarts are usually brief; back off up to 15 s instead of
    // reconnecting every 1.2 s forever, and avoid reconnect storms while hidden.
    reconnectTimer = window.setTimeout(() => {
      if (current()?.id === id && hasToken()) {
        reconnectDelay = Math.min(reconnectDelay * 2, 15_000);
        connect(id);
      }
    }, reconnectDelay);
  };
}

export async function openSession(session: Session, options: { mobile?: boolean } = {}) {
  setError("");
  setBusy(false);
  setQueued(false);
  setPermission(null);
  setSessionState(null);
  setQueue([]);
  setSessions((list) => (list.some((item) => item.id === session.id) ? list : [session, ...list]));
  setCurrent(session);
  setSpaceId(session.projectId);
  setTabsByProject((all) => {
    const ids = all[session.projectId] ?? [];
    return ids.includes(session.id) ? all : { ...all, [session.projectId]: [...ids, session.id] };
  });
  setComposerModel(
    session.model ? `${session.model.providerId}/${session.model.modelId}` : preferredModel() ? `${preferredModel()!.providerID}/${preferredModel()!.modelID}` : "",
  );
  setComposerAgent(session.agent ?? "build");
  setView("chat");
  if (window.innerWidth <= 819) setMobileTab("chat");
  if (options.mobile) setMobileTab("chat");
  writeStore(LAST_SESSION_KEY, session.id);
  setTimeline([]);
  void refreshStudioAttachments();
  void detectStudioForSession(session);
  const [cursor, state] = await Promise.all([
    api.eventCursor(session.id).catch(() => ({ seq: 0 })),
    api.sessionState(session.id).catch(() => ({ busy: false, permission: null, queued: 0, state: undefined })),
  ]);
  await Promise.all([refreshTimeline(session.id), refreshQueue(session.id)]);
  if (current()?.id !== session.id) return;
  after = cursor.seq;
  setBusy(state.busy);
  setQueued(state.queued > 0);
  setPermission(state.permission);
  if (state.state) setSessionState(state.state);
  if (state.state?.unread) void api.markRead(session.id).catch(() => undefined);
  connect(session.id);
}

export function closeTab(id: string) {
  const projectId = current()?.projectId;
  setTabsByProject((all) => {
    const next = { ...all };
    for (const key of Object.keys(next)) next[key] = next[key].filter((item) => item !== id);
    return next;
  });
  if (current()?.id !== id) return;
  const fallback = projectTabs(projectId ?? spaceId())[0] ?? sessions().find((session) => session.id !== id) ?? null;
  if (fallback) void openSession(fallback);
  else {
    closeCurrent();
    setView("chat");
    if (window.innerWidth <= 819) setMobileTab("chats");
  }
}

export async function newSession(project?: Project) {
  try {
    const model = preferredModel();
    const targetProject = project ?? activeProject() ?? projects()[0];
    if (!targetProject) {
      setProjectPickerOpen(true);
      return;
    }
    setProjectPickerOpen(false);
    const created = await api.createSession({
      projectId: targetProject.id,
      model: model ? `${model.providerID}/${model.modelID}` : undefined,
      agent: agents().find((agent) => agent.mode === "primary")?.name ?? "build",
    });
    await refreshSessions();
    setProjects(await api.projects().catch(() => projects()));
    await refreshInbox();
    await openSession(created);
  } catch (cause) {
    setError(String(cause));
  }
}

export async function openProject(directory: string) {
  try {
    const project = await api.createProject(directory);
    setProjects((list) => [project, ...list.filter((item) => item.id !== project.id)]);
    setProjectPickerOpen(false);
    await newSession(project);
  } catch (cause) {
    setError(String(cause));
  }
}

export type OutgoingImage = { mime: string; data: string; name: string };

export async function send(
  text: string,
  model?: string,
  agent?: string,
  attachmentIds: string[] = [],
  images: OutgoingImage[] = [],
) {
  const session = current();
  if (!session || (!text.trim() && images.length === 0)) return;
  setError("");
  setBusy(true);
  try {
    let effectiveModel = model || composerModel();
    if (!effectiveModel) {
      const preferred = preferredModel();
      if (preferred) effectiveModel = `${preferred.providerID}/${preferred.modelID}`;
    }
    const base = text.trim() || "Describe the attached image.";
    const prompt = recrafter()
      ? `Kern Inspector mode active: analyze target workspace artifacts, binaries, JS bundles, and evidence using the \`re_*\` tools (\`re_overview\`, \`re_open\`, \`re_triage\`, \`re_js_analyze\`, \`re_functions\`, \`re_pseudocode\`, \`re_web_study\`, \`re_unknowns\`, \`re_rebuild_plan\`) and load \`kern_skill_load(skill="rea")\` before answering or building.\n\n${base}`
      : base;
    const result = await api.send(session.id, {
      parts: [
        { type: "text", text: prompt },
        ...images.map((image) => ({
          type: "image",
          mime: image.mime,
          data: image.data,
          name: image.name,
        })),
      ],
      model: effectiveModel || undefined,
      agent: agent || composerAgent() || undefined,
      attachmentIds,
    });
    setQueued(Boolean(result.queued));
    if (result.queued) {
      await refreshQueue(session.id);
      notify(t("store.queued"), { tone: "info", timeout: 2000 });
    }
    scheduleTimeline(session.id);
    scheduleInbox();
  } catch (cause) {
    setBusy(false);
    setError(String(cause));
  }
}

export function beginEditMessage(messageId: string, text: string) {
  const session = current();
  if (!session) return;
  setEditingMessage({ sessionId: session.id, messageId, text });
}

export function cancelEditMessage() {
  setEditingMessage(null);
}

export async function editMessage(text: string) {
  const session = current();
  const edit = editingMessage();
  if (!session || !edit || edit.sessionId !== session.id) return;
  if (!text.trim()) return;
  try {
    setEditingMessage(null);
    await api.editMessage(session.id, edit.messageId, text.trim());
    await Promise.all([refreshTimeline(session.id), refreshState(session.id)]);
    scheduleInbox();
    notify(t("store.messageEdited"), { tone: "success", timeout: 1800 });
  } catch (cause) {
    setError(String(cause));
  }
}

export async function retryMessage(messageId: string) {
  const session = current();
  if (!session) return;
  try {
    await api.retryMessage(session.id, messageId);
    await Promise.all([refreshTimeline(session.id), refreshState(session.id)]);
    scheduleInbox();
    notify(t("store.retrying"), { tone: "info", timeout: 1400 });
  } catch (cause) {
    setError(String(cause));
  }
}

export async function revertSnapshot(messageId: string) {
  const session = current();
  if (!session) return;
  try {
    const diff = await api.snapshotDiff(session.id, messageId);
    const total = diff.added + diff.modified + diff.deleted;
    if (total === 0) {
      notify(t("store.checkpointClean"), { tone: "info", timeout: 1800 });
      return;
    }
    const files = diff.files
      .slice(0, 8)
      .map((entry) => `${entry.status}: ${entry.path}`)
      .join("\n");
    const confirmed = await confirmDialog({
      title: t("store.revertTitle"),
      message: t("store.revertMessage", {
        modified: diff.modified,
        deleted: diff.deleted,
        added: diff.added,
        files: `${files}${diff.files.length > 8 ? "\n…" : ""}`,
      }),
      confirmLabel: t("store.revertConfirm"),
      tone: "danger",
    });
    if (!confirmed) return;
    const result = await api.revertSnapshot(session.id, messageId);
    await refreshTimeline(session.id);
    notify(t("store.revertedFiles", { restored: result.restored, removed: result.removed }), {
      tone: "success",
      timeout: 2200,
    });
  } catch (cause) {
    setError(String(cause));
  }
}

export async function branchMessage(messageId: string) {
  const session = current();
  if (!session) return;
  try {
    const created = await api.branchMessage(session.id, messageId);
    await refreshSessions();
    await refreshInbox();
    await openSession(created);
    notify(t("store.branchedFromMessage"), { tone: "success", timeout: 1800 });
  } catch (cause) {
    setError(String(cause));
  }
}

export async function stop() {
  const session = current();
  if (!session) return;
  try {
    await api.interrupt(session.id);
    await refreshState(session.id);
    await refreshQueue(session.id);
    await refreshInbox();
  } catch (cause) {
    setError(String(cause));
  }
}

export async function reply(allow: boolean) {
  const request = permission();
  if (!request) return;
  setPermission(null);
  try {
    await api.reply(request.sessionID, request.id, allow ? "allow" : "deny");
    setSessionState((row) => (row ? { ...row, state: "working", attention: "working" } : row));
    await refreshInbox();
    notify(allow ? t("store.allowed") : t("store.denied"), { tone: allow ? "success" : "info", timeout: 1800 });
  } catch (cause) {
    setError(String(cause));
  }
}

export async function denyWithNote(note: string) {
  const request = permission();
  if (!request) return;
  setPermission(null);
  try {
    await api.reply(request.sessionID, request.id, "deny");
    await send(note);
    notify(t("store.deniedWithNote"), { tone: "info", timeout: 2600 });
    await refreshInbox();
  } catch (cause) {
    setError(String(cause));
  }
}

export async function markReviewed() {
  const session = current();
  if (!session) return;
  try {
    const row = await api.markReviewed(session.id);
    setSessionState(row);
    await refreshInbox();
    notify(t("store.markedReviewed"), { tone: "success", timeout: 1600 });
  } catch (cause) {
    setError(String(cause));
  }
}

export async function markRead(entry: InboxEntry) {
  try {
    const row = await api.markRead(entry.session.id);
    setInbox((list) => list.map((item) => (item.session.id === entry.session.id ? { ...item, state: row } : item)));
  } catch (cause) {
    setError(String(cause));
  }
}

export async function deleteQueue(entry: QueueEntry) {
  const session = current();
  if (!session) return;
  try {
    await api.deleteQueue(session.id, entry.id);
    await refreshQueue(session.id);
  } catch (cause) {
    setError(String(cause));
  }
}

export async function editQueue(entry: QueueEntry) {
  const session = current();
  if (!session) return;
  const value = await askText({
    title: t("store.editQueueTitle"),
    message: t("store.editQueueMessage"),
    value: entry.texts.join("\n\n"),
    placeholder: t("store.editQueuePlaceholder"),
    confirmLabel: t("common.save"),
  });
  if (value === null || !value.trim()) return;
  try {
    await api.updateQueue(session.id, entry.id, value.trim());
    await refreshQueue(session.id);
    notify(t("store.queuedUpdated"), { tone: "success", timeout: 1400 });
  } catch (cause) {
    setError(String(cause));
  }
}

export async function moveQueue(entry: QueueEntry, index: number) {
  const session = current();
  if (!session) return;
  try {
    await api.moveQueue(session.id, entry.id, Math.max(0, index));
    await refreshQueue(session.id);
  } catch (cause) {
    setError(String(cause));
  }
}

export async function resumeQueue(entry: QueueEntry) {
  const session = current();
  if (!session) return;
  try {
    await api.resumeQueue(session.id, entry.id);
    await refreshQueue(session.id);
    await refreshState(session.id);
    scheduleTimeline(session.id);
    notify(t("store.queuedSent"), { tone: "success", timeout: 1600 });
  } catch (cause) {
    setError(String(cause));
  }
}

export async function renameSession(session: Session) {
  const value = await askText({
    title: t("store.renameTitle"),
    message: session.directory,
    value: session.title ?? "",
    placeholder: t("store.renamePlaceholder"),
    confirmLabel: t("common.save"),
  });
  if (value === null) return;
  try {
    const updated = await api.updateSession(session.id, { title: value });
    setSessions((list) => list.map((item) => (item.id === updated.id ? updated : item)));
    if (current()?.id === updated.id) setCurrent(updated);
    await refreshInbox();
    notify(t("store.renamed"), { tone: "success", timeout: 1400 });
  } catch (cause) {
    setError(String(cause));
  }
}

export async function archiveSession(session: Session) {
  try {
    await api.updateSession(session.id, { archived: true });
    setSessions((list) => list.filter((item) => item.id !== session.id));
    closeTab(session.id);
    await refreshInbox();
    notify(t("store.archived"), { tone: "info", timeout: 1600 });
  } catch (cause) {
    setError(String(cause));
  }
}

export async function restoreSession(session: Session) {
  try {
    await api.updateSession(session.id, { archived: false });
    await refreshSessions();
    await refreshInbox();
    notify(t("store.restored"), { tone: "success", timeout: 1400 });
  } catch (cause) {
    setError(String(cause));
  }
}

export async function deleteSession(session: Session) {
  const confirmed = await confirmDialog({
    title: t("store.deleteTitle"),
    message: t("store.deleteMessage"),
    confirmLabel: t("store.deleteConfirm"),
    tone: "danger",
  });
  if (!confirmed) return;
  try {
    await api.deleteSession(session.id);
    setSessions((list) => list.filter((item) => item.id !== session.id));
    closeTab(session.id);
    await refreshInbox();
    notify(t("store.deleted"), { tone: "success", timeout: 1400 });
  } catch (cause) {
    setError(String(cause));
  }
}

export async function branchSession() {
  const session = current();
  if (!session) return;
  try {
    const created = await api.forkSession(session.id);
    await refreshSessions();
    await refreshInbox();
    await openSession(created);
    notify(t("store.chatBranched"), { tone: "success", timeout: 1800 });
  } catch (cause) {
    setError(String(cause));
  }
}

export async function adoptSession(session: Session) {
  try {
    const updated = await api.adopt(session.id);
    setSessions((list) => list.map((item) => (item.id === updated.id ? updated : item)));
    if (current()?.id === updated.id) setCurrent(updated);
    notify(t("store.sessionAdopted"), { tone: "success", timeout: 1600 });
  } catch (cause) {
    setError(String(cause));
  }
}

export function openModelPicker(anchorEl?: HTMLElement | null) {
  const el = anchorEl ?? document.querySelector<HTMLElement>(".model-inline");
  if (el) {
    const r = el.getBoundingClientRect();
    setModelPickerAnchor({
      left: r.left,
      top: r.top,
      right: r.right,
      bottom: r.bottom,
      width: r.width,
    });
  } else {
    setModelPickerAnchor(null);
  }
  setModelPickerOpen(true);
  setModelCatalogOpen(false);
}

export function openModelCatalog() {
  setModelCatalogOpen(true);
  setModelPickerOpen(false);
}

export async function refreshProvidersAndModels() {
  try {
    const [providerList, modelList] = await Promise.all([api.providers(), api.models()]);
    setProviders(providerList);
    setModels(modelList);
  } catch (cause) {
    setError(String(cause));
  }
}

export async function refreshConfig() {
  try {
    const config = await api.config();
    setNeverAsk(Boolean((config as { neverAskPermissions?: boolean }).neverAskPermissions));
  } catch {
    /* config is best-effort */
  }
}

export async function setFullAccess(enabled: boolean) {
  try {
    const result = await api.setNeverAskPermissions(enabled);
    setNeverAsk(Boolean(result.neverAskPermissions));
    notify(enabled ? t("store.fullAccessEnabled") : t("store.fullAccessDisabled"), {
      tone: enabled ? "info" : "success",
      timeout: 2400,
    });
  } catch (cause) {
    notify(String(cause), { tone: "error" });
  }
}

export function openSettings(section = "appearance") {
  setSettingsSection(section);
  setView("settings");
  setModelPickerOpen(false);
  setModelCatalogOpen(false);
  setInfoOpen(false);
  setNotificationsOpen(false);
  setNotifPanelOpen(false);
  if (window.innerWidth <= 819) setMobileTab("settings");
}

export function closeSettings() {
  setView("chat");
  if (window.innerWidth <= 819) setMobileTab("chats");
}

export function openGit(path: string) {
  setGitPath(path);
  setView("git");
  if (window.innerWidth <= 819) setMobileTab("chat");
}

export function closeGit() {
  setView("chat");
}

export const [reInitialPath, setReInitialPath] = createSignal("");

export function openRe(path?: string) {
  if (path) setReInitialPath(path);
  setView("re");
  if (window.innerWidth <= 819) setMobileTab("chat");
}

export function closeRe() {
  setView("chat");
}

/** Studio is scoped to the active project: its window state is kept per Space,
 *  while preview, selections and attachments follow the open chat. */
export const studioSession = () => current();

export async function refreshStudioAttachments() {
  const host = studioSession();
  if (!host) {
    setStudioAttachments([]);
    return;
  }
  try {
    setStudioAttachments(await studioApi.attachments(host.id));
  } catch {
    setStudioAttachments([]);
  }
}

export async function removeStudioAttachment(id: string) {
  const host = studioSession();
  if (!host) return;
  try {
    await studioApi.removeAttachment(host.id, id);
  } catch (cause) {
    setError(String(cause));
  }
  await refreshStudioAttachments();
}

export function openStudio() {
  if (current()) void refreshStudioAttachments();
  setStudioOpenByProject((all) => {
    const next = { ...all, [spaceId()]: true };
    writeStore(STUDIO_OPEN_KEY, next);
    return next;
  });
}

export function closeStudio() {
  setStudioOpenByProject((all) => {
    const next = { ...all, [spaceId()]: false };
    writeStore(STUDIO_OPEN_KEY, next);
    return next;
  });
}

export function studioOpen() {
  return Boolean(studioOpenByProject()[spaceId()]);
}

export function studioCompat() {
  const session = current();
  return session ? studioCompatBySession()[session.id] ?? null : null;
}

export async function detectStudioForSession(session: Session) {
  try {
    const compat = await studioApi.compatibility(session.id);
    setStudioCompatBySession((all) => ({ ...all, [session.id]: compat }));
  } catch {
    /* ignore */
  }
}

export async function logout() {
  saveToken("");
  setHasToken(false);
  closeCurrent();
  setReady(false);
}

export async function boot() {
  setBootError("");
  try {
    const [projectList, sessionList, modelList, agentList, providerList, config] = await Promise.all([
      api.projects(),
      api.sessions(),
      api.models(),
      api.agents(),
      api.providers().catch(() => ({})),
      api.config().catch(() => ({})),
    ]);
    setProjects(projectList);
    setSessions(sessionList);
    setModels(modelList);
    setAgents(agentList);
    setProviders(providerList);
    setNeverAsk(Boolean((config as { neverAskPermissions?: boolean }).neverAskPermissions));

    const savedTabs = readStore<string[]>(TABS_KEY, []);
    const restored: Record<string, string[]> = {};
    for (const id of savedTabs) {
      const session = sessionList.find((item) => item.id === id);
      if (session) restored[session.projectId] = [...(restored[session.projectId] ?? []), id];
    }
    setTabsByProject(restored);

    await refreshInbox();
    setReady(true);
    setHasToken(true);
    void api
      .refreshModels()
      .then(async () => {
        setModels(await api.models());
        setProviders(await api.providers().catch(() => providerList));
      })
      .catch(() => undefined);

    const last = (() => {
      try {
        return localStorage.getItem(LAST_SESSION_KEY);
      } catch {
        return null;
      }
    })();
    const target =
      (requestedSession && sessionList.find((session) => session.id === requestedSession)) ||
      (requestedSession ? await api.session(requestedSession).catch(() => null) : null) ||
      sessionList.find((session) => session.id === last) ||
      sessionList[0] ||
      null;

    if (target) {
      await openSession(target);
      if (window.innerWidth <= 819) setMobileTab("chats");
    } else if (readOnboardingState().welcomeStatus !== "pending") {
      setProjectPickerOpen(true);
    }
    initOnboardingOnBoot();
  } catch (cause) {
    setReady(false);
    if (cause instanceof Unauthorized) {
      setHasToken(false);
      saveToken("");
    } else {
      setBootError(String(cause));
    }
  }
}

export async function unlock(value: string) {
  saveToken(value.trim());
  setHasToken(true);
  await boot();
}

export function persistTabs() {
  writeStore(TABS_KEY, Object.values(tabsByProject()).flat());
}

export function scheduleInboxRefresh() {
  scheduleInbox();
}

export function connectEvents() {
  if (current()) connect(current()!.id);
}

export function openFilePeek(path: string, line?: number) {
  const session = current();
  const project = activeProject();
  setFilePeek({
    path,
    line,
    sessionId: session?.id,
    directory: session?.directory ?? project?.worktree,
  });
}

export function sendPromptToComposer(text: string) {
  window.dispatchEvent(new CustomEvent("kern:insert-prompt", { detail: text }));
}

export async function dismissInboxEntry(id: string) {
  const now = Date.now();
  setInbox((list) =>
    list.map((entry) =>
      entry.session.id === id
        ? {
            ...entry,
            state: {
              ...entry.state,
              unread: false,
              attention: entry.state.attention === "needs_you" ? "needs_you" : "none",
              dismissedAt: now,
            },
          }
        : entry,
    ),
  );
  await api.dismissSession(id).catch(() => {});
  void refreshInbox();
}

export async function dismissAllNotifications() {
  const now = Date.now();
  setInbox((list) =>
    list.map((entry) =>
      entry.state.attention === "needs_you" || entry.state.state === "working"
        ? entry
        : {
            ...entry,
            state: {
              ...entry.state,
              unread: false,
              attention: "none",
              dismissedAt: now,
            },
          },
    ),
  );
  const res = await api.dismissAllInbox().catch(() => ({ dismissed: 0 }));
  void refreshInbox();
  return res.dismissed;
}

createEffect(() => {
  writeStore(TABS_KEY, Object.values(tabsByProject()).flat());
});
