import { For, Match, Show, Switch, createEffect, createMemo, createSignal, onCleanup } from "solid-js";
import type { InboxEntry, Session } from "../api";
import { api } from "../api";
import { basename } from "../lib";
import { notify } from "../toast";
import ChatStage from "./ChatStage";
import Missions from "./Missions";
import Problems from "./Problems";
import StickiesDrawer from "./StickiesDrawer";
import TerminalWindow from "./TerminalWindow";
import { GitShell, ReShell, SettingsView } from "./ShellViews";
import { HulyIcon, HulySquareSpinner } from "./hulyIcons";
import { createPresence, useCursorGlow } from "./effects";
import {
  activeInboxEntries,
  activeProject,
  blockingEntries,
  closeGit,
  closeRe,
  closeSettings,
  closeStudio,
  current,
  dismissAllNotifications,
  dismissInboxEntry,
  favorites,
  inbox,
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
  setMissionsOpen,
  setProblemsOpen,
  setProjectPickerOpen,
  setSpaceId,
  setSpotlightOpen,
  setStickiesOpen,
  setTerminalOpen,
  spaceId,
  stickiesOpen,
  studioCompat,
  studioOpen,
  terminalOpen,
  toggleFavorite,
  view,
} from "./store";

type DockTab = "inbox" | "stickies" | "missions" | "problems" | "terminal" | null;
const DOCK_WIDTH_KEY = "kern.huly.dockWidth.v1";
const DEFAULT_DOCK_WIDTH = 420;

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
  if (m < 1) return "now";
  if (m < 60) return `${m}m`;
  const h = Math.floor(m / 60);
  if (h < 24) return `${h}h`;
  return `${Math.floor(h / 24)}d`;
}

/**
 * Full 100% Huly-styled Workbench shell sharing all Kern Rust features cleanly:
 * App Rail -> Collapsible Navigator -> Rounded Workbench Panel (with Onlook Studio Split) ->
 * Docked Right Widgets Bar (Inbox, Stickies, Missions, Problems, Terminal).
 */
export default function HulyShell() {
  const [navCollapsed, setNavCollapsed] = createSignal(false);
  const [dockTab, setDockTab] = createSignal<DockTab>("inbox");
  const [dockWidth, setDockWidth] = createSignal<number>(loadDockWidth());
  const [resizingDock, setResizingDock] = createSignal(false);
  const [inboxMode, setInboxMode] = createSignal<"needs" | "all">("all");
  const [sectionsOpen, setSectionsOpen] = createSignal({ spaces: true, pinned: true, threads: true });
  let ctaBtn: HTMLButtonElement | undefined;
  let stopDragCleanup: (() => void) | null = null;

  useCursorGlow(() => ctaBtn);
  const dockPresence = createPresence(dockTab, 210);

  onCleanup(() => {
    stopDragCleanup?.();
    document.body.classList.remove("resizing-dock");
  });

  // Sync Spotlight / keyboard shortcut modal triggers into Huly's right dock seamlessly.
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
    space()?.name ?? (space()?.worktree ? basename(space()!.worktree) : "Workspace");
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

  function renderThreadStatus(session: Session) {
    const entry = inboxMap().get(session.id);
    const st = entry?.state.state;
    if (st === "working") return <HulySquareSpinner size="small" />;
    if (st === "needs_approval" || st === "needs_answer") {
      return <span class="huly-nav-badge">Action</span>;
    }
    if (st === "done") {
      return <span style={{ color: "#34DB80" }}><HulyIcon name="todoCheck" size={14} /></span>;
    }
    return <HulyIcon name="thread" size={13} />;
  }

  return (
    <div class="huly-workbench" style={{ "--space-accent": "var(--accent)" }}>
      {/* Col 1: Huly Left App Rail */}
      <nav class="huly-app-rail" aria-label="Huly Workbench Apps">
        <button
          type="button"
          class="huly-ws-badge"
          title={`${spaceTitle()} · Switch Space`}
          onClick={() => setProjectPickerOpen(true)}
        >
          {spaceInitial()}
        </button>

        <button
          type="button"
          class="huly-app-item"
          classList={{ selected: view() === "chat" && !studioOpen() }}
          title="Threads"
          onClick={() => {
            closeSettings();
            closeGit();
            closeRe();
          }}
        >
          <HulyIcon name="thread" size={17} />
        </button>

        <button
          type="button"
          class="huly-app-item"
          classList={{ selected: studioOpen() && view() === "chat" }}
          title={
            studioCompat()?.compatible
              ? `Studio (${studioCompat()!.frameworks.join(", ") || "Ready"})`
              : "Studio"
          }
          onClick={() => {
            closeSettings();
            closeGit();
            closeRe();
            if (studioOpen()) closeStudio();
            else openStudio();
          }}
        >
          <HulyIcon name="studio" size={17} />
        </button>

        <button
          type="button"
          class="huly-app-item"
          classList={{ selected: view() === "git" }}
          title="Git"
          onClick={() => {
            const dir = current()?.directory ?? space()?.worktree;
            if (dir) openGit(dir);
          }}
        >
          <HulyIcon name="git" size={17} />
        </button>

        <button
          type="button"
          class="huly-app-item"
          classList={{ selected: view() === "re" }}
          title="Reverse Engineering (Craft + REA)"
          onClick={() => {
            closeSettings();
            closeGit();
            openRe();
          }}
        >
          <HulyIcon name="re" size={17} />
        </button>

        <div class="huly-rail-sep" />

        <button
          type="button"
          class="huly-app-item"
          classList={{ selected: dockTab() === "inbox" }}
          title="Inbox"
          onClick={() => toggleDock("inbox")}
        >
          <HulyIcon name="inbox" size={18} />
          <Show when={blockingEntries().length > 0}>
            <span class="huly-marker-count">{blockingEntries().length}</span>
          </Show>
        </button>

        <button
          type="button"
          class="huly-app-item"
          classList={{ selected: dockTab() === "stickies" }}
          title="Stickies & Scratchpad"
          onClick={() => toggleDock("stickies")}
        >
          <HulyIcon name="scribble" size={16} />
        </button>

        <button
          type="button"
          class="huly-app-item"
          classList={{ selected: dockTab() === "missions" }}
          title="Missions"
          onClick={() => toggleDock("missions")}
        >
          <HulyIcon name="missions" size={17} />
        </button>

        <button
          type="button"
          class="huly-app-item"
          classList={{ selected: dockTab() === "problems" }}
          title="Problems (LSP)"
          onClick={() => toggleDock("problems")}
        >
          <HulyIcon name="problems" size={16} />
        </button>

        <button
          type="button"
          class="huly-app-item"
          classList={{ selected: dockTab() === "terminal" }}
          title="Terminal"
          onClick={() => toggleDock("terminal")}
        >
          <HulyIcon name="terminal" size={17} />
        </button>

        <div class="rail-spacer" />

        <button
          type="button"
          class="huly-app-item"
          classList={{ selected: view() === "settings" }}
          title="Settings (⌘,)"
          onClick={() => {
            if (view() === "settings") closeSettings();
            else openSettings("appearance");
          }}
        >
          <HulyIcon name="settings" size={18} />
        </button>
      </nav>

      {/* Col 2: Huly Navigator */}
      <aside class="huly-navigator" classList={{ collapsed: navCollapsed() }} aria-label="Huly Navigator" aria-hidden={navCollapsed()}>
          <div class="huly-nav-head">
            <div class="huly-nav-title">
              <b>{spaceTitle()}</b>
              <span>{space()?.worktree ?? "Select a workspace"}</span>
            </div>
            <button
              type="button"
              class="icon-btn"
              title="Switch or add Space"
              onClick={() => setProjectPickerOpen(true)}
            >
              <HulyIcon name="folder" size={15} />
            </button>
          </div>

          <div class="huly-nav-actions">
            <button
              type="button"
              class="huly-nav-search"
              onClick={() => setSpotlightOpen(true)}
            >
              <HulyIcon name="search" size={13} />
              <span>Search… ⌘K</span>
            </button>
            <button
              ref={ctaBtn}
              type="button"
              class="huly-site-cta"
              onClick={() => setProjectPickerOpen(true)}
              title="New Thread"
            >
              <HulyIcon name="add" size={12} />
              <span>New</span>
              <HulyIcon name="arrowRightCta" size={12} />
            </button>
          </div>

          <div class="huly-nav-scroll">
            <button
              type="button"
              class="huly-nav-section huly-nav-section-btn"
              aria-expanded={sectionsOpen().spaces}
              onClick={() => toggleSection("spaces")}
            >
              <span class="huly-nav-section-label">
                <HulyIcon name="chevronRight" size={11} />
                <span>Spaces</span>
              </span>
              <span>{projects().length}</span>
            </button>
            <div class="rc-collapse" data-open={sectionsOpen().spaces ? "true" : "false"}>
              <div class="rc-collapse-inner">
                <For each={projects().slice(0, 6)}>
                  {(project) => (
                    <button
                      type="button"
                      class="huly-nav-row"
                      classList={{ active: project.id === space()?.id }}
                      data-ctx-space={project.id}
                      onClick={() => {
                        setSpaceId(project.id);
                        const first = projectSessions(project.id)[0];
                        if (first) void openSession(first);
                      }}
                    >
                      <HulyIcon name="folder" size={14} />
                      <span class="huly-nav-row-title">
                        {project.name ?? basename(project.worktree)}
                      </span>
                    </button>
                  )}
                </For>
              </div>
            </div>

            <Show when={pinnedSessions().length > 0}>
              <button
                type="button"
                class="huly-nav-section huly-nav-section-btn"
                aria-expanded={sectionsOpen().pinned}
                onClick={() => toggleSection("pinned")}
              >
                <span class="huly-nav-section-label">
                  <HulyIcon name="chevronRight" size={11} />
                  <span>Pinned</span>
                </span>
                <span>{pinnedSessions().length}</span>
              </button>
              <div class="rc-collapse" data-open={sectionsOpen().pinned ? "true" : "false"}>
                <div class="rc-collapse-inner">
                  <For each={pinnedSessions()}>
                    {(session) => (
                      <button
                        type="button"
                        class="huly-nav-row"
                        classList={{ active: current()?.id === session.id }}
                        data-ctx-thread={session.id}
                        onClick={() => void openSession(session)}
                      >
                        {renderThreadStatus(session)}
                        <span class="huly-nav-row-title">{session.title || "Untitled thread"}</span>
                      </button>
                    )}
                  </For>
                </div>
              </div>
            </Show>

            <button
              type="button"
              class="huly-nav-section huly-nav-section-btn"
              aria-expanded={sectionsOpen().threads}
              onClick={() => toggleSection("threads")}
            >
              <span class="huly-nav-section-label">
                <HulyIcon name="chevronRight" size={11} />
                <span>Threads</span>
              </span>
              <span>{recentSessions().length}</span>
            </button>
            <div class="rc-collapse" data-open={sectionsOpen().threads ? "true" : "false"}>
              <div class="rc-collapse-inner">
                <For each={recentSessions()}>
                  {(session) => (
                    <button
                      type="button"
                      class="huly-nav-row"
                      classList={{ active: current()?.id === session.id }}
                      data-ctx-thread={session.id}
                      onClick={() => void openSession(session)}
                    >
                      {renderThreadStatus(session)}
                      <span class="huly-nav-row-title">{session.title || "Untitled thread"}</span>
                    </button>
                  )}
                </For>
              </div>
            </div>
          </div>

          <div class="huly-nav-foot">
            <span>{spaceSessions().length} threads</span>
            <button
              type="button"
              class="btn ghost tiny"
              onClick={() => openSettings("spaces")}
              title="Configure active Space defaults"
            >
              Space settings
            </button>
          </div>
        </aside>

      {/* Col 3: Main Huly Panel */}
      <main class="huly-main-panel">
        <header class="huly-workbench-bar">
          <button
            type="button"
            class="icon-btn"
            title={navCollapsed() ? "Show navigator" : "Collapse navigator"}
            onClick={() => setNavCollapsed((v) => !v)}
          >
            <HulyIcon name={navCollapsed() ? "chevronRight" : "topmenu"} size={15} />
          </button>

          <div class="huly-breadcrumbs">
            <span class="space-tag">{spaceTitle()}</span>
            <span class="sep">/</span>
            <span class="thread-tag">{current()?.title || "Chats"}</span>
            <Show when={current()}>
              <button
                type="button"
                class="icon-btn"
                title={favorites().includes(current()!.id) ? "Unpin" : "Pin"}
                onClick={() => toggleFavorite(current()!)}
              >
                <HulyIcon name="todoCheck" size={13} />
              </button>
            </Show>
          </div>

          <div class="huly-bar-spacer" />

          <button
            type="button"
            class="huly-shell-switch-pill"
            classList={{ active: studioOpen() }}
            onClick={() => (studioOpen() ? closeStudio() : openStudio())}
            title="Toggle Onlook Studio Split-View (⇧⌘D)"
          >
            <HulyIcon name="studio" size={13} />
            <span>{studioOpen() ? "Studio Split On" : "Open Studio"}</span>
          </button>
        </header>

        <div class="huly-main-body">
          <Show when={view()} keyed>
            {(curView) => (
              <div class="huly-view-stage">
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

      {/* Col 4: Resizable Huly Docked Widgets Sidebar (Inbox / Stickies / Missions / Problems / Terminal) */}
      <Show when={dockPresence.mounted() && dockPresence.value()}>
        {(activeTab) => (
          <div
            class="huly-dock-slot"
            classList={{ resizing: resizingDock() }}
            data-state={dockPresence.phase()}
            style={{ "--dock-w": `${dockWidth()}px` }}
          >
            <div
              class="huly-dock-resizer"
              role="separator"
              aria-orientation="vertical"
              aria-label="Resize side panel"
              title="Drag to resize · Double-click to reset"
              onMouseDown={startDockResize}
              onDblClick={resetDockWidth}
            >
              <span class="huly-dock-resizer-pill" />
            </div>
            <aside class="huly-dock-expanded" aria-label="Huly Side Panel">
              <div class="huly-dock-head">
                <HulyIcon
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
                    ? "Inbox"
                    : activeTab() === "stickies"
                      ? "Scratchpad"
                      : activeTab() === "missions"
                        ? "Missions"
                        : activeTab() === "problems"
                          ? "Problems"
                          : "Terminal"}
                </b>
                <Show when={activeTab() === "inbox" && dismissableInboxCount() > 0}>
                  <button
                    type="button"
                    class="btn ghost tiny"
                    style={{ "margin-left": "auto" }}
                    onClick={() => void dismissAllNotifications()}
                  >
                    Clear info ({dismissableInboxCount()})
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
                  aria-label="Collapse panel"
                >
                  <HulyIcon name="close" size={14} />
                </button>
              </div>

              <div class="huly-dock-body">
                <Show when={activeTab()} keyed>
                  {(tab) => (
                    <div class="huly-dock-pane">
                      <Switch>
                        <Match when={tab === "inbox"}>
                          <div class="huly-dock-inbox-filters">
                            <button
                              type="button"
                              class="huly-dock-filter"
                              classList={{ active: inboxMode() === "all" }}
                              onClick={() => setInboxMode("all")}
                            >
                              All ({activeInboxEntries().length})
                            </button>
                            <button
                              type="button"
                              class="huly-dock-filter"
                              classList={{ active: inboxMode() === "needs" }}
                              onClick={() => setInboxMode("needs")}
                            >
                              Needs you ({blockingEntries().length})
                            </button>
                          </div>
                          <Show
                            when={visibleInbox().length > 0}
                            fallback={<p class="notification-empty">Inbox clear — nothing pending.</p>}
                          >
                            <For each={visibleInbox()}>
                              {(entry) => (
                                <div
                                  class="huly-dock-inbox-row"
                                  data-ctx-thread={entry.session.id}
                                  onClick={() => void openSession(entry.session)}
                                >
                                  <div class="huly-dock-inbox-top">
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
                                          <HulyIcon
                                            name={entry.state.state === "done" ? "todoCheck" : "notifications"}
                                            size={13}
                                          />
                                        </span>
                                      }
                                    >
                                      <HulySquareSpinner size="small" />
                                    </Show>
                                    <span class="huly-dock-inbox-title">
                                      {entry.session.title || "Untitled thread"}
                                    </span>
                                    <span class="huly-dock-inbox-meta">
                                      {relAge(entry.state.since || entry.session.timeUpdated)}
                                    </span>
                                  </div>
                                  <div class="huly-dock-inbox-sub">
                                    {entry.project?.name || basename(entry.session.directory)} ·{" "}
                                    {entry.state.currentAction || entry.state.lastOutcome || entry.state.state}
                                  </div>
                                  <div class="huly-dock-inbox-actions" onClick={(e) => e.stopPropagation()}>
                                    <Show when={entry.pending}>
                                      <button
                                        class="btn primary tiny"
                                        onClick={() => void replyPending(entry, "allow")}
                                      >
                                        Allow
                                      </button>
                                      <button
                                        class="btn tiny"
                                        onClick={() => void replyPending(entry, "deny")}
                                      >
                                        Deny
                                      </button>
                                    </Show>
                                    <Show when={!entry.pending && entry.state.state !== "working"}>
                                      <button
                                        class="btn ghost tiny"
                                        onClick={() => void dismissInboxEntry(entry.session.id)}
                                      >
                                        Dismiss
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
                          <Show when={current()} fallback={<p class="notification-empty">Open a chat first.</p>}>
                            <Problems />
                          </Show>
                        </Match>

                        <Match when={tab === "terminal"}>
                          <Show when={current()} fallback={<p class="notification-empty">Open a chat first.</p>}>
                            {(session) => <TerminalWindow session={session()} />}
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
