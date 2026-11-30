import { For, Show, createSignal } from "solid-js";
import type { InboxEntry } from "../api";
import { api } from "../api";
import { askText } from "../dialog";
import { createPresence } from "./effects";
import { Icon, KernMark } from "./icons";
import { ChatGroups, SortSwitch, projectGlyph, projectName } from "./Sidebar";
import { useModalDialog } from "./topLayer";
import {
  blockingEntries,
  bootError,
  current,
  currentModel,
  infoOpen,
  setInfoOpen,
  setNotifPanelOpen,
  fullAccessConfirm,
  inbox,
  mobileTab,
  neverAsk,
  openGit,
  openModelPicker,
  openProject,
  openSession,
  openSettings,
  projectPickerOpen,
  projects,
  queue,
  refreshInbox,
  sessionState,
  setFullAccess,
  setFullAccessConfirm,
  setMissionsOpen,
  setMobileTab,
  setProjectPickerOpen,
  setSpaceId,
  setSpotlightOpen,
  spaceId,
  unlock,
  projectSessions,
  newSession,
  t,
} from "./store";

function entryVisual(entry: InboxEntry): { icon: string; tone: string; label: string } {
  if (entry.pending) return { icon: "shield", tone: "attention", label: t("kern.needsApproval") };
  switch (entry.state.state) {
    case "needs_answer":
      return { icon: "info", tone: "attention", label: t("kern.needsAnswer") };
    case "failed":
      return { icon: "alert-triangle", tone: "failed", label: t("kern.failed") };
    case "working":
      return { icon: "pencil", tone: "working", label: t("kern.working") };
    case "done":
      return { icon: "circle-check", tone: "success", label: t("kern.readyToReview") };
    default:
      return { icon: "circle-dot", tone: "idle", label: t("kern.idle") };
  }
}

export function TokenGate() {
  const [value, setValue] = createSignal("");
  return (
    <div class="unlock">
      <div class="unlock-card">
        <KernMark size={64} />
        <h1>Kern</h1>
        <p>{t("kern.enterToken")}</p>
        <div class="unlock-input">
          <input
            placeholder={t("kern.pasteToken")}
            value={value()}
            onInput={(event) => setValue(event.currentTarget.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") void unlock(value());
            }}
            autocomplete="off"
            spellcheck={false}
          />
          <button class="btn primary" onClick={() => void unlock(value())}>
            Unlock
          </button>
        </div>
        <Show when={bootError()}>
          <p class="error-text" style={{ "margin-top": "14px", color: "var(--state-danger)" }}>
            {bootError()}
          </p>
        </Show>
      </div>
    </div>
  );
}

export function ProjectPicker() {
  const [query, setQuery] = createSignal("");
  const list = () =>
    projects().filter((project) => {
      const needle = query().trim().toLowerCase();
      if (!needle) return true;
      return `${project.name ?? ""} ${project.worktree}`.toLowerCase().includes(needle);
    });

  async function addFolder() {
    const tauri = (window as unknown as { __TAURI__?: { dialog?: { open?: (options: unknown) => Promise<unknown> } } }).__TAURI__;
    if (tauri?.dialog?.open) {
      try {
        const selected = await tauri.dialog.open({ directory: true, multiple: false, title: t("kern.addProjectTitle") });
        if (typeof selected === "string" && selected) {
          await openProject(selected);
          return;
        }
      } catch {
        /* fall back to text */
      }
    }
    const path = await askText({
      title: t("kern.addProjectTitle"),
      message: t("kern.addProjectMessage"),
      label: t("kern.folderPath"),
      placeholder: "~/code/project",
      confirmLabel: t("kern.addProjectConfirm"),
    });
    if (path) await openProject(path);
  }

  const presence = createPresence(projectPickerOpen, 180);
  const modal = useModalDialog(projectPickerOpen, () => setProjectPickerOpen(false));

  return (
    <Show when={presence.mounted()}>
      <dialog
        ref={modal.ref}
        class="kern-modal dialog project-picker"
        data-state={presence.phase()}
        aria-labelledby="project-picker-title"
        onCancel={modal.onCancel}
        onClose={modal.onClose}
        onPointerDown={modal.onPointerDown}
        onPointerUp={modal.onPointerUp}
      >
        <div class="dialog-head">
          <span class="dialog-icon" style={{ color: "var(--text-secondary)" }}>
            <Icon name="folder" size={17} />
          </span>
          <div class="dialog-copy">
            <h2 id="project-picker-title">{t("kern.newChat")}</h2>
            <p>{t("kern.chooseSpace")}</p>
          </div>
          <button class="icon-btn" onClick={() => setProjectPickerOpen(false)} aria-label={t("kern.close")}>
            <Icon name="x" size={15} />
          </button>
        </div>
        <div class="dialog-body">
          <div class="model-search" style={{ margin: "0 0 8px" }}>
            <Icon name="search" size={14} />
            <input
              placeholder={t("kern.searchProjects")}
              aria-label={t("kern.searchProjects")}
              value={query()}
              onInput={(event) => setQuery(event.currentTarget.value)}
            />
          </div>
        </div>
        <div class="project-list">
          <For each={list()}>
            {(project) => (
              <button class="project-row" onClick={() => void newSession(project)}>
                <span class="space-glyph">{projectGlyph(project)}</span>
                <span class="project-copy">
                  <b>{projectName(project)}</b>
                  <span>{project.worktree}</span>
                </span>
                <Icon name="arrow-right" size={14} />
              </button>
            )}
          </For>
          <Show when={list().length === 0}>
            <p class="notification-empty">{t("kern.noProjectsMatch")}</p>
          </Show>
        </div>
        <button class="project-add" onClick={() => void addFolder()}>
          <Icon name="plus" size={14} /> {t("kern.addProjectTitle")}…
        </button>
      </dialog>
    </Show>
  );
}

export function FullAccessDialog() {
  const presence = createPresence(fullAccessConfirm, 180);
  const modal = useModalDialog(fullAccessConfirm, () => setFullAccessConfirm(false), {
    lightDismiss: false,
  });

  return (
    <Show when={presence.mounted()}>
      <dialog
        ref={modal.ref}
        class="kern-modal dialog"
        data-state={presence.phase()}
        style={{ width: "min(470px, calc(100vw - 24px))" }}
        aria-labelledby="full-access-title"
        onCancel={modal.onCancel}
        onClose={modal.onClose}
        onPointerDown={modal.onPointerDown}
        onPointerUp={modal.onPointerUp}
      >
        <div class="dialog-head">
          <span class="dialog-icon" classList={{ danger: !neverAsk() }}>
            <Icon name="shield" size={17} />
          </span>
          <div class="dialog-copy">
            <h2 id="full-access-title">{neverAsk() ? t("kern.fullAccessOn") : t("kern.fullAccessTurnOn")}</h2>
            <p>{t("kern.fullAccessBody")}</p>
          </div>
        </div>
        <div class="dialog-body" style={{ display: "flex", "flex-direction": "column", gap: "7px" }}>
          <div class="fact-row"><Icon name="check" size={13} /> {t("kern.denyRules")}</div>
          <div class="fact-row"><Icon name="check" size={13} /> {t("kern.pathRefused")}</div>
          <div class="fact-row"><Icon name="check" size={13} /> .env, keys &amp; .ssh</div>
          <Show when={!neverAsk()}>
            <div class="fact-row" style={{ color: "var(--state-danger)" }}>
              <Icon name="alert-triangle" size={13} /> {t("settings.neverAskHint")}
            </div>
          </Show>
        </div>
        <div class="dialog-actions">
          <button class="btn small" onClick={() => setFullAccessConfirm(false)}>{t("kern.cancel")}</button>
          <button
            class="btn small"
            classList={{ danger: !neverAsk(), primary: neverAsk() }}
            onClick={async () => {
              await setFullAccess(!neverAsk());
              setFullAccessConfirm(false);
            }}
          >
            {neverAsk() ? t("kern.turnOffFullAccess") : t("kern.turnOnFullAccess")}
          </button>
        </div>
      </dialog>
    </Show>
  );
}

export function InfoWindow() {
  const presence = createPresence(() => (infoOpen() ? current() : null), 180);
  return (
    <Show when={presence.mounted() && presence.value()}>
      {(sess) => (
        <section
          class="floating info-window"
          data-state={presence.phase()}
          aria-label={t("kern.sessionInfo")}
          style={{ left: "auto", right: "18px", top: "108px", width: "360px", height: "500px" }}
        >
          <header class="floating-head">
            <span class="floating-title"><b>{t("kern.info")}</b><span>{sess().title || t("kern.session")}</span></span>
            <button class="icon-btn" onClick={() => setInfoOpen(false)} aria-label={t("kern.close")}>
              <Icon name="x" size={15} />
            </button>
          </header>
          <div class="floating-body">
            <dl class="info-grid">
              <div class="info-row"><dt>{t("kern.model")}</dt><dd>{currentModel()?.name ?? sess().model?.modelId ?? "default"}</dd></div>
              <div class="info-row"><dt>{t("kern.agent")}</dt><dd>{sess().agent ?? "build"}</dd></div>
              <div class="info-row"><dt>{t("kern.status")}</dt><dd style={{ color: "var(--state-attention)" }}>{sessionState()?.state ?? "idle"}</dd></div>
              <div class="info-row"><dt>{t("kern.tokens")}</dt><dd>{((sess().tokens.input ?? 0) + (sess().tokens.output ?? 0)).toLocaleString()}</dd></div>
              <div class="info-row"><dt>{t("kern.cost")}</dt><dd>${sess().cost.toFixed(4)}</dd></div>
              <div class="info-row"><dt>{t("kern.queue")}</dt><dd>{queue().length}</dd></div>
              <div class="info-row"><dt>{t("kern.session")}</dt><dd style={{ "font-family": "var(--font-mono)", "font-size": "10px" }}>{sess().id.slice(0, 12)}…</dd></div>
              <div class="info-row"><dt>{t("kern.directory")}</dt><dd style={{ "font-size": "10.5px" }}>{sess().directory}</dd></div>
            </dl>
            <div style={{ display: "flex", gap: "6px", "margin-top": "12px" }}>
              <button class="btn small" onClick={() => openModelPicker()}>{t("kern.changeModel")}</button>
              <button class="btn ghost small" onClick={() => openSettings("spaces")}>{t("kern.spaceSettings")}</button>
            </div>
          </div>
        </section>
      )}
    </Show>
  );
}

export function MobileTabBar() {
  const badge = () => blockingEntries().length;
  return (
    <Show when={window.innerWidth <= 819 && mobileTab() !== "chat"}>
      <nav class="mobile-tabbar" data-tour="mobile-tabbar" aria-label={t("kern.mobile")}>
        <button classList={{ active: mobileTab() === "chats" }} onClick={() => setMobileTab("chats")}>
          <Icon name="message-square" size={19} />
          <span>{t("kern.chats")}</span>
        </button>
        <button classList={{ active: mobileTab() === "inbox" }} onClick={() => setMobileTab("inbox")}>
          <span style={{ position: "relative" }}>
            <Icon name="inbox" size={19} />
            <Show when={badge() > 0}><span class="badge">{badge()}</span></Show>
          </span>
          <span>{t("kern.inbox")}</span>
        </button>
        <button classList={{ active: mobileTab() === "spaces" }} onClick={() => setMobileTab("spaces")}>
          <Icon name="folder" size={19} />
          <span>{t("kern.spaces")}</span>
        </button>
        <button classList={{ active: mobileTab() === "settings" }} onClick={() => openSettings("appearance")}>
          <Icon name="settings" size={19} />
          <span>{t("kern.settings")}</span>
        </button>
      </nav>
    </Show>
  );
}

export function MobileChats() {
  const project = () => projects().find((item) => item.id === spaceId());
  return (
    <>
      <header class="stage-header">
        <span class="space-glyph" style={{ width: "26px", height: "26px" }}>{project() ? projectGlyph(project()!) : "K"}</span>
        <div class="header-copy">
          <h1 class="header-title">{t("kern.chats")}</h1>
          <div class="header-space">
            {project()
              ? `${projectName(project()!)} · ${t("kern.chatsCount", { count: projectSessions(project()!.id).length })}`
              : t("kern.allProjects")}
          </div>
        </div>
        <div class="header-actions">
          <button
            class="icon-btn"
            onClick={() => {
              const dir = project()?.worktree ?? current()?.directory;
              if (dir) openGit(dir);
            }}
            aria-label={t("kern.git")}
            title={t("kern.git")}
          >
            <Icon name="git-branch" size={18} />
          </button>
          <button class="icon-btn" onClick={() => setMissionsOpen(true)} aria-label={t("kern.studioMissions")} title={t("kern.studioMissions")}><Icon name="target" size={18} /></button>
          <button class="icon-btn" data-tour="mobile-chats-search" onClick={() => setSpotlightOpen(true)} aria-label={t("kern.searchSessions")} title={t("kern.searchSessions")}><Icon name="search" size={18} /></button>
          <button class="icon-btn" onClick={() => setProjectPickerOpen(true)} aria-label={t("kern.newChat")} title={t("kern.newChat")}><Icon name="plus" size={18} /></button>
        </div>
      </header>
      <div class="mobile-sort">
        <span class="sidebar-sort-label">{t("kern.sort")}</span>
        <SortSwitch />
      </div>
      <div class="chat-list-view">
        <div class="chat-list-inner">
          <ChatGroups />
        </div>
      </div>
    </>
  );
}

export function MobileInbox() {
  const entries = () =>
    inbox().filter((entry) => ["needs_approval", "needs_answer", "failed", "done"].includes(entry.state.state));
  return (
    <>
      <header class="stage-header">
        <div class="header-copy">
          <h1 class="header-title">{t("kern.inbox")}</h1>
          <div class="header-space">{t("kern.inboxNeedsYouCount", { count: entries().length })}</div>
        </div>
        <div class="header-actions">
          <button class="icon-btn" onClick={() => setNotifPanelOpen(true)} aria-label={t("kern.filters")}><Icon name="filter" size={18} /></button>
        </div>
      </header>
      <div class="chat-list-view">
        <div class="chat-list-inner">
          <For each={entries().slice(0, 30)}>
            {(entry) => {
              const visual = entryVisual(entry);
              return (
              <div class="notif-row mobile-card-row">
                <span class={`notification-icon ${visual.tone}`}><Icon name={visual.icon} size={13} /></span>
                <div class="notif-row-copy">
                  <div class="notif-row-title">{entry.session.title || t("kern.untitledChat")}</div>
                  <div class="notif-row-meta">{entry.project?.name ?? entry.project?.worktree} · {visual.label}{entry.pending?.title ? ` · ${entry.pending.title}` : ""}</div>
                  <div class="notif-row-actions">
                    <Show when={entry.pending}>
                      <button class="btn primary tiny" onClick={async () => { await api.reply(entry.session.id, entry.pending!.id, "allow"); await refreshInbox(); }}>{t("kern.allow")}</button>
                      <button class="btn tiny" onClick={async () => { await api.reply(entry.session.id, entry.pending!.id, "deny"); await refreshInbox(); }}>{t("kern.deny")}</button>
                    </Show>
                    <button class="btn ghost tiny" onClick={() => void openSession(entry.session)}>{t("kern.open")}</button>
                  </div>
                </div>
              </div>
              );
            }}
          </For>
          <Show when={entries().length === 0}><p class="notification-empty">{t("kern.nothingNeedsYou")}</p></Show>
        </div>
      </div>
    </>
  );
}

export function MobileSpaces() {
  return (
    <>
      <header class="stage-header">
        <div class="header-copy">
          <h1 class="header-title">{t("kern.spaces")}</h1>
          <div class="header-space">{t("kern.projectCountLabel", { count: projects().length })}</div>
        </div>
        <div class="header-actions">
          <button class="icon-btn" onClick={() => setProjectPickerOpen(true)} aria-label={t("kern.addProjectTitle")}><Icon name="plus" size={18} /></button>
        </div>
      </header>
      <div class="chat-list-view">
        <div class="chat-list-inner">
          <For each={projects()}>
            {(project) => (
              <button
                class="project-row mobile-card-row"
                onClick={() => {
                  setSpaceId(project.id);
                  const first = projectSessions(project.id)[0];
                  if (first) void openSession(first);
                  else setMobileTab("chat");
                }}
              >
                <span class="space-glyph">{projectGlyph(project)}</span>
                <span class="project-copy"><b>{projectName(project)}</b><span>{project.worktree} · {t("kern.chatsCount", { count: projectSessions(project.id).length })}</span></span>
                <Icon name="chevron-right" size={14} />
              </button>
            )}
          </For>
        </div>
      </div>
    </>
  );
}

