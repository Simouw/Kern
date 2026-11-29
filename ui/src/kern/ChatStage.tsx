import { For, Show, createSignal } from "solid-js";
import { basename } from "../lib";
import ApprovalCard from "./ApprovalCard";
import Composer from "./Composer";
import { createPresence } from "./effects";
import { BrandIcon, BRAND_COLORS, Icon } from "./icons";
import { StatusAvatar } from "./StatusAvatar";
import Timeline from "./Timeline";
import StudioPanel from "../components/StudioPanel";
import { ChatGroups, SortSwitch } from "./Sidebar";
import {
  blockingEntries,
  branchSession,
  busy,
  closeStudio,
  closeTab,
  current,
  currentModel,
  modelBrand,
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
  setOnboarding,
  setProjectPickerOpen,
  spaceId,
  studioCompat,
  studioOpen,
  t,
  view,
  permission,
  reply,
  denyWithNote,
  timeline,
} from "./store";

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

  return (
    <>
      <Show when={tabs().length > 0}>
        <div class="tabbar" role="tablist" aria-label="Open chats">
          <For each={tabs()}>
            {(tab) => (
              <button
                class="tab"
                classList={{ active: tab.id === session()?.id }}
                role="tab"
                aria-selected={tab.id === session()?.id}
                data-ctx-thread={tab.id}
                onClick={() => void openSession(tab)}
              >
                <StatusAvatar session={tab} size={20} compact />
                <span class="tab-title">{tab.title || "Untitled chat"}</span>
                <span
                  class="tab-close"
                  role="button"
                  aria-label="Close tab"
                  onClick={(event) => {
                    event.stopPropagation();
                    closeTab(tab.id);
                  }}
                >
                  <Icon name="x" size={10} />
                </span>
              </button>
            )}
          </For>
          <button class="tab-new" onClick={() => setProjectPickerOpen(true)} aria-label="New chat">
            <Icon name="plus" size={14} />
          </button>
        </div>
      </Show>

      <header class="stage-header">
        <Show when={window.innerWidth <= 819}>
          <button class="icon-btn" onClick={() => window.dispatchEvent(new Event("kern:mobile-chats"))} aria-label="Back">
            <Icon name="arrow-left" size={17} />
          </button>
        </Show>
        <div class="header-copy">
          <div class="header-title">{session()?.title || "Chats"}</div>
          <div class="header-space">
            <Icon name="folder" size={11} />
            <b>{session() ? basename(session()!.directory) : "All projects"}</b>
            {session() ? ` · ${session()!.agent ?? "build"}` : ""}
            {session()?.parentId ? " · subagent" : ""}
          </div>
        </div>
        <div class="header-actions">
          <button
            class="icon-btn bell bell-wave-anchor"
            classList={{ attention: blockingEntries().length > 0 }}
            aria-label={`Notifications${blockingEntries().length ? `, ${blockingEntries().length} need you` : ""}`}
            onClick={() => setNotificationsOpen((value) => !value)}
          >
            <Icon name="bell" size={17} />
            <Show when={blockingEntries().length > 0}>
              <span class="huly-marker-count">{blockingEntries().length}</span>
            </Show>
          </button>
          <Show when={window.innerWidth > 819}>
            <button
              class="icon-btn"
              classList={{ active: studioOpen() }}
              aria-label="Studio"
              title={studioCompat()?.compatible ? `Studio (${studioCompat()!.frameworks.join(", ") || "web"} ready)` : "Studio"}
              onClick={() => (studioOpen() ? closeStudio() : openStudio())}
            >
              <Icon name="columns" size={18} />
            </button>
            <button class="icon-btn" aria-label="Git" title="Git" onClick={openGitForSession}>
              <Icon name="git-branch" size={18} />
            </button>
            <button class="icon-btn" aria-label="Problems" title="Problems" onClick={() => setProblemsOpen(true)}>
              <Icon name="alert-triangle" size={18} />
            </button>
            <button class="icon-btn" aria-label="Info" title="Info" onClick={() => setInfoOpen(true)}>
              <Icon name="info" size={18} />
            </button>
            <span class="header-sep" aria-hidden="true" />
            <button
              class="icon-btn"
              aria-label="More"
              title="More"
              onClick={() => setMoreOpen((value) => !value)}
            >
              <Icon name="grid-2x2" size={18} />
            </button>
            <button class="icon-btn" aria-label="New chat" title="New chat" onClick={() => setProjectPickerOpen(true)}>
              <Icon name="plus" size={18} />
            </button>
            <button class="icon-btn" aria-label="Settings" title="Settings" onClick={() => openSettings("appearance")}>
              <Icon name="settings" size={18} />
            </button>
          </Show>
          <Show when={window.innerWidth <= 819}>
            <button class="icon-btn" aria-label="New chat" onClick={() => setProjectPickerOpen(true)}>
              <Icon name="plus" size={18} />
            </button>
          </Show>
        </div>
      </header>

      <Show when={session()} fallback={<ChatListStage />}>
        <Show when={session()!.readOnly}>
          <div class="rc-readonly-banner">
            <Icon name="lock" size={13} />
            <span>Imported session — adopt it to continue.</span>
          </div>
        </Show>
        <Show
          when={studioOpen() && window.innerWidth > 819}
          fallback={
            <Show
              when={timeline().length > 0}
              fallback={
                <div class="empty-stage">
                  <div class="empty-stage-composer">
                    <Composer />
                  </div>
                </div>
              }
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
          <div class="onlook-split" classList={{ resizing: resizingSplit() }}>
            <section
              class="onlook-preview-pane"
              style={studioChatVisible() ? { width: `${studioRatio()}%` } : { width: "100%" }}
            >
              <StudioPanel
                t={t}
                session={session()!}
                focus={!studioChatVisible()}
                chatVisible={studioChatVisible()}
                onToggleFocus={() => setStudioChatVisible((v) => !v)}
                onToggleChat={() => setStudioChatVisible((v) => !v)}
                onClose={closeStudio}
                onAttachmentsChanged={() => void refreshStudioAttachments()}
              />
            </section>
            <Show when={studioChatVisible()}>
              <div
                class="onlook-resizer"
                role="separator"
                aria-orientation="vertical"
                onMouseDown={startSplitDrag}
              />
              <section class="onlook-chat-pane">
                <Show
                  when={timeline().length > 0}
                  fallback={
                    <div class="empty-stage">
                      <div class="empty-stage-composer">
                        <Composer />
                      </div>
                    </div>
                  }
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
              </section>
            </Show>
          </div>
        </Show>
      </Show>

      <Show when={morePresence.mounted()}>
        <div class="menu-scrim" data-state={morePresence.phase()} onClick={() => setMoreOpen(false)} />
        <div class="menu-popover tool-menu" data-state={morePresence.phase()} role="menu" aria-label="More">
          <div class="menu-head">More</div>
          <button class="menu-row" onClick={() => { setMoreOpen(false); setFullAccessConfirm(true); }}>
            <Icon name="shield" size={16} />
            <span class="menu-row-copy"><b>Full Access</b><span>Permissions</span></span>
          </button>
          <button class="menu-row" onClick={() => { setMoreOpen(false); setMissionsOpen(true); }}>
            <Icon name="target" size={16} />
            <span class="menu-row-copy"><b>Studio missions</b><span>Isolated task workspaces</span></span>
          </button>
          <button class="menu-row" onClick={() => { setMoreOpen(false); setTerminalOpen(true); }}>
            <Icon name="terminal" size={16} />
            <span class="menu-row-copy"><b>Terminal</b><span>Shell in this workspace</span></span>
          </button>
          <button class="menu-row" onClick={() => { setMoreOpen(false); void branchSession(); }}>
            <Icon name="git-branch" size={16} />
            <span class="menu-row-copy"><b>Branch chat</b><span>Copy history to a new chat</span></span>
          </button>
          <div class="menu-sep" />
          <button class="menu-row" onClick={() => { setMoreOpen(false); openSettings("shortcuts"); }}>
            <Icon name="keyboard" size={16} />
            <span class="menu-row-copy"><b>Keyboard shortcuts</b></span>
          </button>
          <button class="menu-row" onClick={() => { setMoreOpen(false); setOnboarding(true); }}>
            <Icon name="sparkles" size={16} />
            <span class="menu-row-copy"><b>Onboarding</b><span>Guided setup</span></span>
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
          <h1>Pick up where you left off.</h1>
          <p>{projectSessions(spaceId()).length} threads in this Space.</p>
        </div>
        <ChatGroups />
      </div>
    </div>
  );
}
