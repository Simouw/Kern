import { For, Show, createMemo, createSignal, onCleanup, onMount } from "solid-js";
import { lspApi, type LspDiagnostic } from "../api";
import { Icon } from "./icons";
import { current, setProblemsOpen, t } from "./store";

function severityName(value: number | null | undefined) {
  if (value === 1) return "error";
  if (value === 2) return "warning";
  if (value === 3) return "info";
  return "hint";
}

export default function Problems() {
  const [items, setItems] = createSignal<LspDiagnostic[]>([]);
  const [language, setLanguage] = createSignal("");
  const [running, setRunning] = createSignal(false);
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal("");
  const session = () => current();

  const sorted = createMemo(() =>
    [...items()].sort((left, right) => {
      const severity = (value: LspDiagnostic) => value.severity ?? 4;
      return severity(left) - severity(right) || left.path.localeCompare(right.path);
    }),
  );

  async function refresh() {
    const value = session();
    if (!value) return;
    try {
      const state = await lspApi.diagnostics(value.id);
      setRunning(state.running);
      setLanguage(state.language ?? "");
      setItems(state.diagnostics);
      setError("");
    } catch (cause) {
      setError(String(cause));
    }
  }

  async function start() {
    const value = session();
    if (!value) return;
    setBusy(true);
    try {
      const result = await lspApi.start(value.id, value.directory);
      setLanguage(result.language);
      setRunning(true);
      setError("");
      await refresh();
    } catch (cause) {
      setError(String(cause));
      setRunning(false);
    } finally {
      setBusy(false);
    }
  }

  async function stop() {
    const value = session();
    if (!value) return;
    await lspApi.stop(value.id).catch(() => undefined);
    setRunning(false);
    setItems([]);
  }

  onMount(() => {
    void start();
    const timer = window.setInterval(() => {
      if (!document.hidden) void refresh();
    }, 2000);
    onCleanup(() => window.clearInterval(timer));
  });

  return (
    <div class="problems-shell" role="dialog" aria-modal="true" aria-label={t("kern.problems")}>
      <header class="problems-head">
        <span
          class="problems-status-icon"
          style={{ color: running() ? "var(--state-success)" : "var(--text-tertiary)" }}
          aria-hidden="true"
        >
          <Icon name={running() ? "circle-check" : "info"} size={15} />
        </span>
        <div class="terminal-copy">
          <b>{t("kern.problems")}</b>
          <span>
            {running()
              ? t("kern.lspRunning", { lang: language() || t("kern.ready") })
              : t("kern.languageServerStopped")}{" "}
            · {t("kern.diagnosticCount", { count: items().length })}
          </span>
        </div>
        <button class="btn ghost small" disabled={busy()} onClick={() => void start()}>
          <Icon name="refresh" size={13} /> {t("kern.restart")}
        </button>
        <button class="btn ghost small" disabled={busy() || !running()} onClick={() => void stop()}>
          {t("kern.stopLabel")}
        </button>
        <button class="icon-btn" onClick={() => setProblemsOpen(false)} aria-label={t("kern.close")}>
          <Icon name="x" size={16} />
        </button>
      </header>
      <Show when={error()}>
        <p class="studio-error" role="alert">{error()}</p>
      </Show>
      <div class="problems-list">
        <Show
          when={sorted().length > 0}
          fallback={
            <div class="problems-empty">
              <Icon name="circle-check" size={20} />
              <p>{running() ? t("kern.noDiagnostics") : t("kern.noLanguageServer")}</p>
              <p class="problems-hint">
                {t("kern.supportedLsp")}
              </p>
            </div>
          }
        >
          <For each={sorted()}>
            {(item) => (
              <div class={`problem-row ${severityName(item.severity)}`}>
                <span class="problem-severity">{severityName(item.severity)}</span>
                <div class="problem-copy">
                  <p>{item.message || t("kern.diagnostic")}</p>
                  <span>
                    {item.path}
                    {item.range?.start ? `:${item.range.start.line + 1}:${item.range.start.character + 1}` : ""}
                    {item.source ? ` · ${item.source}` : ""}
                  </span>
                </div>
              </div>
            )}
          </For>
        </Show>
      </div>
    </div>
  );
}
