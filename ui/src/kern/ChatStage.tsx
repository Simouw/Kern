import { For, Show, Suspense, createSignal, lazy } from "solid-js";
import { basename } from "../lib";
import ApprovalCard from "./ApprovalCard";
import Composer from "./Composer";
import { createPresence } from "./effects";
import { Icon } from "./icons";
import { StatusAvatar } from "./StatusAvatar";
import Timeline from "./Timeline";
const StudioPanel = lazy(() => import("../components/StudioPanel"));
import { ChatGroups, SortSwitch } from "./Sidebar";
import { startTour } from "./tour/TourController";
import { TOUR_DEMO_SESSION, tourStudioDemoMode } from "./tour/tourSignals";
import {
  activeProject,
  blockingEntries,
  branchSession,
  busy,
  closeStudio,
  closeTab,
  current,
  openGit,
  openSession,
  openSettings,
  openStudio,
  projectSessions,
  projectTabs,
  refreshStudioAttachments,
  setFullAccessConfirm,
  setInfoOpen,
  setMissionsOpen,
  setProblemsOpen,
  setTerminalOpen,
  setNotificationsOpen,
  setProjectPickerOpen,
  spaceId,
  studioCompat,
  studioOpen,
  t,
  permission,
  reply,
  denyWithNote,
  timeline,
} from "./store";

function EmptyWelcomeStage(props: { compact?: boolean }) {
  const space = () => activeProject();
  const sess = () => current();
  const spaceLabel = () =>
    space()?.name ?? (sess()?.directory ? basename(sess()!.directory) : "");

  return (
    <div class="empty-stage" classList={{ compact: props.compact }}>
      <Show when={!props.compact}>
        <section class="welcome-stage" aria-label={t("kern.welcomeTitle")}>
          <Show when={spaceLabel()}>
            <p class="welcome-space">{spaceLabel()}</p>
          </Show>
          <h1 class="welcome-title">{t("kern.welcomeTitle")}</h1>
        </section>
      </Show>
      <div class="empty-stage-composer">
        <Composer />
      </div>
    </div>
  );
}

export default function ChatStage() {
  const [moreOpen, setMoreOpen] = createSignal(false);
  const [studioChatVisible, setStudioChatVisible] = createSignal(true);
  const [studioRatio, setStudioRatio] = createSignal(64);
  const [resizingSplit, setResizingSplit] = createSignal(false);
  const morePresence = createPresence(moreOpen, 150);
  const session = () => current();
  const tabs = () => projectTabs(spaceId());

  const openGitForSession = () => {
    if (session()) openGit(session()!.directory);
  };

  function startSplitDrag(event: MouseEvent) {
    event.preventDefault();
    const container = (event.currentTarget as HTMLElement).parentElement;
    if (!container) return;
    const rect = container.getBoundingClientRect();
    setResizingSplit(true);
    document.body.classList.add("resizing-dock");
    const onMove = (moveEvent: MouseEvent) => {
      if (rect.width <= 0) return;
      const pct = ((moveEvent.clientX - rect.left) / rect.width) * 100;
      setStudioRatio(Math.max(42, Math.min(76, Math.round(pct))));
    };
    const onUp = () => {
      setResizingSplit(false);
      document.body.classList.remove("resizing-dock");
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  }

  function onTabListKeyDown(event: KeyboardEvent) {
    if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) return;
    const list = event.currentTarget as HTMLElement;
    const tabButtons = [...list.querySelectorAll<HTMLButtonElement>('button[role="tab"]')];
    const currentIndex = tabButtons.indexOf(document.activeElement as HTMLButtonElement);
    if (currentIndex === -1 || tabButtons.length === 0) return;
    event.preventDefault();
    let nextIndex = currentIndex;
    if (event.key === "ArrowRight") nextIndex = (currentIndex + 1) % tabButtons.length;
    else if (event.key === "ArrowLeft") nextIndex = (currentIndex - 1 + tabButtons.length) % tabButtons.length;
    else if (event.key === "Home") nextIndex = 0;
    else if (event.key === "End") nextIndex = tabButtons.length - 1;
    tabButtons[nextIndex]?.focus();
    tabButtons[nextIndex]?.scrollIntoView({ inline: "nearest", block: "nearest" });
  }

  return (
    <>
      <Show when={tabs().length > 0}>
        <div class="tabbar-shell">
          <div class="tabbar" role="tablist" aria-label={t("kern.openChats")} onKeyDown={onTabListKeyDown}>
            <For each={tabs()}>
              {(tab) => {
                const isActive = () => tab.id === session()?.id;
                return (
                  <div class="tab-item" classList={{ active: isActive() }} data-ctx-thread={tab.id}>
                    <button
                      type="button"
                      class="tab"
                      classList={{ active: isActive() }}
                      role="tab"
                      aria-selected={isActive()}
                      tabIndex={isActive() ? 0 : -1}
                      onClick={() => void openSession(tab)}
                    >
                      <StatusAvatar session={tab} size={20} compact />
                      <span class="tab-title">{tab.title || t("kern.untitledChat")}</span>
                    </button>
                    <button
                      type="button"
                      class="tab-close"
                      aria-label={`${t("kern.closeTab")}: ${tab.title || t("kern.untitledChat")}`}
                      title={t("kern.closeTab")}
                      onClick={(event) => {
                        event.stopPropagation();
                        closeTab(tab.id);
                      }}
                    >
                      <Icon name="x" size={11} />
                    </button>
                  </div>
                );
              }}
            </For>
          </div>
          <button
            type="button"
            class="tab-new"
            onClick={() => setProjectPickerOpen(true)}
            aria-label={t("kern.newChat")}
            title={t("kern.newChat")}
          >
            <Icon name="plus" size={14} />
          </button>
        </div>
      </Show>

      <header class="stage-header">
        <Show when={window.innerWidth <= 819}>
          <button class="icon-btn" onClick={() => window.dispatchEvent(new Event("kern:mobile-chats"))} aria-label={t("kern.back")}>
            <Icon name="arrow-left" size={17} />
          </button>
        </Show>
        <div class="header-copy">
          <div class="header-title">{session()?.title || t("kern.chats")}</div>
          <div class="header-space">
            <Icon name="folder" size={11} />
            <b>{session() ? basename(session()!.directory) : t("kern.allProjects")}</b>
            {session() ? ` · ${session()!.agent ?? "build"}` : ""}
            {session()?.parentId ? ` · ${t("kern.subagent")}` : ""}
          </div>
        </div>
        <div class="header-actions">
          <button
            class="icon-btn bell bell-wave-anchor"
            classList={{ attention: blockingEntries().length > 0 }}
            aria-label={
              blockingEntries().length
                ? t("kern.notificationsBadge", { count: blockingEntries().length })
                : t("kern.inbox")
            }
            onClick={() => setNotificationsOpen((value) => !value)}
          >
            <Icon name="bell" size={17} />
            <Show when={blockingEntries().length > 0}>
              <span class="shell-marker-count">{blockingEntries().length}</span>
            </Show>
          </button>
          <Show when={window.innerWidth > 819}>
            <button
              class="icon-btn"
              classList={{ active: studioOpen() }}
              aria-label={t("kern.studioLabel")}
              title={
                studioCompat()?.compatible
                  ? t("kern.studioReady", { list: studioCompat()!.frameworks.join(", ") || t("kern.ready") })
                  : t("kern.studioLabel")
              }
              onClick={() => (studioOpen() ? closeStudio() : openStudio())}
            >
              <Icon name="columns" size={18} />
            </button>
            <button class="icon-btn" aria-label={t("kern.git")} title={t("kern.git")} onClick={openGitForSession}>
              <Icon name="git-branch" size={18} />
            </button>
            <button class="icon-btn" aria-label={t("kern.problems")} title={t("kern.problems")} onClick={() => setProblemsOpen(true)}>
              <Icon name="alert-triangle" size={18} />
            </button>
            <button class="icon-btn" aria-label={t("kern.info")} title={t("kern.info")} onClick={() => setInfoOpen(true)}>
              <Icon name="info" size={18} />
            </button>
            <span class="header-sep" aria-hidden="true" />
            <button
              class="icon-btn"
              aria-label={t("kern.more")}
              title={t("kern.more")}
              onClick={() => setMoreOpen((value) => !value)}
            >
              <Icon name="grid-2x2" size={18} />
            </button>
            <button class="icon-btn" aria-label={t("kern.newChat")} title={t("kern.newChat")} onClick={() => setProjectPickerOpen(true)}>
              <Icon name="plus" size={18} />
            </button>
            <button class="icon-btn" aria-label={t("kern.settings")} title={t("kern.settings")} onClick={() => openSettings("appearance")}>
              <Icon name="settings" size={18} />
            </button>
          </Show>
          <Show when={window.innerWidth <= 819}>
            <button
              class="icon-btn"
              aria-label={t("kern.git")}
              title={t("kern.git")}
              onClick={openGitForSession}
            >
              <Icon name="git-branch" size={17} />
            </button>
            <button class="icon-btn" aria-label={t("kern.more")} title={t("kern.more")} onClick={() => setMoreOpen((value) => !value)}>
              <Icon name="grid-2x2" size={17} />
            </button>
            <button class="icon-btn" aria-label={t("kern.newChat")} onClick={() => setProjectPickerOpen(true)}>
              <Icon name="plus" size={18} />
            </button>
          </Show>
        </div>
      </header>

      <Show
        when={session() || (studioOpen() && tourStudioDemoMode() !== "off" && window.innerWidth > 819)}
        fallback={<ChatListStage />}
      >
        <Show when={session()?.readOnly}>
          <div class="rc-readonly-banner">
            <Icon name="lock" size={13} />
            <span>{t("kern.importedReadonly")}</span>
          </div>
        </Show>
        <Show
          when={studioOpen() && window.innerWidth > 819}
          fallback={
            <Show
              when={timeline().length > 0}
              fallback={<EmptyWelcomeStage />}
            >
              <Timeline
                items={timeline()}
                busy={busy()}
                onOpenGit={openGitForSession}
              />
              <Show when={permission()}>
                {(request) => (
                  <ApprovalCard
                    request={request()}
                    session={session()!}
                    onReply={(allow) => void reply(allow)}
                    onDenyWithNote={(note) => void denyWithNote(note)}
                  />
                )}
              </Show>
              <Composer />
            </Show>
          }
        >
          <div class="preview-split" classList={{ resizing: resizingSplit() }}>
            <section
              class="preview-preview-pane"
              style={studioChatVisible() ? { width: `${studioRatio()}%` } : { width: "100%" }}
            >
              <Suspense fallback={<div class="preview-preview-pane" aria-busy="true" />}>
                <StudioPanel
                  t={t}
                  session={session() ?? TOUR_DEMO_SESSION}
                  focus={!studioChatVisible()}
                  chatVisible={studioChatVisible()}
                  onToggleFocus={() => setStudioChatVisible((v) => !v)}
                  onToggleChat={() => setStudioChatVisible((v) => !v)}
                  onClose={closeStudio}
                  onAttachmentsChanged={() => void refreshStudioAttachments()}
                />
              </Suspense>
            </section>
            <Show when={studioChatVisible()}>
              <div
                class="preview-resizer"
                role="separator"
                tabIndex={0}
                aria-orientation="vertical"
                aria-label={t("kern.resizePanel")}
                aria-valuenow={studioRatio()}
                aria-valuemin={42}
                aria-valuemax={76}
                onMouseDown={startSplitDrag}
                onKeyDown={(e) => {
                  if (e.key === "ArrowLeft") {
                    e.preventDefault();
                    setStudioRatio((v) => Math.max(42, v - 2));
                  } else if (e.key === "ArrowRight") {
                    e.preventDefault();
                    setStudioRatio((v) => Math.min(76, v + 2));
                  }
                }}
              />
              <section class="preview-chat-pane">
                <Show
                  when={session() && timeline().length > 0}
                  fallback={<EmptyWelcomeStage compact />}
                >
                  <Timeline
                    items={timeline()}
                    busy={busy()}
                    onOpenGit={openGitForSession}
                  />
                  <Show when={session() && permission()}>
                    {(request) => (
                      <ApprovalCard
                        request={request()}
                        session={session()!}
                        onReply={(allow) => void reply(allow)}
                        onDenyWithNote={(note) => void denyWithNote(note)}
                      />
                    )}
                  </Show>
                  <Composer />
                </Show>
              </section>
            </Show>
          </div>
        </Show>
      </Show>

      <Show when={morePresence.mounted()}>
        <div class="menu-scrim" data-state={morePresence.phase()} onClick={() => setMoreOpen(false)} />
        <div class="menu-popover tool-menu" data-state={morePresence.phase()} role="menu" aria-label={t("kern.more")}>
          <div class="menu-head">{t("kern.more")}</div>
          <button class="menu-row" onClick={() => { setMoreOpen(false); setFullAccessConfirm(true); }}>
            <Icon name="shield" size={16} />
            <span class="menu-row-copy"><b>{t("kern.fullAccess")}</b><span>{t("kern.permissions")}</span></span>
          </button>
          <button class="menu-row" onClick={() => { setMoreOpen(false); setMissionsOpen(true); }}>
            <Icon name="target" size={16} />
            <span class="menu-row-copy"><b>{t("kern.studioMissions")}</b><span>{t("kern.isolatedWorkspaces")}</span></span>
          </button>
          <button class="menu-row" onClick={() => { setMoreOpen(false); setTerminalOpen(true); }}>
            <Icon name="terminal" size={16} />
            <span class="menu-row-copy"><b>{t("kern.terminal")}</b><span>{t("kern.terminalHint")}</span></span>
          </button>
          <button class="menu-row" onClick={() => { setMoreOpen(false); void branchSession(); }}>
            <Icon name="git-branch" size={16} />
            <span class="menu-row-copy"><b>{t("kern.branchChat")}</b><span>{t("kern.branchHint")}</span></span>
          </button>
          <div class="menu-sep" />
          <button class="menu-row" onClick={() => { setMoreOpen(false); openSettings("shortcuts"); }}>
            <Icon name="keyboard" size={16} />
            <span class="menu-row-copy"><b>{t("kern.keyboardShortcuts")}</b></span>
          </button>
          <button class="menu-row" onClick={() => { setMoreOpen(false); void startTour("core"); }}>
            <Icon name="sparkles" size={16} />
            <span class="menu-row-copy"><b>{t("kern.onboarding")}</b><span>{t("kern.guidedSetup")}</span></span>
          </button>
        </div>
      </Show>
    </>
  );
}

function ChatListStage() {
  return (
    <div class="chat-list-view">
      <div class="chat-list-inner">
        <div class="chat-list-hero">
          <h1>{t("kern.pickUp")}</h1>
          <p>{t("kern.threadCountSpace", { count: projectSessions(spaceId()).length })}</p>
        </div>
        <ChatGroups />
      </div>
    </div>
  );
}
