import { arrow, autoUpdate, computePosition, flip, offset, shift, type Placement } from "@floating-ui/dom";
import { Show, createEffect, createSignal, onCleanup, onMount } from "solid-js";
import { createPresence } from "../effects";
import { Icon, KernMark } from "../icons";
import { modelPickerOpen, t } from "../store";
import { SUPPORTS_POPOVER, useModalDialog } from "../topLayer";
import {
  activeSteps,
  activeTourId,
  closeTour,
  currentStep,
  currentTour,
  finishTour,
  interactiveDone,
  nextTourStep,
  prevTourStep,
  resolvingStep,
  skipWelcome,
  startTour,
  stepIndex,
  targetEl,
  welcomeOpen,
} from "./TourController";

type RectBox = {
  left: number;
  top: number;
  width: number;
  height: number;
  right: number;
  bottom: number;
  radius: number;
};

export function WelcomeModal() {
  const presence = createPresence(welcomeOpen, 180);
  const modal = useModalDialog(welcomeOpen, () => skipWelcome());

  let dialogNode: HTMLDialogElement | undefined;
  createEffect(() => {
    if (!welcomeOpen() || !presence.mounted()) return;
    const raf = requestAnimationFrame(() => {
      if (dialogNode?.open) dialogNode.focus({ preventScroll: true });
    });
    onCleanup(() => cancelAnimationFrame(raf));
  });

  return (
    <Show when={presence.mounted()}>
      <dialog
        ref={(el) => {
          dialogNode = el;
          modal.ref(el);
        }}
        tabIndex={-1}
        class="kern-modal tour-welcome-dialog"
        data-state={presence.phase()}
        aria-labelledby="tour-welcome-title"
        aria-describedby="tour-welcome-desc"
        onCancel={modal.onCancel}
        onClose={modal.onClose}
        onPointerDown={modal.onPointerDown}
        onPointerUp={modal.onPointerUp}
      >
        <div class="tour-welcome-head">
          <div class="tour-welcome-mark">
            <KernMark size={38} />
          </div>
          <button
            type="button"
            class="icon-btn"
            onClick={() => skipWelcome()}
            aria-label={t("common.close")}
          >
            <Icon name="x" size={15} />
          </button>
        </div>
        <h2 id="tour-welcome-title" class="tour-welcome-title">
          {t("tour.welcome.title")}
        </h2>
        <p id="tour-welcome-desc" class="tour-welcome-desc">
          {t("tour.welcome.subtitle")}
        </p>
        <div class="tour-welcome-actions">
          <button
            type="button"
            class="btn primary shell-glow"
            onClick={() => void startTour("core")}
          >
            {t("tour.welcome.start")}
          </button>
          <button
            type="button"
            class="btn ghost"
            onClick={() => skipWelcome()}
          >
            {t("tour.welcome.skip")}
          </button>
        </div>
      </dialog>
    </Show>
  );
}

export function TourOverlay() {
  const isOpen = () => Boolean(activeTourId());
  const [box, setBox] = createSignal<RectBox | null>(null);
  const [placement, setPlacement] = createSignal<Placement>("bottom");
  const [coords, setCoords] = createSignal<{ x: number; y: number } | null>(null);
  const [arrowPos, setArrowPos] = createSignal<{ x?: number; y?: number; side: string }>({ side: "top" });
  const [popoverEl, setPopoverEl] = createSignal<HTMLDivElement | undefined>();
  const [arrowEl, setArrowEl] = createSignal<HTMLDivElement | undefined>();

  function measureBox(el: HTMLElement | null): RectBox | null {
    if (!el) return null;
    const rect = el.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return null;
    const step = currentStep();
    const pad = step?.padding ?? 8;
    const left = Math.max(4, rect.left - pad);
    const top = Math.max(4, rect.top - pad);
    const right = Math.min(window.innerWidth - 4, rect.right + pad);
    const bottom = Math.min(window.innerHeight - 4, rect.bottom + pad);
    return {
      left,
      top,
      width: Math.max(16, right - left),
      height: Math.max(16, bottom - top),
      right,
      bottom,
      radius: step?.radius ?? 12,
    };
  }

  // Promote manual popover into top-layer while tour is active.
  createEffect(() => {
    const node = popoverEl();
    if (!node || !SUPPORTS_POPOVER) return;
    if (isOpen()) {
      try {
        if (!node.matches(":popover-open")) node.showPopover();
      } catch {
        // Fallback stays positioned via fixed coordinates.
      }
      onCleanup(() => {
        try {
          if (node.matches(":popover-open")) node.hidePopover();
        } catch {
          // ignore
        }
      });
    }
  });

  // Track highlighted target geometry and position floating popover via @floating-ui/dom.
  createEffect(() => {
    if (!isOpen()) {
      setBox(null);
      setCoords(null);
      return;
    }

    const target = targetEl();
    const floating = popoverEl();
    const step = currentStep();

    const updatePosition = async () => {
      if (!isOpen()) return;
      const measured = measureBox(target);
      setBox(measured);

      if (!floating) return;
      if (!target || !measured) {
        setCoords(null);
        return;
      }

      const arr = arrowEl();
      const middleware = [
        offset(14),
        flip({ padding: 16, fallbackPlacements: ["bottom", "top", "right", "left"] }),
        shift({ padding: 16 }),
      ];
      if (arr) middleware.push(arrow({ element: arr, padding: 14 }));

      const res = await computePosition(target, floating, {
        strategy: "fixed",
        placement: step?.placement ?? "bottom",
        middleware,
      });

      setCoords({ x: Math.round(res.x), y: Math.round(res.y) });
      setPlacement(res.placement);

      const baseSide = res.placement.split("-")[0];
      const staticSide =
        { top: "bottom", right: "left", bottom: "top", left: "right" }[baseSide] ?? "top";
      setArrowPos({
        x: res.middlewareData.arrow?.x,
        y: res.middlewareData.arrow?.y,
        side: staticSide,
      });
    };

    if (target && floating) {
      const stopAuto = autoUpdate(target, floating, () => {
        void updatePosition();
      });
      const ro = new ResizeObserver(() => {
        void updatePosition();
      });
      ro.observe(target);
      onCleanup(() => {
        stopAuto();
        ro.disconnect();
      });
    } else {
      void updatePosition();
    }
  });

  // Move focus into the tour popover whenever the active step changes.
  createEffect(() => {
    if (!isOpen()) return;
    stepIndex();
    const node = popoverEl();
    if (!node) return;
    const raf = requestAnimationFrame(() => {
      const active = document.activeElement;
      if (!active || !node.contains(active)) {
        node.focus({ preventScroll: true });
      }
    });
    onCleanup(() => cancelAnimationFrame(raf));
  });

  onMount(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (!isOpen()) return;
      if (event.key === "Escape") {
        if (modelPickerOpen()) return;
        event.preventDefault();
        event.stopPropagation();
        closeTour();
        return;
      }
      const target = event.target as HTMLElement | null;
      const inInput =
        target &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.tagName === "SELECT" ||
          target.isContentEditable);
      if (inInput) return;

      if (event.key === "ArrowRight") {
        event.preventDefault();
        void nextTourStep();
      } else if (event.key === "ArrowLeft") {
        event.preventDefault();
        void prevTourStep();
      }
    };
    window.addEventListener("keydown", onKeyDown, true);
    onCleanup(() => window.removeEventListener("keydown", onKeyDown, true));
  });

  const totalSteps = () => activeSteps().length;
  const isLast = () => stepIndex() + 1 >= totalSteps();
  const progressPct = () =>
    totalSteps() > 0 ? Math.round(((stepIndex() + 1) / totalSteps()) * 100) : 0;

  return (
    <Show when={isOpen() && currentStep()}>
      {(step) => (
        <div class="tour-layer" aria-live="polite">
          {/* SVG dimmed backdrop with animated cutout around highlighted component */}
          <svg class="tour-mask-svg" width="100%" height="100%" aria-hidden="true">
            <defs>
              <mask id="kern-tour-mask">
                <rect x="0" y="0" width="100%" height="100%" fill="white" />
                <Show when={box()}>
                  {(b) => (
                    <rect
                      class="tour-mask-cutout"
                      x={b().left}
                      y={b().top}
                      width={b().width}
                      height={b().height}
                      rx={b().radius}
                      ry={b().radius}
                      fill="black"
                    />
                  )}
                </Show>
              </mask>
            </defs>
            <rect
              x="0"
              y="0"
              width="100%"
              height="100%"
              class="tour-mask-backdrop"
              mask="url(#kern-tour-mask)"
            />
          </svg>

          {/* Four perimeter shields block unintended clicks outside while leaving the cutout interactive */}
          <Show
            when={box()}
            fallback={<div class="tour-shield-full" aria-hidden="true" />}
          >
            {(b) => (
              <>
                <div
                  class="tour-shield"
                  style={{ top: 0, left: 0, right: 0, height: `${b().top}px` }}
                  aria-hidden="true"
                />
                <div
                  class="tour-shield"
                  style={{ top: `${b().bottom}px`, left: 0, right: 0, bottom: 0 }}
                  aria-hidden="true"
                />
                <div
                  class="tour-shield"
                  style={{ top: `${b().top}px`, left: 0, width: `${b().left}px`, height: `${b().height}px` }}
                  aria-hidden="true"
                />
                <div
                  class="tour-shield"
                  style={{
                    top: `${b().top}px`,
                    left: `${b().right}px`,
                    right: 0,
                    height: `${b().height}px`,
                  }}
                  aria-hidden="true"
                />
                <div
                  class="tour-spotlight-ring"
                  style={{
                    left: `${b().left}px`,
                    top: `${b().top}px`,
                    width: `${b().width}px`,
                    height: `${b().height}px`,
                    "border-radius": `${b().radius}px`,
                  }}
                  aria-hidden="true"
                />
              </>
            )}
          </Show>

          {/* Contextual popover positioned via @floating-ui/dom */}
          <div
            ref={(el) => setPopoverEl(el)}
            popover="manual"
            role="dialog"
            aria-modal="false"
            aria-labelledby="tour-step-title"
            aria-describedby="tour-step-desc"
            tabIndex={-1}
            class="tour-popover"
            classList={{ centered: !coords(), busy: resolvingStep() }}
            data-placement={placement()}
            style={
              coords()
                ? { left: `${coords()!.x}px`, top: `${coords()!.y}px` }
                : undefined
            }
          >
            <Show when={coords()}>
              <div
                ref={(el) => setArrowEl(el)}
                class="tour-popover-arrow"
                data-side={arrowPos().side}
                style={{
                  left: arrowPos().x != null ? `${arrowPos().x}px` : undefined,
                  top: arrowPos().y != null ? `${arrowPos().y}px` : undefined,
                  [arrowPos().side]: "-5px",
                }}
                aria-hidden="true"
              />
            </Show>

            <div class="tour-popover-top">
              <span class="tour-step-counter tabular">
                {t("tour.stepCounter", { current: stepIndex() + 1, total: totalSteps() })}
              </span>
              <Show when={currentTour()}>
                {(tour) => <span class="tour-name-label">{tour().title(t)}</span>}
              </Show>
              <button
                type="button"
                class="icon-btn tour-close-btn"
                onClick={() => closeTour()}
                aria-label={t("tour.controls.close")}
                title={t("tour.controls.close")}
              >
                <Icon name="x" size={14} />
              </button>
            </div>

            <div class="tour-progress-track" aria-hidden="true">
              <div class="tour-progress-fill" style={{ width: `${progressPct()}%` }} />
            </div>

            <h3 id="tour-step-title" class="tour-step-title">
              {step().title(t)}
            </h3>
            <p id="tour-step-desc" class="tour-step-desc">
              {step().description(t)}
            </p>

            <Show when={step().interactive}>
              {(interactive) => (
                <div class="tour-interactive-hint" classList={{ done: interactiveDone() }}>
                  <Icon name={interactiveDone() ? "circle-check" : "sparkles"} size={13} />
                  <span>
                    {interactiveDone() ? t("tour.interactiveDone") : interactive().hint(t)}
                  </span>
                </div>
              )}
            </Show>

            <div class="tour-popover-foot">
              <button
                type="button"
                class="btn ghost small"
                onClick={() => closeTour({ markSkipped: true })}
              >
                {t("tour.controls.skip")}
              </button>
              <div class="tour-nav-actions">
                <Show when={stepIndex() > 0}>
                  <button
                    type="button"
                    class="btn ghost small"
                    onClick={() => void prevTourStep()}
                  >
                    {t("tour.controls.back")}
                  </button>
                </Show>
                <button
                  type="button"
                  class="btn primary small shell-glow"
                  onClick={() => (isLast() ? finishTour() : void nextTourStep())}
                >
                  {isLast() ? t("tour.controls.finish") : t("tour.controls.next")}
                </button>
              </div>
            </div>
          </div>
        </div>
      )}
    </Show>
  );
}
