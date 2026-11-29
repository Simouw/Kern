import { createSignal, For, Show } from "solid-js";
import { Portal } from "solid-js/web";
import { Icon } from "./kern/icons";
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
  exiting?: boolean;
};

const [toasts, setToasts] = createSignal<Toast[]>([]);
let sequence = 0;

export function notify(message: string, options: { tone?: ToastTone; action?: ToastAction; timeout?: number } = {}) {
  const id = ++sequence;
  const toast: Toast = {
    id,
    message,
    tone: options.tone ?? "info",
    action: options.action,
  };
  setToasts((list) => [...list.slice(-3), toast]);
  window.setTimeout(() => dismissToast(id), options.timeout ?? 4200);
  return id;
}

export function dismissToast(id: number) {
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
      <div class="toast-stack" aria-live="polite" aria-atomic="false">
        <For each={toasts()}>
          {(toast) => (
            <div
              class="toast"
              classList={{ success: toast.tone === "success", error: toast.tone === "error" }}
              data-state={toast.exiting ? "exiting" : "open"}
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
              <button class="toast-close" aria-label="Fermer la notification" onClick={() => dismissToast(toast.id)}>
                <Icon name="close" size={13} />
              </button>
            </div>
          )}
        </For>
      </div>
    </Portal>
  );
}
