import { createSignal, For, Show } from "solid-js";
import { Portal } from "solid-js/web";
import { Icon } from "./kern/icons";
import { t } from "./kern/store";
import { kernMotion } from "./kern/themePrefs";

export type ToastTone = "info" | "success" | "error";

type ToastAction = {
  label: string;
  run: () => void;
};

type Toast = {
  id: number;
  message: string;
  tone: ToastTone;
  action?: ToastAction;
  timeoutMs: number;
  timer?: number;
  paused?: boolean;
  exiting?: boolean;
};

const [toasts, setToasts] = createSignal<Toast[]>([]);
let sequence = 0;

function scheduleToastDismiss(id: number, delay: number) {
  const timer = window.setTimeout(() => dismissToast(id), delay);
  setToasts((list) => list.map((item) => (item.id === id ? { ...item, timer } : item)));
}

function pauseToastDismiss(id: number) {
  const found = toasts().find((item) => item.id === id);
  if (!found || found.paused) return;
  if (found.timer) window.clearTimeout(found.timer);
  setToasts((list) => list.map((item) => (item.id === id ? { ...item, timer: undefined, paused: true } : item)));
}

function resumeToastDismiss(id: number) {
  const found = toasts().find((item) => item.id === id);
  if (!found || !found.paused || found.exiting) return;
  setToasts((list) => list.map((item) => (item.id === id ? { ...item, paused: false } : item)));
  scheduleToastDismiss(id, Math.max(1600, Math.round(found.timeoutMs * 0.55)));
}

export function notify(message: string, options: { tone?: ToastTone; action?: ToastAction; timeout?: number } = {}) {
  const id = ++sequence;
  const timeoutMs = options.timeout ?? 4200;
  const toast: Toast = {
    id,
    message,
    tone: options.tone ?? "info",
    action: options.action,
    timeoutMs,
  };
  setToasts((list) => [...list.slice(-3), toast]);
  scheduleToastDismiss(id, timeoutMs);
  return id;
}

export function dismissToast(id: number) {
  const found = toasts().find((item) => item.id === id);
  if (found?.timer) window.clearTimeout(found.timer);
  const exitMs = kernMotion() === "off" ? 0 : 180;
  if (exitMs === 0) {
    setToasts((list) => list.filter((toast) => toast.id !== id));
    return;
  }
  setToasts((list) =>
    list.map((toast) => (toast.id === id ? { ...toast, exiting: true } : toast)),
  );
  window.setTimeout(() => {
    setToasts((list) => list.filter((toast) => toast.id !== id));
  }, exitMs);
}

export function ToastStack() {
  return (
    <Portal>
      <div class="toast-stack" role="region" aria-label={t("kern.inbox")} aria-live="polite" aria-atomic="false">
        <For each={toasts()}>
          {(toast) => (
            <div
              class="toast"
              classList={{ success: toast.tone === "success", error: toast.tone === "error" }}
              data-state={toast.exiting ? "exiting" : "open"}
              onMouseEnter={() => pauseToastDismiss(toast.id)}
              onMouseLeave={() => resumeToastDismiss(toast.id)}
              onFocusIn={() => pauseToastDismiss(toast.id)}
              onFocusOut={() => resumeToastDismiss(toast.id)}
            >
              <span class="toast-icon" aria-hidden="true">
                <Icon
                  name={toast.tone === "success" ? "check-circle" : toast.tone === "error" ? "x-circle" : "info"}
                  size={15}
                />
              </span>
              <p class="toast-message">{toast.message}</p>
              <Show when={toast.action}>
                {(action) => (
                  <button
                    type="button"
                    class="toast-action"
                    onClick={() => {
                      action().run();
                      dismissToast(toast.id);
                    }}
                  >
                    {action().label}
                  </button>
                )}
              </Show>
              <button
                type="button"
                class="toast-close"
                aria-label={t("common.dismissNotification")}
                onClick={() => dismissToast(toast.id)}
              >
                <Icon name="close" size={13} />
              </button>
            </div>
          )}
        </For>
      </div>
    </Portal>
  );
}
