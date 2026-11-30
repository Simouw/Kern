import { createEffect, createSignal, Show } from "solid-js";
import { Portal } from "solid-js/web";
import { createPresence } from "./kern/effects";
import { Icon } from "./kern/icons";
import { t } from "./kern/store";
import { useModalDialog } from "./kern/topLayer";

type ConfirmOptions = {
  title: string;
  message?: string;
  confirmLabel?: string;
  cancelLabel?: string;
  tone?: "default" | "danger";
};

type PromptOptions = {
  title: string;
  message?: string;
  label?: string;
  value?: string;
  placeholder?: string;
  confirmLabel?: string;
  cancelLabel?: string;
};

type DialogState =
  | ({ kind: "confirm"; resolver: (value: boolean) => void } & ConfirmOptions)
  | ({ kind: "prompt"; resolver: (value: string | null) => void } & PromptOptions);

const [state, setState] = createSignal<DialogState | null>(null);
let previousFocus: HTMLElement | null = null;

function settle(value: boolean | string | null) {
  const current = state();
  if (!current) return;
  const target = previousFocus;
  previousFocus = null;
  setState(null);
  if (current.kind === "confirm") current.resolver(Boolean(value));
  else current.resolver(typeof value === "string" ? value : null);
  queueMicrotask(() => target?.focus?.());
}

function isDanger(current: DialogState) {
  return current.kind === "confirm" && current.tone === "danger";
}

export function confirmDialog(options: ConfirmOptions): Promise<boolean> {
  const current = state();
  if (current) settle(current.kind === "confirm" ? false : null);
  return new Promise((resolve) => {
    previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    setState({ kind: "confirm", ...options, resolver: resolve });
  });
}

export function askText(options: PromptOptions): Promise<string | null> {
  const current = state();
  if (current) settle(current.kind === "confirm" ? false : null);
  return new Promise((resolve) => {
    previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    setState({ kind: "prompt", ...options, resolver: resolve });
  });
}

export function DialogHost() {
  let input: HTMLInputElement | undefined;
  let primary: HTMLButtonElement | undefined;
  let secondary: HTMLButtonElement | undefined;
  const [inputValue, setInputValue] = createSignal("");

  createEffect(() => {
    const current = state();
    if (!current) return;
    setInputValue(current.kind === "prompt" ? current.value ?? "" : "");
    const focus = () => {
      if (current.kind === "prompt") {
        input?.focus();
        input?.select();
      } else if (isDanger(current)) {
        secondary?.focus();
      } else {
        primary?.focus();
      }
    };
    queueMicrotask(focus);
  });

  function cancel() {
    const current = state();
    if (!current) return;
    settle(current.kind === "confirm" ? false : null);
  }

  function submit() {
    const current = state();
    if (!current) return;
    if (current.kind === "prompt") {
      if (!inputValue().trim()) return;
      settle(inputValue().trim());
      return;
    }
    settle(true);
  }

  const presence = createPresence(state, 180);
  const modal = useModalDialog(
    () => Boolean(state()),
    cancel,
    { lightDismiss: false },
  );

  return (
    <Show when={presence.mounted() && presence.value()}>
      {(current) => (
        <Portal>
          <dialog
            ref={modal.ref}
            class="kern-modal dialog-card"
            data-state={presence.phase()}
            aria-labelledby="dialog-title"
            onCancel={modal.onCancel}
            onClose={modal.onClose}
            onPointerDown={modal.onPointerDown}
            onPointerUp={modal.onPointerUp}
            onKeyDown={(event) => {
              if (event.key === "Enter" && !event.shiftKey && document.activeElement !== secondary) {
                event.preventDefault();
                submit();
              }
            }}
          >
            <div class="dialog-head">
              <span class="dialog-mark" aria-hidden="true">
                <Icon name={isDanger(current()) ? "alert" : "info"} size={16} />
              </span>
              <div class="dialog-copy">
                <h2 id="dialog-title">{current().title}</h2>
                <Show when={current().message}>
                  <p class="dialog-message">{current().message}</p>
                </Show>
              </div>
            </div>

            <Show when={current().kind === "prompt"}>
              <label class="dialog-field">
                <Show when={(current() as PromptOptions).label}>
                  <span class="micro">{(current() as PromptOptions).label}</span>
                </Show>
                <input
                  ref={input}
                  class="input"
                  value={inputValue()}
                  placeholder={(current() as PromptOptions).placeholder}
                  onInput={(event) => setInputValue(event.currentTarget.value)}
                />
              </label>
            </Show>

            <div class="dialog-actions">
              <button
                ref={secondary}
                type="button"
                class="btn ghost"
                onClick={cancel}
              >
                {current().cancelLabel ?? t("kern.cancel")}
              </button>
              <button
                ref={primary}
                type="button"
                class="btn"
                classList={{ danger: isDanger(current()), primary: !isDanger(current()) }}
                onClick={submit}
              >
                {current().confirmLabel ??
                  (current().kind === "confirm"
                    ? isDanger(current())
                      ? t("store.deleteConfirm")
                      : t("common.confirm")
                    : t("common.save"))}
              </button>
            </div>
          </dialog>
        </Portal>
      )}
    </Show>
  );
}
