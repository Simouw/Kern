import { For, Match, Show, Suspense, Switch, createEffect, createMemo, createSignal, lazy, onCleanup } from "solid-js";
import type { InboxEntry, Session } from "../api";
import { api } from "../api";
import { basename } from "../lib";
import { notify } from "../toast";
import ChatStage from "./ChatStage";
import Missions from "./Missions";
import Problems from "./Problems";
import StickiesDrawer from "./StickiesDrawer";
const TerminalWindow = lazy(() => import("./TerminalWindow"));
import { GitShell, ReShell, SettingsView } from "./ShellViews";
import { ShellIcon, ShellSpinner } from "./shellIcons";
import { Icon } from "./icons";
import { createPresence, useCursorGlow } from "./effects";
import {
  activeInboxEntries,
  activeProject,
  blockingEntries,
  branchSession,
  closeGit,
  closeRe,
  closeSettings,
  closeStudio,
  current,
  dismissAllNotifications,
  dismissInboxEntry,
  favorites,
  inbox,
  lang,
  missionsOpen,
  openGit,
  openRe,
  openSession,
  openSettings,
  openStudio,
  problemsOpen,
  projectSessions,
  projects,
  refreshInbox,
  sendPromptToComposer,
  setInfoOpen,
  setMissionsOpen,
  setProblemsOpen,
  setProjectPickerOpen,
  setSpaceId,
  setSpotlightOpen,
  setStickiesOpen,
  setTerminalOpen,
  settingsSection,
  spaceId,
  stickiesOpen,
  studioCompat,
  studioOpen,
  terminalOpen,
  t,
  toggleFavorite,
  view,
} from "./store";

type DockTab = "inbox" | "stickies" | "missions" | "problems" | "terminal" | null;
const DOCK_WIDTH_KEY = "kern.dockWidth.v1";
const DEFAULT_DOCK_WIDTH = 420;

function stateLabel(state: string) {
  switch (state) {
    case "working":
      return t("state.working");
    case "needs_approval":
      return t("state.needsApproval");
    case "needs_answer":
      return t("state.needsAnswer");
    case "failed":
      return t("state.failed");
    case "done":
      return t("state.done");
    case "reviewed":
      return t("state.reviewed");
    case "read_only":
      return t("state.readOnly");
    case "idle":
      return t("state.idle");
    default:
      return state;
  }
}

function loadDockWidth(): number {
  try {
    const raw = Number(window.localStorage.getItem(DOCK_WIDTH_KEY));
    if (Number.isFinite(raw) && raw >= 300 && raw <= 780) return raw;
  } catch {
    // ignore storage errors
  }
  return DEFAULT_DOCK_WIDTH;
}

function relAge(since: number) {
  const delta = Math.max(0, Date.now() - since);
  const m = Math.floor(delta / 60_000);
  if (m < 1) return t("kern.justNow");
  if (m < 60) return lang() === "fr" ? `${m}min` : `${m}m`;
  const h = Math.floor(m / 60);
  if (h < 24) return `${h}h`;
  return lang() === "fr" ? `${Math.floor(h / 24)}j` : `${Math.floor(h / 24)}d`;
}

/**
 * Kern desktop workbench shell:
 * App Rail -> Collapsible Navigator -> Rounded Workbench Panel (with Kern Studio Split) ->
 * Docked Right Widgets Bar (Inbox, Stickies, Missions, Problems, Terminal).
 */
export default function KernShell() {
  const [navCollapsed, setNavCollapsed] = createSignal(false);
  const [dockTab, setDockTab] = createSignal<DockTab>("inbox");
  const [dockWidth, setDockWidth] = createSignal<number>(loadDockWidth());
  const [resizingDock, setResizingDock] = createSignal(false);
  const [inboxMode, setInboxMode] = createSignal<"needs" | "all">("all");
  const [showAllSpaces, setShowAllSpaces] = createSignal(false);
  const [sectionsOpen, setSectionsOpen] = createSignal({ spaces: true, pinned: true, threads: true });
  let ctaBtn: HTMLButtonElement | undefined;
  let stopDragCleanup: (() => void) | null = null;

  useCursorGlow(() => ctaBtn);
  const dockPresence = createPresence(dockTab, 210);

  onCleanup(() => {
    stopDragCleanup?.();
    document.body.classList.remove("resizing-dock");
  });

  // Sync Spotlight and keyboard triggers into the right side dock.
  createEffect(() => {
    if (stickiesOpen()) {
      setDockTab("stickies");
      setStickiesOpen(false);
    }
  });
  createEffect(() => {
    if (missionsOpen()) {
      setDockTab("missions");
      setMissionsOpen(false);
    }
  });
  createEffect(() => {
    if (problemsOpen()) {
      setDockTab("problems");
      setProblemsOpen(false);
    }
  });
  createEffect(() => {
    if (terminalOpen()) {
      setDockTab("terminal");
      setTerminalOpen(false);
    }
  });

  function toggleSection(key: "spaces" | "pinned" | "threads") {
    setSectionsOpen((prev) => ({ ...prev, [key]: !prev[key] }));
  }

  function resetDockWidth() {
    setDockWidth(DEFAULT_DOCK_WIDTH);
    try {
      window.localStorage.setItem(DOCK_WIDTH_KEY, String(DEFAULT_DOCK_WIDTH));
    } catch {
      // ignore
    }
  }

  function startDockResize(event: MouseEvent) {
    event.preventDefault();
    const startX = event.clientX;
    const startW = dockWidth();
    setResizingDock(true);
    document.body.classList.add("resizing-dock");

    const onMove = (ev: MouseEvent) => {
      const maxAllowed = Math.max(360, Math.min(760, window.innerWidth - 460));
      const next = Math.round(Math.max(300, Math.min(maxAllowed, startW + (startX - ev.clientX))));
      setDockWidth(next);
    };

    const stop = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", stop);
      setResizingDock(false);
      document.body.classList.remove("resizing-dock");
      stopDragCleanup = null;
      try {
        window.localStorage.setItem(DOCK_WIDTH_KEY, String(dockWidth()));
      } catch {
        // ignore
      }
    };

    stopDragCleanup = stop;
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", stop);
  }

  const space = () => activeProject() ?? projects()[0] ?? null;
  const spaceTitle = () =>
    space()?.name ?? (space()?.worktree ? basename(space()!.worktree) : t("kern.workspace"));
  const spaceInitial = () => spaceTitle().slice(0, 1).toUpperCase() || "K";

  const spaceSessions = createMemo(() =>
    [...projectSessions(spaceId())].sort((a, b) => b.timeUpdated - a.timeUpdated),
  );
  const pinnedSessions = createMemo(() =>
    spaceSessions().filter((s) => favorites().includes(s.id)),
  );
  const recentSessions = createMemo(() =>
    spaceSessions().filter((s) => !favorites().includes(s.id)),
  );

  const inboxMap = createMemo(() => {
    const map = new Map<string, InboxEntry>();
    for (const item of inbox()) map.set(item.session.id, item);
    return map;
  });

  const visibleInbox = createMemo(() => {
    if (inboxMode() === "needs") return blockingEntries();
    return activeInboxEntries();
  });

  const dismissableInboxCount = createMemo(
    () =>
      activeInboxEntries().filter(
        (entry) => !["needs_approval", "needs_answer", "working"].includes(entry.state.state),
      ).length,
  );

  function toggleDock(tab: Exclude<DockTab, null>) {
    setDockTab((cur) => (cur === tab ? null : tab));
  }

  async function replyPending(entry: InboxEntry, replyChoice: "allow" | "deny") {
    if (!entry.pending) return;
    try {
      await api.reply(entry.session.id, entry.pending.id, replyChoice);
      await refreshInbox();
    } catch (cause) {
      notify(String(cause), { tone: "error" });
    }
  }

  function triggerThreadContextMenu(event: MouseEvent, session: Session) {
    event.stopPropagation();
    const wrap = (event.currentTarget as HTMLElement).closest<HTMLElement>("[data-ctx-thread]") ?? (event.currentTarget as HTMLElement);
    const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
    wrap.dispatchEvent(
      new MouseEvent("contextmenu", {
        bubbles: true,
        cancelable: true,
        clientX: Math.round(rect.right),
        clientY: Math.round(rect.bottom + 4),
      }),
    );
  }

  function renderThreadStatus(session: Session) {
    const entry = inboxMap().get(session.id);
    const st = entry?.state.state;
    if (st === "working") return <ShellSpinner size="small" />;
    if (st === "needs_approval" || st === "needs_answer") {
      return <span class="shell-nav-badge">{t("kern.action")}</span>;
    }
    if (st === "done") {
      return <span style={{ color: "var(--text-tertiary)" }}><ShellIcon name="todoCheck" size={14} /></span>;
    }
    return <ShellIcon name="thread" size={13} />;
  }

  function settingsSectionLabel() {
    switch (settingsSection()) {
      case "spaces":
        return t("kern.spaces");
      case "permissions":
        return t("settings.permissions");
      case "shortcuts":
        return t("settings.helpNav");
      case "mcp":
        return "MCP";
      case "plugins":
        return t("settings.pluginsNav");
      case "providers":
        return t("settings.providers");
      case "connection":
        return t("settings.connection");
      case "usage":
        return t("settings.usageNav");
      default:
        return t("settings.appearance");
    }
  }

  function surfaceLabel() {
    const cur = view();
    if (cur === "settings") return t("kern.settings");
    if (cur === "git") return t("kern.git");
    if (cur === "re") return t("kern.reShort");
    return current()?.title || t("kern.chats");
  }

  return (
    <div class="shell-workbench" style={{ "--space-accent": "var(--accent)" }}>
      {/* Col 1: Left App Rail */}
      <nav class="shell-app-rail" aria-label={t("kern.shellApps")}>
        <button
          type="button"
          class="shell-ws-badge"
          title={`${spaceTitle()} · ${t("kern.switchSpace")}`}
          aria-label={`${spaceTitle()} · ${t("kern.switchSpace")}`}
          onClick={() => setProjectPickerOpen(true)}
        >
          {spaceInitial()}
        </button>

        <div class="shell-rail-group" data-tour="rail-surfaces">
          <button
            type="button"
            class="shell-app-item"
            classList={{ selected: view() === "chat" && !studioOpen() }}
            title={t("kern.threads")}
            aria-label={t("kern.threads")}
            aria-pressed={view() === "chat" && !studioOpen()}
            onClick={() => {
              closeSettings();
              closeGit();
              closeRe();
            }}
          >
            <ShellIcon name="thread" size={17} />
          </button>

          <button
            type="button"
            data-tour="rail-studio"
            class="shell-app-item"
            classList={{ selected: studioOpen() && view() === "chat" }}
            title={
              studioCompat()?.compatible
                ? t("kern.studioReady", { list: studioCompat()!.frameworks.join(", ") || t("kern.ready") })
                : t("kern.studioLabel")
            }
            aria-label={t("kern.studioLabel")}
            aria-pressed={studioOpen() && view() === "chat"}
            onClick={() => {
              closeSettings();
              closeGit();
              closeRe();
              if (studioOpen()) closeStudio();
              else openStudio();
            }}
          >
            <ShellIcon name="studio" size={17} />
          </button>

          <button
            type="button"
            data-tour="rail-git"
            class="shell-app-item"
            classList={{ selected: view() === "git" }}
            title={t("kern.git")}
            aria-label={t("kern.git")}
            aria-pressed={view() === "git"}
            onClick={() => {
              const dir = current()?.directory ?? space()?.worktree;
              if (dir) openGit(dir);
            }}
          >
            <ShellIcon name="git" size={17} />
          </button>

          <button
            type="button"
            data-tour="rail-re"
            class="shell-app-item"
            classList={{ selected: view() === "re" }}
            title={t("kern.reShort")}
            aria-label={t("kern.reShort")}
            aria-pressed={view() === "re"}
            onClick={() => {
              closeSettings();
              closeGit();
              openRe();
            }}
          >
            <ShellIcon name="re" size={17} />
          </button>
        </div>

        <div class="shell-rail-sep" />

        <div class="shell-rail-group" data-tour="rail-dock">
          <button
            type="button"
            class="shell-app-item"
            classList={{ selected: dockTab() === "inbox" }}
            title={t("kern.inbox")}
            aria-label={
              blockingEntries().length > 0
                ? t("kern.notificationsBadge", { count: blockingEntries().length })
                : t("kern.inbox")
            }
            aria-pressed={dockTab() === "inbox"}
            onClick={() => toggleDock("inbox")}
          >
            <ShellIcon name="inbox" size={18} />
            <Show when={blockingEntries().length > 0}>
              <span class="shell-marker-count">{blockingEntries().length}</span>
            </Show>
          </button>

          <button
            type="button"
            class="shell-app-item"
            classList={{ selected: dockTab() === "stickies" }}
            title={t("kern.stickiesScratchpad")}
            aria-label={t("kern.stickiesScratchpad")}
            aria-pressed={dockTab() === "stickies"}
            onClick={() => toggleDock("stickies")}
          >
            <ShellIcon name="scribble" size={16} />
          </button>

          <button
            type="button"
            class="shell-app-item"
            classList={{ selected: dockTab() === "missions" }}
            title={t("kern.missions")}
            aria-label={t("kern.missions")}
            aria-pressed={dockTab() === "missions"}
            onClick={() => toggleDock("missions")}
          >
            <ShellIcon name="missions" size={17} />
          </button>

          <button
            type="button"
            class="shell-app-item"
            classList={{ selected: dockTab() === "problems" }}
            title={t("kern.problems")}
            aria-label={t("kern.problems")}
            aria-pressed={dockTab() === "problems"}
            onClick={() => toggleDock("problems")}
          >
            <ShellIcon name="problems" size={16} />
          </button>

          <button
            type="button"
            class="shell-app-item"
            classList={{ selected: dockTab() === "terminal" }}
            title={t("kern.terminal")}
            aria-label={t("kern.terminal")}
            aria-pressed={dockTab() === "terminal"}
            onClick={() => toggleDock("terminal")}
          >
            <ShellIcon name="terminal" size={17} />
          </button>
        </div>

        <div class="rail-spacer" />

        <button
          type="button"
          data-tour="rail-settings"
          class="shell-app-item"
          classList={{ selected: view() === "settings" }}
          title={t("kern.settingsTooltip")}
          aria-label={t("kern.settings")}
          aria-pressed={view() === "settings"}
          onClick={() => {
            if (view() === "settings") closeSettings();
            else openSettings("appearance");
          }}
        >
          <ShellIcon name="settings" size={18} />
        </button>
      </nav>

      {/* Col 2: Kern Navigator */}
      <aside class="shell-navigator" data-tour="navigator" classList={{ collapsed: navCollapsed() }} aria-label={t("kern.sidebar")} aria-hidden={navCollapsed()}>
          <div class="shell-nav-head">
            <div class="shell-nav-title">
              <b>{spaceTitle()}</b>
              <span>{space()?.worktree ?? t("kern.selectWorkspace")}</span>
            </div>
            <button
              type="button"
              class="icon-btn"
              title={t("kern.switchSpace")}
              aria-label={t("kern.switchSpace")}
              onClick={() => setProjectPickerOpen(true)}
            >
              <ShellIcon name="folder" size={15} />
            </button>
          </div>

          <div class="shell-nav-actions">
            <button
              type="button"
              data-tour="search-trigger"
              class="shell-nav-search"
              aria-label={t("kern.searchSessions")}
              onClick={() => setSpotlightOpen(true)}
            >
              <ShellIcon name="search" size={13} />
              <span class="shell-nav-search-label">{t("kern.search")}</span>
            </button>
            <button
              ref={ctaBtn}
              type="button"
              data-tour="new-chat"
              class="shell-site-cta"
              onClick={() => setProjectPickerOpen(true)}
              title={t("kern.newThreadTitle")}
              aria-label={t("kern.newChat")}
            >
              <ShellIcon name="add" size={12} />
              <span>{t("kern.new")}</span>
              <ShellIcon name="arrowRightCta" size={12} />
            </button>
          </div>

          <div class="shell-nav-scroll">
            <button
              type="button"
              class="shell-nav-section shell-nav-section-btn"
              aria-expanded={sectionsOpen().spaces}
              onClick={() => toggleSection("spaces")}
            >
              <span class="shell-nav-section-label">
                <ShellIcon name="chevronRight" size={11} />
                <span>{t("kern.spaces")}</span>
              </span>
              <span>{projects().length}</span>
            </button>
            <div class="rc-collapse" data-open={sectionsOpen().spaces ? "true" : "false"}>
              <div class="rc-collapse-inner">
                <For each={showAllSpaces() ? projects() : projects().slice(0, 6)}>
                  {(project) => (
                    <button
                      type="button"
                      class="shell-nav-row"
                      classList={{ active: project.id === space()?.id }}
                      data-ctx-space={project.id}
                      onClick={() => {
                        setSpaceId(project.id);
                        const first = projectSessions(project.id)[0];
                        if (first) void openSession(first);
                      }}
                    >
                      <ShellIcon name="folder" size={14} />
                      <span class="shell-nav-row-title">
                        {project.name ?? basename(project.worktree)}
                      </span>
                    </button>
                  )}
                </For>
                <Show when={projects().length > 6}>
                  <button
                    type="button"
                    class="shell-nav-more-btn"
                    onClick={() => setShowAllSpaces((prev) => !prev)}
                  >
                    {showAllSpaces()
                      ? t("kern.showLessSpaces")
                      : t("kern.showAllSpaces", { count: projects().length })}
                  </button>
                </Show>
              </div>
            </div>

            <Show when={pinnedSessions().length > 0}>
              <button
                type="button"
                class="shell-nav-section shell-nav-section-btn"
                aria-expanded={sectionsOpen().pinned}
                onClick={() => toggleSection("pinned")}
              >
                <span class="shell-nav-section-label">
                  <ShellIcon name="chevronRight" size={11} />
                  <span>{t("kern.pinned")}</span>
                </span>
                <span>{pinnedSessions().length}</span>
              </button>
              <div class="rc-collapse" data-open={sectionsOpen().pinned ? "true" : "false"}>
                <div class="rc-collapse-inner">
                  <For each={pinnedSessions()}>
                    {(session) => (
                      <div class="shell-nav-row-wrap" data-ctx-thread={session.id}>
                        <button
                          type="button"
                          class="shell-nav-row"
                          classList={{ active: current()?.id === session.id }}
                          onClick={() => void openSession(session)}
                        >
                          {renderThreadStatus(session)}
                          <span class="shell-nav-row-title">{session.title || t("kern.untitledThread")}</span>
                        </button>
                        <button
                          type="button"
                          class="shell-nav-row-menu"
                          aria-label={t("kern.threadMenu")}
                          title={t("kern.threadMenu")}
                          onClick={(e) => triggerThreadContextMenu(e, session)}
                        >
                          <Icon name="more" size={13} />
                        </button>
                      </div>
                    )}
                  </For>
                </div>
              </div>
            </Show>

            <button
              type="button"
              class="shell-nav-section shell-nav-section-btn"
              aria-expanded={sectionsOpen().threads}
              onClick={() => toggleSection("threads")}
            >
              <span class="shell-nav-section-label">
                <ShellIcon name="chevronRight" size={11} />
                <span>{t("kern.threads")}</span>
              </span>
              <span>{recentSessions().length}</span>
            </button>
            <div class="rc-collapse" data-open={sectionsOpen().threads ? "true" : "false"}>
              <div class="rc-collapse-inner">
                <For each={recentSessions()}>
                  {(session) => (
                    <div class="shell-nav-row-wrap" data-ctx-thread={session.id}>
                      <button
                        type="button"
                        class="shell-nav-row"
                        classList={{ active: current()?.id === session.id }}
                        onClick={() => void openSession(session)}
                      >
                        {renderThreadStatus(session)}
                        <span class="shell-nav-row-title">{session.title || t("kern.untitledThread")}</span>
                        <span class="shell-nav-row-age">{relAge(session.timeUpdated)}</span>
                      </button>
                      <button
                        type="button"
                        class="shell-nav-row-menu"
                        aria-label={t("kern.threadMenu")}
                        title={t("kern.threadMenu")}
                        onClick={(e) => triggerThreadContextMenu(e, session)}
                      >
                        <Icon name="more" size={13} />
                      </button>
                    </div>
                  )}
                </For>
              </div>
            </div>
          </div>

          <div class="shell-nav-foot">
            <span>{spaceSessions().length === 1 ? t("kern.threadOne") : t("kern.threadCount", { count: spaceSessions().length })}</span>
            <button
              type="button"
              class="btn ghost tiny"
              onClick={() => openSettings("spaces")}
              title={t("kern.configureSpace")}
            >
              {t("kern.spaceSettings")}
            </button>
          </div>
        </aside>

      {/* Col 3: Main Kern Panel */}
      <main class="shell-main-panel">
        <header class="shell-workbench-bar">
          <button
            type="button"
            class="icon-btn"
            title={navCollapsed() ? t("kern.showNavigator") : t("kern.collapseNavigator")}
            aria-label={navCollapsed() ? t("kern.showNavigator") : t("kern.collapseNavigator")}
            aria-expanded={!navCollapsed()}
            onClick={() => setNavCollapsed((v) => !v)}
          >
            <ShellIcon name={navCollapsed() ? "chevronRight" : "topmenu"} size={15} />
          </button>

          <div class="shell-breadcrumbs">
            <Show
              when={view() === "settings"}
              fallback={
                <>
                  <button
                    type="button"
                    class="shell-breadcrumb-btn space-tag"
                    onClick={() => {
                      closeSettings();
                      closeGit();
                      closeRe();
                    }}
                  >
                    {spaceTitle()}
                  </button>
                  <span class="sep" aria-hidden="true">/</span>
                  <span class="thread-tag">{surfaceLabel()}</span>
                  <Show when={view() === "chat" && current()}>
                    <button
                      type="button"
                      class="icon-btn"
                      title={favorites().includes(current()!.id) ? t("kern.unpinThread") : t("kern.pin")}
                      aria-label={favorites().includes(current()!.id) ? t("kern.unpinThread") : t("kern.pin")}
                      aria-pressed={favorites().includes(current()!.id)}
                      onClick={() => toggleFavorite(current()!)}
                    >
                      <ShellIcon name="todoCheck" size={13} />
                    </button>
                  </Show>
                </>
              }
            >
              <span class="space-tag">{t("kern.settings")}</span>
              <span class="sep" aria-hidden="true">/</span>
              <span class="thread-tag">{settingsSectionLabel()}</span>
            </Show>
          </div>

          <div class="shell-bar-spacer" />

          <div class="shell-bar-actions">
            <Show when={view() === "chat" && current()}>
              <button
                type="button"
                class="icon-btn"
                title={t("kern.branchChat")}
                aria-label={t("kern.branchChat")}
                onClick={() => void branchSession()}
              >
                <Icon name="git-branch" size={14} />
              </button>
              <button
                type="button"
                class="icon-btn"
                title={t("kern.info")}
                aria-label={t("kern.info")}
                onClick={() => setInfoOpen(true)}
              >
                <Icon name="info" size={14} />
              </button>
            </Show>

            <Show when={view() === "chat"}>
              <button
                type="button"
                class="shell-shell-switch-pill"
                classList={{ active: studioOpen(), ready: Boolean(studioCompat()?.compatible) }}
                onClick={() => (studioOpen() ? closeStudio() : openStudio())}
                aria-pressed={studioOpen()}
                title={t("kern.toggleSplit")}
              >
                <ShellIcon name="studio" size={13} />
                <span>{studioOpen() ? t("kern.splitOn") : t("kern.openStudioShort")}</span>
              </button>
            </Show>

            <button
              type="button"
              class="icon-btn shell-bar-inbox-btn"
              classList={{ active: dockTab() === "inbox", attention: blockingEntries().length > 0 }}
              title={t("kern.inbox")}
              aria-label={
                blockingEntries().length > 0
                  ? t("kern.notificationsBadge", { count: blockingEntries().length })
                  : t("kern.inbox")
              }
              aria-pressed={dockTab() === "inbox"}
              onClick={() => toggleDock("inbox")}
            >
              <ShellIcon name="inbox" size={15} />
              <Show when={blockingEntries().length > 0}>
                <span class="shell-bar-badge">{blockingEntries().length}</span>
              </Show>
            </button>
          </div>
        </header>

        <div class="shell-main-body">
          <Show when={view()} keyed>
            {(curView) => (
              <div class="shell-view-stage">
                <Switch fallback={<ChatStage />}>
                  <Match when={curView === "settings"}>
                    <SettingsView />
                  </Match>
                  <Match when={curView === "git"}>
                    <GitShell />
                  </Match>
                  <Match when={curView === "re"}>
                    <ReShell />
                  </Match>
                </Switch>
              </div>
            )}
          </Show>
        </div>
      </main>

      {/* Col 4: Resizable Kern Docked Widgets Sidebar (Inbox / Stickies / Missions / Problems / Terminal) */}
      <Show when={dockPresence.mounted() && dockPresence.value()}>
        {(activeTab) => (
          <div
            class="shell-dock-slot"
            classList={{ resizing: resizingDock() }}
            data-state={dockPresence.phase()}
            style={{ "--dock-w": `${dockWidth()}px` }}
          >
            <div
              class="shell-dock-resizer"
              role="separator"
              aria-orientation="vertical"
              aria-label={t("kern.resizePanel")}
              title={t("kern.resizeHint")}
              onMouseDown={startDockResize}
              onDblClick={resetDockWidth}
            >
              <span class="shell-dock-resizer-pill" />
            </div>
            <aside class="shell-dock-expanded" aria-label={t("kern.sidePanel")}>
              <div class="shell-dock-head">
                <ShellIcon
                  name={
                    activeTab() === "inbox"
                      ? "inbox"
                      : activeTab() === "stickies"
                        ? "scribble"
                        : activeTab() === "missions"
                          ? "missions"
                          : activeTab() === "problems"
                            ? "problems"
                            : "terminal"
                  }
                  size={15}
                />
                <b>
                  {activeTab() === "inbox"
                    ? t("kern.inbox")
                    : activeTab() === "stickies"
                      ? t("kern.scratchpadLabel")
                      : activeTab() === "missions"
                        ? t("kern.missions")
                        : activeTab() === "problems"
                          ? t("kern.problems")
                          : t("kern.terminal")}
                </b>
                <Show when={activeTab() === "inbox" && dismissableInboxCount() > 0}>
                  <button
                    type="button"
                    class="btn ghost tiny"
                    style={{ "margin-left": "auto" }}
                    onClick={() => void dismissAllNotifications()}
                  >
                    {t("kern.clearInfo", { count: dismissableInboxCount() })}
                  </button>
                </Show>
                <button
                  type="button"
                  class="icon-btn"
                  style={
                    activeTab() === "inbox" && dismissableInboxCount() > 0
                      ? undefined
                      : { "margin-left": "auto" }
                  }
                  onClick={() => setDockTab(null)}
                  aria-label={t("kern.collapsePanel")}
                >
                  <ShellIcon name="close" size={14} />
                </button>
              </div>

              <div class="shell-dock-body">
                <Show when={activeTab()} keyed>
                  {(tab) => (
                    <div class="shell-dock-pane">
                      <Switch>
                        <Match when={tab === "inbox"}>
                          <div class="shell-dock-inbox-filters">
                            <button
                              type="button"
                              class="shell-dock-filter"
                              classList={{ active: inboxMode() === "all" }}
                              onClick={() => setInboxMode("all")}
                            >
                              {t("kern.allCount", { count: activeInboxEntries().length })}
                            </button>
                            <button
                              type="button"
                              class="shell-dock-filter"
                              classList={{ active: inboxMode() === "needs" }}
                              onClick={() => setInboxMode("needs")}
                            >
                              {t("kern.needsYouCount", { count: blockingEntries().length })}
                            </button>
                          </div>
                          <Show
                            when={visibleInbox().length > 0}
                            fallback={<p class="notification-empty">{t("kern.inboxClear")}</p>}
                          >
                            <For each={visibleInbox()}>
                              {(entry) => (
                                <div
                                  class="shell-dock-inbox-row"
                                  data-ctx-thread={entry.session.id}
                                  onClick={() => void openSession(entry.session)}
                                >
                                  <div class="shell-dock-inbox-top">
                                    <Show
                                      when={entry.state.state === "working"}
                                      fallback={
                                        <span
                                          style={{
                                            color:
                                              entry.state.state === "needs_approval"
                                                ? "var(--state-attention)"
                                                : entry.state.state === "failed"
                                                  ? "var(--state-danger)"
                                                  : "var(--state-success)",
                                          }}
                                        >
                                          <ShellIcon
                                            name={entry.state.state === "done" ? "todoCheck" : "notifications"}
                                            size={13}
                                          />
                                        </span>
                                      }
                                    >
                                      <ShellSpinner size="small" />
                                    </Show>
                                    <span class="shell-dock-inbox-title">
                                      {entry.session.title || t("kern.untitledThread")}
                                    </span>
                                    <span class="shell-dock-inbox-meta">
                                      {relAge(entry.state.since || entry.session.timeUpdated)}
                                    </span>
                                  </div>
                                  <div class="shell-dock-inbox-sub">
                                    {entry.project?.name || basename(entry.session.directory)} ·{" "}
                                    {entry.state.currentAction || entry.state.lastOutcome || stateLabel(entry.state.state)}
                                  </div>
                                  <div class="shell-dock-inbox-actions" onClick={(e) => e.stopPropagation()}>
                                    <Show when={entry.pending}>
                                      <button
                                        class="btn primary tiny"
                                        onClick={() => void replyPending(entry, "allow")}
                                      >
                                        {t("kern.allow")}
                                      </button>
                                      <button
                                        class="btn tiny"
                                        onClick={() => void replyPending(entry, "deny")}
                                      >
                                        {t("kern.deny")}
                                      </button>
                                    </Show>
                                    <Show when={!entry.pending && entry.state.state !== "working"}>
                                      <button
                                        class="btn ghost tiny"
                                        onClick={() => void dismissInboxEntry(entry.session.id)}
                                      >
                                        {t("kern.dismiss")}
                                      </button>
                                    </Show>
                                  </div>
                                </div>
                              )}
                            </For>
                          </Show>
                        </Match>

                        <Match when={tab === "stickies"}>
                          <StickiesDrawer
                            open
                            onClose={() => setDockTab(null)}
                            onSendPrompt={(text) => sendPromptToComposer(text)}
                          />
                        </Match>

                        <Match when={tab === "missions"}>
                          <Missions />
                        </Match>

                        <Match when={tab === "problems"}>
                          <Show when={current()} fallback={<p class="notification-empty">{t("kern.openChatFirst")}</p>}>
                            <Problems />
                          </Show>
                        </Match>

                        <Match when={tab === "terminal"}>
                          <Show when={current()} fallback={<p class="notification-empty">{t("kern.openChatFirst")}</p>}>
                            {(session) => (
                              <Suspense fallback={<div class="terminal-shell" aria-busy="true" />}>
                                <TerminalWindow session={session()} />
                              </Suspense>
                            )}
                          </Show>
                        </Match>
                      </Switch>
                    </div>
                  )}
                </Show>
              </div>
            </aside>
          </div>
        )}
      </Show>
    </div>
  );
}
