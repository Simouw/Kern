import { For, Show, createSignal } from "solid-js";
import type { InboxEntry } from "../api";
import { api } from "../api";
import { notify } from "../toast";
import { Icon } from "./icons";
import {
  blockingEntries,
  desktopNotifications,
  disableDesktopNotifications,
  enableDesktopNotifications,
  notificationPermission,
  inbox,
  notifFilter,
  notifPanelOpen,
  notificationsOpen,
  openSession,
  refreshInbox,
  setNotifFilter,
  setNotifPanelOpen,
  setNotificationsOpen,
} from "./store";

function age(since: number) {
  const delta = Math.max(0, Date.now() - since);
  const minute = 60_000;
  const hour = 60 * minute;
  const day = 24 * hour;
  if (delta < minute) return "now";
  if (delta < hour) return `${Math.floor(delta / minute)}m`;
  if (delta < day) return `${Math.floor(delta / hour)}h`;
  return `${Math.floor(delta / day)}d`;
}

function projectName(entry: InboxEntry) {
  return entry.project?.name ?? entry.project?.worktree?.split(/[\\/]/).filter(Boolean).pop() ?? "Project";
}

function stateInfo(entry: InboxEntry) {
  const state = entry.state.state;
  if (state === "needs_approval") return { label: "Needs approval", icon: "shield" as const, tone: "attention" };
  if (state === "needs_answer") return { label: "Needs answer", icon: "info" as const, tone: "attention" };
  if (state === "failed") return { label: "Failed", icon: "alert-triangle" as const, tone: "failed" };
  if (state === "working") return { label: "Working", icon: "pencil" as const, tone: "working" };
  if (state === "done") return { label: "Ready to review", icon: "circle-check" as const, tone: "done" };
  return { label: "Idle", icon: "circle" as const, tone: "idle" };
}

function detail(entry: InboxEntry) {
  if (entry.pending) return entry.pending.title || entry.pending.pattern;
  if (entry.state.currentAction) return entry.state.currentAction;
  if (entry.state.state === "done") return "Turn complete — review the changes";
  if (entry.state.state === "failed") return entry.state.lastOutcome || "The last run failed";
  return entry.session.title || "Untitled chat";
}

function time(entry: InboxEntry) {
  return age(entry.state.since || entry.session.timeUpdated);
}

export default function Notifications() {
  const [dismissed, setDismissed] = createSignal<string[]>([]);
  const visible = () => inbox().filter((entry) => !dismissed().includes(entry.session.id));
  const blocking = () => visible().filter((entry) => ["needs_approval", "needs_answer", "failed"].includes(entry.state.state));
  const activeEntries = () => visible().filter((entry) => entry.state.state !== "idle");
  const stackEntries = () => (blocking().length > 0 ? blocking() : activeEntries()).slice(0, 3);
  const filtered = () => {
    if (notifFilter() === "needs") return blocking();
    if (notifFilter() === "working") return visible().filter((entry) => entry.state.state === "working");
    if (notifFilter() === "review") return visible().filter((entry) => entry.state.state === "done");
    return visible();
  };

  async function allow(entry: InboxEntry) {
    if (!entry.pending) {
      void openSession(entry.session);
      return;
    }
    try {
      await api.reply(entry.session.id, entry.pending.id, "allow");
      await refreshInbox();
      notify("Approved. Running the command.", { tone: "success", timeout: 1800 });
    } catch (cause) {
      notify(String(cause), { tone: "error" });
    }
  }

  async function deny(entry: InboxEntry) {
    if (!entry.pending) return;
    try {
      await api.reply(entry.session.id, entry.pending.id, "deny");
      await refreshInbox();
      notify("Denied.", { tone: "info", timeout: 1600 });
    } catch (cause) {
      notify(String(cause), { tone: "error" });
    }
  }

  function open(entry: InboxEntry) {
    setNotificationsOpen(false);
    setNotifPanelOpen(false);
    void openSession(entry.session);
  }

  return (
    <>
      <Show when={!notificationsOpen() && blocking().length > 0}>
        <button class="notification-pill" onClick={() => setNotificationsOpen(true)} aria-label="Open notifications">
          <Icon name="bell" size={14} />
          <span class="notification-pill-count">{blocking().length}</span>
          <span>Needs you</span>
        </button>
      </Show>

      <Show when={notificationsOpen()}>
        <div class="notification-stack" role="status" aria-live="polite">
          <div class="notification-stack-head">
            <span>Notifications</span>
            <button class="icon-btn" onClick={() => setNotificationsOpen(false)} aria-label="Hide notifications">
              <Icon name="x" size={14} />
            </button>
          </div>
          <Show when={stackEntries().length > 0} fallback={<div class="notification-empty">Nothing here yet.</div>}>
            <For each={stackEntries()}>
              {(entry) => {
                const info = stateInfo(entry);
                return (
                  <div class={`notification-card ${info.tone}`}>
                    <div class="notification-top">
                      <span class="notification-icon">
                        <Icon name={info.icon} size={13} />
                      </span>
                      <span>{info.label}</span>
                      <span class="space">
                        {projectName(entry)} · {time(entry)}
                      </span>
                    </div>
                    <div class="notification-title">{entry.session.title || "Untitled chat"}</div>
                    <div class="notification-copy">{detail(entry)}</div>
                    <div class="notification-actions">
                      <Show when={entry.pending}>
                        <button class="btn primary tiny" onClick={() => void allow(entry)}>Allow</button>
                        <button class="btn tiny" onClick={() => void deny(entry)}>Deny</button>
                      </Show>
                      <button class="btn tiny" onClick={() => open(entry)}>Open</button>
                      <button class="close" onClick={() => setDismissed((list) => [...list, entry.session.id])}>
                        Dismiss
                      </button>
                    </div>
                  </div>
                );
              }}
            </For>
          </Show>
          <button class="notification-view-all" onClick={() => { setNotifPanelOpen(true); setNotificationsOpen(false); }}>
            <Icon name="bell" size={13} /> View all ({visible().length})
          </button>
        </div>
      </Show>

      <Show when={notifPanelOpen()}>
        <div class="menu-scrim" onClick={() => setNotifPanelOpen(false)} />
        <aside class="notif-panel" aria-label="Notifications">
          <div class="notif-panel-head">
            <h3>Notifications</h3>
            <span style={{ "margin-left": "auto", color: "var(--text-tertiary)", "font-size": "10.5px" }}>
              {filtered().length} items
            </span>
            <button class="icon-btn" onClick={() => setNotifPanelOpen(false)} aria-label="Close">
              <Icon name="x" size={15} />
            </button>
          </div>
          <div class="notif-filters">
            <For each={[["needs", "Needs you"], ["working", "Working"], ["review", "To review"], ["all", "All"]] as const}>
              {([id, label]) => (
                <button class="notif-filter" classList={{ active: notifFilter() === id }} onClick={() => setNotifFilter(id)}>
                  {label}
                </button>
              )}
            </For>
          </div>
          <button
            class="desktop-notify-toggle"
            onClick={() => {
              if (desktopNotifications()) disableDesktopNotifications();
              else void enableDesktopNotifications();
            }}
          >
            <Icon name="bell" size={13} />
            <span>
              {desktopNotifications()
                ? "Desktop alerts on"
                : notificationPermission() === "denied"
                  ? "Desktop alerts blocked by the browser"
                  : "Enable desktop alerts"}
            </span>
          </button>
          <div class="notif-list">
            <Show when={filtered().length > 0} fallback={<p class="notification-empty">Nothing here.</p>}>
              <For each={filtered()}>
                {(entry) => {
                  const info = stateInfo(entry);
                  return (
                    <div class="notif-row">
                      <span class="notification-icon"><Icon name={info.icon} size={13} /></span>
                      <div class="notif-row-copy">
                        <div class="notif-row-title">{entry.session.title || "Untitled chat"}</div>
                        <div class="notif-row-meta">
                          {projectName(entry)} · {detail(entry)}
                        </div>
                        <div class="notif-row-actions">
                          <Show when={entry.pending}>
                            <button class="btn primary tiny" onClick={() => void allow(entry)}>Allow</button>
                            <button class="btn tiny" onClick={() => void deny(entry)}>Deny</button>
                          </Show>
                          <button class="btn ghost tiny" onClick={() => open(entry)}>Open</button>
                        </div>
                      </div>
                    </div>
                  );
                }}
              </For>
            </Show>
          </div>
        </aside>
      </Show>
    </>
  );
}
