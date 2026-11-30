import { Show, createEffect, createSignal, onCleanup } from "solid-js";
import { createPresence } from "./effects";
import { t } from "./store";

function formatCompact(n: number) {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${Math.round(n / 1_000)}k`;
  return String(n);
}

/**
 * Compact circular context-window meter inspired by Solid Glass ContextRing.
 * Clicking opens a clean smoky-glass token breakdown popover without leaving chat.
 */
export function ContextRing(props: {
  inputTokens: number;
  outputTokens: number;
  reasoningTokens: number;
  cacheReadTokens: number;
  contextLimit: number;
  cost?: number;
}) {
  const [open, setOpen] = createSignal(false);
  let wrap: HTMLDivElement | undefined;

  const totalUsed = () =>
    Math.max(0, props.inputTokens + props.outputTokens + props.reasoningTokens);
  const limit = () => Math.max(8_000, props.contextLimit || 128_000);
  const ratio = () => Math.min(1, totalUsed() / limit());
  const pct = () => Math.round(ratio() * 100);
  const tone = () => (pct() >= 90 ? "danger" : pct() >= 70 ? "warn" : "ok");

  const r = 6.2;
  const circ = 2 * Math.PI * r;
  const dashOffset = () => circ * (1 - ratio());

  createEffect(() => {
    if (!open()) return;
    const onDown = (event: MouseEvent) => {
      if (wrap && event.target instanceof Node && !wrap.contains(event.target)) {
        setOpen(false);
      }
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    onCleanup(() => {
      document.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    });
  });

  const presence = createPresence(open, 150);

  return (
    <div ref={wrap} class={`context-ring-wrap ${tone()}`}>
      <button
        type="button"
        class="context-ring-btn"
        aria-expanded={open()}
        title={`Context: ${pct()}% (${formatCompact(totalUsed())} / ${formatCompact(limit())} tokens)`}
        onClick={() => setOpen((v) => !v)}
      >
        <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
          <circle
            cx="8"
            cy="8"
            r={r}
            fill="none"
            stroke="rgba(255,255,255,0.12)"
            stroke-width="2"
          />
          <circle
            cx="8"
            cy="8"
            r={r}
            fill="none"
            stroke="currentColor"
            stroke-width="2"
            stroke-linecap="round"
            stroke-dasharray={String(circ)}
            stroke-dashoffset={String(dashOffset())}
            transform="rotate(-90 8 8)"
            class="context-ring-arc"
          />
        </svg>
        <span class="context-ring-pct">{pct()}%</span>
      </button>

      <Show when={presence.mounted()}>
        <div
          class="context-popover glass-surface-pop"
          data-state={presence.phase()}
          role="dialog"
          aria-label={t("kern.contextBudget")}
        >
          <div class="context-pop-head">
            <span>{t("kern.contextBudget")}</span>
            <b>{pct()}% used</b>
          </div>
          <div class="context-bar-track">
            <div class={`context-bar-fill ${tone()}`} style={{ width: `${Math.max(3, pct())}%` }} />
          </div>
          <div class="context-pop-grid">
            <span>{t("kern.input")}</span>
            <b>{props.inputTokens.toLocaleString()}</b>
            <span>{t("kern.outputLabel")}</span>
            <b>{props.outputTokens.toLocaleString()}</b>
            <Show when={props.reasoningTokens > 0}>
              <span>{t("kern.reasoning")}</span>
              <b>{props.reasoningTokens.toLocaleString()}</b>
            </Show>
            <Show when={props.cacheReadTokens > 0}>
              <span>{t("kern.cacheRead")}</span>
              <b>{props.cacheReadTokens.toLocaleString()}</b>
            </Show>
            <span>{t("kern.window")}</span>
            <b>{formatCompact(limit())}</b>
            <Show when={(props.cost ?? 0) > 0}>
              <span>{t("kern.estimatedCost")}</span>
              <b>${(props.cost ?? 0).toFixed(4)}</b>
            </Show>
          </div>
        </div>
      </Show>
    </div>
  );
}
