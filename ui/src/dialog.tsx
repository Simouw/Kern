import { createEffect, createSignal, Show } from "solid-js";
import { Portal } from "solid-js/web";
import { createPresence } from "./kern/effects";
import { Icon } from "./kern/icons";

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

  return (
    <Show when={presence.mounted() && presence.value()}>
      {(current) => (
        <Portal>
          <div
            class="dialog-backdrop"
            data-state={presence.phase()}
            role="presentation"
            onPointerDown={(event) => {
              if (event.target === event.currentTarget) settle(current().kind === "confirm" ? false : null);
            }}
          >
            <div
              class="dialog-card"
              data-state={presence.phase()}
              role="dialog"
              aria-modal="true"
              aria-labelledby="dialog-title"
              onKeyDown={(event) => {
                if (event.key === "Tab") {
                  const focusable = [
                    ...event.currentTarget.querySelectorAll<HTMLElement>(
                      'button:not(:disabled), input, select, textarea, [tabindex]:not([tabindex="-1"])',
                    ),
                  ].filter((element) => element.offsetParent !== null);
                  if (focusable.length > 0) {
                    const index = focusable.indexOf(document.activeElement as HTMLElement);
                    const next = event.shiftKey
                      ? (index - 1 + focusable.length) % focusable.length
                      : (index + 1) % focusable.length;
                    event.preventDefault();
                    focusable[next]?.focus();
                  }
                  return;
                }
                if (event.key === "Escape") {
                  event.preventDefault();
                  event.stopPropagation();
                  settle(current().kind === "confirm" ? false : null);
                }
                if (event.key === "Enter" && !event.shiftKey) {
                  event.preventDefault();
                  submit();
                }
              }}
            >
              <div class="dialog-head">
                <span class="dialog-mark" aria-hidden="true">
                  <Icon name={isDanger(current()) ? "alert" : "info"} size={16} />
                </span>
                <div>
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
                  class="btn ghost"
                  onClick={() => settle(current().kind === "confirm" ? false : null)}
                >
                  {current().cancelLabel ?? "Annuler"}
                </button>
                <button
                  ref={primary}
                  class="btn"
                  classList={{ danger: isDanger(current()), primary: !isDanger(current()) }}
                  onClick={submit}
                >
                  {current().confirmLabel ??
                    (current().kind === "confirm"
                      ? isDanger(current())
                        ? "Supprimer"
                        : "Confirmer"
                      : "Enregistrer")}
                </button>
              </div>
            </div>
          </div>
        </Portal>
      )}
    </Show>
  );
}
