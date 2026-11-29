import { For, Show, createSignal } from "solid-js";
import type { InboxEntry } from "../api";
import { api } from "../api";
import { askText } from "../dialog";
import { createPresence } from "./effects";
import { Icon, KernMark } from "./icons";
import { ChatGroups, SortSwitch, projectGlyph, projectName } from "./Sidebar";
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
  onboarding,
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
  setOnboarding,
  setProjectPickerOpen,
  setSpaceId,
  setSpotlightOpen,
  spaceId,
  unlock,
  projectSessions,
  newSession,
} from "./store";

function entryVisual(entry: InboxEntry): { icon: string; tone: string; label: string } {
  if (entry.pending) return { icon: "shield", tone: "attention", label: "Needs approval" };
  switch (entry.state.state) {
    case "needs_answer":
      return { icon: "info", tone: "attention", label: "Needs answer" };
    case "failed":
      return { icon: "alert-triangle", tone: "failed", label: "Failed" };
    case "working":
      return { icon: "pencil", tone: "working", label: "Working" };
    case "done":
      return { icon: "circle-check", tone: "success", label: "Ready to review" };
    default:
      return { icon: "circle-dot", tone: "idle", label: "Idle" };
  }
}

export function TokenGate() {
  const [value, setValue] = createSignal("");
  return (
    <div class="unlock">
      <div class="unlock-card">
        <KernMark size={64} />
        <h1>Kern</h1>
        <p>Enter the token printed by the local server. It never leaves this machine.</p>
        <div class="unlock-input">
          <input
            placeholder="Paste token"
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
        const selected = await tauri.dialog.open({ directory: true, multiple: false, title: "Add project" });
        if (typeof selected === "string" && selected) {
          await openProject(selected);
          return;
        }
      } catch {
        /* fall back to text */
      }
    }
    const path = await askText({
      title: "Add project",
      message: "Paste the absolute path of a folder. Kern works in the real workspace.",
      label: "Folder path",
      placeholder: "~/code/project",
      confirmLabel: "Add project",
    });
    if (path) await openProject(path);
  }

  const presence = createPresence(projectPickerOpen, 180);

  return (
    <Show when={presence.mounted()}>
      <div class="overlay-center" data-state={presence.phase()} onClick={() => setProjectPickerOpen(false)}>
        <div class="dialog project-picker" data-state={presence.phase()} onClick={(event) => event.stopPropagation()}>
          <div class="dialog-head">
            <span class="dialog-icon" style={{ color: "var(--text-secondary)" }}>
              <Icon name="folder" size={17} />
            </span>
            <div class="dialog-copy">
              <h3>New chat</h3>
              <p>Choose a Space to start a chat. A Space is a real project folder.</p>
            </div>
            <button class="icon-btn" onClick={() => setProjectPickerOpen(false)} aria-label="Close">
              <Icon name="x" size={15} />
            </button>
          </div>
          <div class="dialog-body">
            <div class="model-search" style={{ margin: "0 0 8px" }}>
              <Icon name="search" size={14} />
              <input placeholder="Search projects…" value={query()} onInput={(event) => setQuery(event.currentTarget.value)} />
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
              <p class="notification-empty">No projects match.</p>
            </Show>
          </div>
          <button class="project-add" onClick={() => void addFolder()}>
            <Icon name="plus" size={14} /> Add project folder…
          </button>
        </div>
      </div>
    </Show>
  );
}

export function Onboarding() {
  const [step, setStep] = createSignal(0);
  const presence = createPresence(onboarding, 200);
  return (
    <Show when={presence.mounted()}>
      <div class="onboarding" data-state={presence.phase()}>
        <div class="onboarding-card" data-state={presence.phase()}>
          <div class="onboarding-head">
            <KernMark size={44} />
            <div style={{ flex: 1 }}>
              <h2>Welcome to Kern.</h2>
              <p>Three steps to your first agent run.</p>
            </div>
            <button class="btn ghost small" onClick={() => setOnboarding(false)}>Skip</button>
          </div>
          <div class="onboarding-steps">
            <button class="onboarding-step" classList={{ done: step() > 0 }} onClick={() => { setStep(1); setOnboarding(false); openSettings("connection"); }}>
              <span class="step-num">{step() > 0 ? <Icon name="check" size={13} /> : "01"}</span>
              <b>Connect a provider</b>
              <span>Use OpenCode Console or an API key. Your key stays local.</span>
              <span class="step-action">Connect a provider →</span>
            </button>
            <button class="onboarding-step" classList={{ done: step() > 1 }} onClick={() => { setStep(2); setOnboarding(false); setProjectPickerOpen(true); }}>
              <span class="step-num">{step() > 1 ? <Icon name="check" size={13} /> : "02"}</span>
              <b>Add a project</b>
              <span>Pick a real folder. Kern works directly in your workspace.</span>
              <span class="step-action">Add project →</span>
            </button>
            <button class="onboarding-step" classList={{ done: step() > 2 }} onClick={() => { setStep(3); setOnboarding(false); if (!current()) setProjectPickerOpen(true); }}>
              <span class="step-num">{step() > 2 ? <Icon name="check" size={13} /> : "03"}</span>
              <b>Start a chat</b>
              <span>Describe a task. Kern reads, edits and verifies.</span>
              <span class="step-action">Start a chat →</span>
            </button>
          </div>
          <div class="onboarding-foot">
            <div class="progress"><span style={{ width: `${(step() / 3) * 100}%` }} /></div>
            <span style={{ color: "var(--text-tertiary)", "font-size": "10.5px" }}>{step()}/3</span>
          </div>
        </div>
      </div>
    </Show>
  );
}

export function FullAccessDialog() {
  const presence = createPresence(fullAccessConfirm, 180);
  return (
    <Show when={presence.mounted()}>
      <div class="overlay-center" data-state={presence.phase()} onClick={() => setFullAccessConfirm(false)}>
        <div class="dialog" data-state={presence.phase()} style={{ width: "min(470px,100%)" }} onClick={(event) => event.stopPropagation()}>
          <div class="dialog-head">
            <span class="dialog-icon" classList={{ danger: !neverAsk() }}>
              <Icon name="shield" size={17} />
            </span>
            <div class="dialog-copy">
              <h3>{neverAsk() ? "Full Access is on" : "Turn on Full Access?"}</h3>
              <p>
                {neverAsk()
                  ? "Kern runs every sensitive action without asking across all Spaces. Deny rules, confinement and secret-file protection still apply."
                  : "Kern will run every sensitive action without asking, across all Spaces. Deny rules, workspace confinement and secret-file protection still apply."}
              </p>
            </div>
          </div>
          <div class="dialog-body" style={{ display: "flex", "flex-direction": "column", gap: "7px" }}>
            <div class="fact-row"><Icon name="check" size={13} /> Deny rules still take precedence.</div>
            <div class="fact-row"><Icon name="check" size={13} /> Paths outside the workspace are refused.</div>
            <div class="fact-row"><Icon name="check" size={13} /> .env, keys and .ssh stay protected.</div>
            <Show when={!neverAsk()}>
              <div class="fact-row" style={{ color: "var(--state-danger)" }}>
                <Icon name="alert-triangle" size={13} /> You can turn it off at any time in Settings → Permissions.
              </div>
            </Show>
          </div>
          <div class="dialog-actions">
            <button class="btn small" onClick={() => setFullAccessConfirm(false)}>Cancel</button>
            <button
              class="btn small"
              classList={{ danger: !neverAsk(), primary: neverAsk() }}
              onClick={async () => {
                await setFullAccess(!neverAsk());
                setFullAccessConfirm(false);
              }}
            >
              {neverAsk() ? "Turn off Full Access" : "Turn on Full Access"}
            </button>
          </div>
        </div>
      </div>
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
          aria-label="Session info"
          style={{ left: "auto", right: "18px", top: "108px", width: "360px", height: "500px" }}
        >
          <header class="floating-head">
            <span class="floating-title"><b>Info</b><span>{sess().title || "Session"}</span></span>
            <button class="icon-btn" onClick={() => setInfoOpen(false)} aria-label="Close">
              <Icon name="x" size={15} />
            </button>
          </header>
          <div class="floating-body">
            <dl class="info-grid">
              <div class="info-row"><dt>Model</dt><dd>{currentModel()?.name ?? sess().model?.modelId ?? "default"}</dd></div>
              <div class="info-row"><dt>Agent</dt><dd>{sess().agent ?? "build"}</dd></div>
              <div class="info-row"><dt>Status</dt><dd style={{ color: "var(--state-attention)" }}>{sessionState()?.state ?? "idle"}</dd></div>
              <div class="info-row"><dt>Tokens</dt><dd>{((sess().tokens.input ?? 0) + (sess().tokens.output ?? 0)).toLocaleString()}</dd></div>
              <div class="info-row"><dt>Cost</dt><dd>${sess().cost.toFixed(4)}</dd></div>
              <div class="info-row"><dt>Queue</dt><dd>{queue().length}</dd></div>
              <div class="info-row"><dt>Session</dt><dd style={{ "font-family": "var(--font-mono)", "font-size": "10px" }}>{sess().id.slice(0, 12)}…</dd></div>
              <div class="info-row"><dt>Directory</dt><dd style={{ "font-size": "10.5px" }}>{sess().directory}</dd></div>
            </dl>
            <div style={{ display: "flex", gap: "6px", "margin-top": "12px" }}>
              <button class="btn small" onClick={() => openModelPicker()}>Change model</button>
              <button class="btn ghost small" onClick={() => openSettings("spaces")}>Space settings</button>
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
      <nav class="mobile-tabbar" aria-label="Mobile">
        <button classList={{ active: mobileTab() === "chats" }} onClick={() => setMobileTab("chats")}>
          <Icon name="message-square" size={19} />
          <span>Chats</span>
        </button>
        <button classList={{ active: mobileTab() === "inbox" }} onClick={() => setMobileTab("inbox")}>
          <span style={{ position: "relative" }}>
            <Icon name="inbox" size={19} />
            <Show when={badge() > 0}><span class="badge">{badge()}</span></Show>
          </span>
          <span>Inbox</span>
        </button>
        <button classList={{ active: mobileTab() === "spaces" }} onClick={() => setMobileTab("spaces")}>
          <Icon name="folder" size={19} />
          <span>Spaces</span>
        </button>
        <button classList={{ active: mobileTab() === "settings" }} onClick={() => openSettings("appearance")}>
          <Icon name="settings" size={19} />
          <span>Settings</span>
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
          <div class="header-title">Chats</div>
          <div class="header-space">{project() ? `${projectName(project()!)} · ${projectSessions(project()!.id).length} chats` : "All projects"}</div>
        </div>
        <div class="header-actions">
          <button class="icon-btn" onClick={() => setMissionsOpen(true)} aria-label="Studio missions"><Icon name="target" size={18} /></button>
          <button class="icon-btn" onClick={() => setSpotlightOpen(true)} aria-label="Search"><Icon name="search" size={18} /></button>
          <button class="icon-btn" onClick={() => setProjectPickerOpen(true)} aria-label="New chat"><Icon name="plus" size={18} /></button>
        </div>
      </header>
      <div class="mobile-sort">
        <span class="sidebar-sort-label">Sort</span>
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
          <div class="header-title">Inbox</div>
          <div class="header-space">{entries().length} items · needs you</div>
        </div>
        <div class="header-actions">
          <button class="icon-btn" onClick={() => setNotifPanelOpen(true)} aria-label="Filters"><Icon name="filter" size={18} /></button>
        </div>
      </header>
      <div class="chat-list-view">
        <div class="chat-list-inner">
          <For each={entries().slice(0, 30)}>
            {(entry) => {
              const visual = entryVisual(entry);
              return (
              <div class="notif-row" style={{ background: "rgba(255,255,255,.025)", border: "1px solid var(--border-faint)", "margin-bottom": "8px", "border-radius": "14px" }}>
                <span class={`notification-icon ${visual.tone}`}><Icon name={visual.icon} size={13} /></span>
                <div class="notif-row-copy">
                  <div class="notif-row-title">{entry.session.title || "Untitled chat"}</div>
                  <div class="notif-row-meta">{entry.project?.name ?? entry.project?.worktree} · {visual.label}{entry.pending?.title ? ` · ${entry.pending.title}` : ""}</div>
                  <div class="notif-row-actions">
                    <Show when={entry.pending}>
                      <button class="btn primary tiny" onClick={async () => { await api.reply(entry.session.id, entry.pending!.id, "allow"); await refreshInbox(); }}>Allow</button>
                      <button class="btn tiny" onClick={async () => { await api.reply(entry.session.id, entry.pending!.id, "deny"); await refreshInbox(); }}>Deny</button>
                    </Show>
                    <button class="btn ghost tiny" onClick={() => void openSession(entry.session)}>Open</button>
                  </div>
                </div>
              </div>
              );
            }}
          </For>
          <Show when={entries().length === 0}><p class="notification-empty">Nothing needs you.</p></Show>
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
          <div class="header-title">Spaces</div>
          <div class="header-space">{projects().length} projects</div>
        </div>
        <div class="header-actions">
          <button class="icon-btn" onClick={() => setProjectPickerOpen(true)} aria-label="Add project"><Icon name="plus" size={18} /></button>
        </div>
      </header>
      <div class="chat-list-view">
        <div class="chat-list-inner">
          <For each={projects()}>
            {(project) => (
              <button
                class="project-row"
                style={{ background: "rgba(255,255,255,.025)", border: "1px solid var(--border-faint)", "margin-bottom": "8px" }}
                onClick={() => {
                  setSpaceId(project.id);
                  const first = projectSessions(project.id)[0];
                  if (first) void openSession(first);
                  else setMobileTab("chat");
                }}
              >
                <span class="space-glyph">{projectGlyph(project)}</span>
                <span class="project-copy"><b>{projectName(project)}</b><span>{project.worktree} · {projectSessions(project.id).length} chats</span></span>
                <Icon name="chevron-right" size={14} />
              </button>
            )}
          </For>
        </div>
      </div>
    </>
  );
}

