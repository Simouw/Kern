import { For, Show, createEffect, createSignal, onCleanup } from "solid-js";
import type { InboxEntry } from "../api";
import { api } from "../api";
import { notify } from "../toast";
import { createPresence } from "./effects";
import { Icon } from "./icons";
import {
  activeInboxEntries,
  blockingEntries,
  desktopNotifications,
  disableDesktopNotifications,
  dismissAllNotifications,
  dismissInboxEntry,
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
  t,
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
  return entry.project?.name ?? entry.project?.worktree?.split(/[\\/]/).filter(Boolean).pop() ?? t("kern.project");
}

function stateInfo(entry: InboxEntry) {
  const state = entry.state.state;
  if (state === "needs_approval") return { label: t("kern.needsApproval"), icon: "shield" as const, tone: "attention" };
  if (state === "needs_answer") return { label: t("kern.needsAnswer"), icon: "info" as const, tone: "attention" };
  if (state === "failed") return { label: t("kern.failed"), icon: "alert-triangle" as const, tone: "failed" };
  if (state === "working") return { label: t("kern.working"), icon: "pencil" as const, tone: "working" };
  if (state === "done") return { label: t("kern.readyToReview"), icon: "circle-check" as const, tone: "done" };
  return { label: t("kern.idle"), icon: "circle" as const, tone: "idle" };
}

function detail(entry: InboxEntry) {
  if (entry.pending) return entry.pending.title || entry.pending.pattern;
  if (entry.state.currentAction) return entry.state.currentAction;
  if (entry.state.state === "done") return t("kern.turnComplete");
  if (entry.state.state === "failed") return entry.state.lastOutcome || t("kern.runFailed");
  return entry.session.title || t("kern.untitledChat");
}

function time(entry: InboxEntry) {
  return age(entry.state.since || entry.session.timeUpdated);
}

export default function Notifications() {
  const [focusIdx, setFocusIdx] = createSignal(0);
  const visible = () => activeInboxEntries();
  const blocking = () => blockingEntries();
  const activeEntries = () => visible().filter((entry) => entry.state.state !== "idle");
  const stackEntries = () => (blocking().length > 0 ? blocking() : activeEntries()).slice(0, 3);
  const filtered = () => {
    if (notifFilter() === "needs") return blocking();
    if (notifFilter() === "working") return visible().filter((entry) => entry.state.state === "working");
    if (notifFilter() === "review") return visible().filter((entry) => entry.state.state === "done");
    return visible();
  };
  const dismissableCount = () =>
    visible().filter((entry) => !["needs_approval", "needs_answer", "working"].includes(entry.state.state)).length;

  async function allow(entry: InboxEntry) {
    if (!entry.pending) {
      void openSession(entry.session);
      return;
    }
    try {
      await api.reply(entry.session.id, entry.pending.id, "allow");
      await refreshInbox();
      notify(t("kern.approved"), { tone: "success", timeout: 1800 });
    } catch (cause) {
      notify(String(cause), { tone: "error" });
    }
  }

  async function deny(entry: InboxEntry) {
    if (!entry.pending) return;
    try {
      await api.reply(entry.session.id, entry.pending.id, "deny");
      await refreshInbox();
      notify(t("kern.denied"), { tone: "info", timeout: 1600 });
    } catch (cause) {
      notify(String(cause), { tone: "error" });
    }
  }

  async function dismissOne(entry: InboxEntry) {
    await dismissInboxEntry(entry.session.id);
    setFocusIdx((i) => Math.max(0, Math.min(i, filtered().length - 2)));
  }

  async function clearAllInfo() {
    const count = await dismissAllNotifications();
    if (count > 0) notify(t("kern.dismissedCount", { count }), { tone: "info", timeout: 1800 });
  }

  function open(entry: InboxEntry) {
    setNotificationsOpen(false);
    setNotifPanelOpen(false);
    void openSession(entry.session);
  }

  createEffect(() => {
    if (!notifPanelOpen()) return;
    setFocusIdx((i) => Math.max(0, Math.min(i, Math.max(0, filtered().length - 1))));
    const onKey = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;
      if (target && ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName)) return;
      const list = filtered();
      if (!list.length) return;
      const currentEntry = list[Math.min(focusIdx(), list.length - 1)];
      if (event.key === "j" || event.key === "ArrowDown") {
        event.preventDefault();
        setFocusIdx((i) => (i + 1) % list.length);
      } else if (event.key === "k" || event.key === "ArrowUp") {
        event.preventDefault();
        setFocusIdx((i) => (i - 1 + list.length) % list.length);
      } else if (event.key === "Enter" && currentEntry) {
        event.preventDefault();
        open(currentEntry);
      } else if (event.key.toLowerCase() === "a" && currentEntry?.pending) {
        event.preventDefault();
        void allow(currentEntry);
      } else if (event.key.toLowerCase() === "d" && currentEntry?.pending) {
        event.preventDefault();
        void deny(currentEntry);
      } else if (event.key.toLowerCase() === "x" && currentEntry && currentEntry.state.state !== "working") {
        event.preventDefault();
        void dismissOne(currentEntry);
      }
    };
    window.addEventListener("keydown", onKey);
    onCleanup(() => window.removeEventListener("keydown", onKey));
  });

  const stackPresence = createPresence(notificationsOpen, 170);
  const panelPresence = createPresence(notifPanelOpen, 190);

  return (
    <>
      <Show when={!notificationsOpen() && blocking().length > 0}>
        <button class="notification-pill bell-wave-anchor attention" onClick={() => setNotificationsOpen(true)} aria-label={t("kern.openNotifications")}>
          <Icon name="bell" size={14} />
          <span class="notification-pill-count">{blocking().length}</span>
          <span>{t("kern.needsYou")}</span>
        </button>
      </Show>

      <Show when={stackPresence.mounted()}>
        <div class="notification-stack shell-inbox-pop" data-state={stackPresence.phase()} role="status" aria-live="polite">
          <div class="notification-stack-head">
            <span class="inbox-pop-title">
              {t("kern.inbox")}
              <Show when={stackEntries().length > 0}>
                <b>{stackEntries().length}</b>
              </Show>
            </span>
            <Show when={dismissableCount() > 0}>
              <button class="btn ghost tiny" style={{ "margin-left": "auto", "margin-right": "2px" }} onClick={() => void clearAllInfo()}>
                {t("kern.clearInfo", { count: dismissableCount() })}
              </button>
            </Show>
            <button
              class="icon-btn"
              style={dismissableCount() === 0 ? { "margin-left": "auto" } : undefined}
              onClick={() => setNotificationsOpen(false)}
              aria-label={t("kern.hideNotifications")}
            >
              <Icon name="x" size={14} />
            </button>
          </div>
          <div class="inbox-pop-list">
            <Show when={stackEntries().length > 0} fallback={<div class="notification-empty">{t("kern.allClear")}</div>}>
              <For each={stackEntries()}>
                {(entry) => {
                  const info = stateInfo(entry);
                  return (
                    <div
                      class={`inbox-pop-row ${info.tone}`}
                      onClick={() => !entry.pending && open(entry)}
                    >
                      <span class={`notification-icon compact ${info.tone}`}>
                        <Icon name={info.icon} size={12} />
                      </span>
                      <div class="inbox-pop-main">
                        <div class="inbox-pop-line1">
                          <span class="inbox-pop-heading">{entry.session.title || t("kern.untitledChat")}</span>
                          <span class="inbox-pop-meta">
                            {projectName(entry)} · {time(entry)}
                          </span>
                        </div>
                        <div class="inbox-pop-line2">
                          <span class="inbox-pop-detail">{info.label} · {detail(entry)}</span>
                        </div>
                        <Show when={entry.pending}>
                          <div class="inbox-pop-pending" onClick={(e) => e.stopPropagation()}>
                            <button class="btn primary tiny" onClick={() => void allow(entry)}>{t("kern.allow")}</button>
                            <button class="btn tiny" onClick={() => void deny(entry)}>{t("kern.deny")}</button>
                            <button class="btn ghost tiny" onClick={() => open(entry)}>{t("kern.open")}</button>
                          </div>
                        </Show>
                      </div>
                      <Show when={!entry.pending}>
                        <div class="inbox-pop-actions" onClick={(e) => e.stopPropagation()}>
                          <Show when={entry.state.state !== "working"}>
                            <button
                              class="icon-btn"
                              title={t("kern.dismiss")}
                              aria-label={t("kern.dismissNotification")}
                              onClick={() => void dismissOne(entry)}
                            >
                              <Icon name="x" size={12} />
                            </button>
                          </Show>
                        </div>
                      </Show>
                    </div>
                  );
                }}
              </For>
            </Show>
          </div>
          <button class="notification-view-all" onClick={() => { setNotifPanelOpen(true); setNotificationsOpen(false); }}>
            <Icon name="bell" size={12} /> View all ({visible().length})
          </button>
        </div>
      </Show>

      <Show when={panelPresence.mounted()}>
        <div class="menu-scrim" data-state={panelPresence.phase()} onClick={() => setNotifPanelOpen(false)} />
        <aside class="notif-panel" data-state={panelPresence.phase()} aria-label={t("kern.notifications")}>
          <div class="notif-panel-head">
            <h3>{t("kern.notifications")}</h3>
            <span style={{ "margin-left": "auto", color: "var(--text-tertiary)", "font-size": "10.5px" }}>
              {t("kern.itemCount", { count: filtered().length })}
            </span>
            <button class="icon-btn" onClick={() => setNotifPanelOpen(false)} aria-label={t("kern.close")}>
              <Icon name="x" size={15} />
            </button>
          </div>
          <div class="notif-filters">
            <For each={[["needs", t("kern.needsYou")], ["working", t("kern.working")], ["review", t("kern.filterReview")], ["all", t("kern.filterAll")]] as const}>
              {([id, label]) => (
                <button class="notif-filter" classList={{ active: notifFilter() === id }} onClick={() => setNotifFilter(id)}>
                  {label}
                </button>
              )}
            </For>
          </div>
          <div class="notif-toolbar">
            <Show when={dismissableCount() > 0}>
              <button class="btn ghost tiny" onClick={() => void clearAllInfo()}>
                <Icon name="check" size={11} /> Dismiss all info ({dismissableCount()})
              </button>
            </Show>
            <span class="notif-k-hint">
              <kbd class="kbd">J</kbd>/<kbd class="kbd">K</kbd> · <kbd class="kbd">X</kbd> {t("kern.dismissAction")} · <kbd class="kbd">↵</kbd> {t("kern.openAction")}
            </span>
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
                ? t("kern.desktopAlertsOn")
                : notificationPermission() === "denied"
                  ? t("kern.desktopAlertsBlocked")
                  : t("kern.enableDesktopAlerts")}
            </span>
          </button>
          <div class="notif-list">
            <Show when={filtered().length > 0} fallback={<p class="notification-empty">{t("kern.nothingHere")}</p>}>
              <For each={filtered()}>
                {(entry, idx) => {
                  const info = stateInfo(entry);
                  return (
                    <div
                      class="notif-row"
                      classList={{ "triage-focus": idx() === focusIdx() }}
                      onMouseEnter={() => setFocusIdx(idx())}
                    >
                      <span class={`notification-icon ${info.tone}`}><Icon name={info.icon} size={13} /></span>
                      <div class="notif-row-copy">
                        <div class="notif-row-title">{entry.session.title || t("kern.untitledChat")}</div>
                        <div class="notif-row-meta">
                          {projectName(entry)} · {detail(entry)}
                        </div>
                        <div class="notif-row-actions">
                          <Show when={entry.pending}>
                            <button class="btn primary tiny" onClick={() => void allow(entry)}>{t("kern.allow")}</button>
                            <button class="btn tiny" onClick={() => void deny(entry)}>{t("kern.deny")}</button>
                          </Show>
                          <button class="btn ghost tiny" onClick={() => open(entry)}>{t("kern.open")}</button>
                          <Show when={!entry.pending && entry.state.state !== "working"}>
                            <button class="btn ghost tiny" onClick={() => void dismissOne(entry)}>
                              Dismiss
                            </button>
                          </Show>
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
