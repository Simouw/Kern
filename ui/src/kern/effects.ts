import { createEffect, createSignal, onCleanup, type Accessor } from "solid-js";
import { kernMotion, kernSound } from "./themePrefs";

let warmTimer: number | undefined;
let audioCtx: AudioContext | null = null;

/** Keeps neighboring rail/toolbar tooltips instant once the first tooltip has warmed up. */
export function warmTooltips() {
  if (typeof document === "undefined") return;
  document.documentElement.dataset.tooltipWarm = "true";
  if (warmTimer !== undefined) window.clearTimeout(warmTimer);
  warmTimer = window.setTimeout(() => {
    delete document.documentElement.dataset.tooltipWarm;
    warmTimer = undefined;
  }, 950);
}

/**
 * Coordinates animated mount + exit transitions for overlays, drawers, and popovers.
 * Retains the latest truthy value during exit so closing frames render real content instead of a blank box.
 */
export function createPresence<T>(
  source: Accessor<T | null | undefined | false>,
  exitMs = 190,
) {
  type NonFalse<V> = Exclude<V, null | undefined | false>;
  const initial = source();
  const [mounted, setMounted] = createSignal(Boolean(initial));
  const [phase, setPhase] = createSignal<"closed" | "entering" | "open" | "exiting">(
    initial ? "open" : "closed",
  );
  const [retained, setRetained] = createSignal<NonFalse<T> | undefined>(
    initial ? (initial as NonFalse<T>) : undefined,
  );
  let exitTimer: number | undefined;
  let rafA: number | undefined;
  let rafB: number | undefined;

  const clearTimers = () => {
    if (exitTimer !== undefined) {
      window.clearTimeout(exitTimer);
      exitTimer = undefined;
    }
    if (rafA !== undefined) {
      window.cancelAnimationFrame(rafA);
      rafA = undefined;
    }
    if (rafB !== undefined) {
      window.cancelAnimationFrame(rafB);
      rafB = undefined;
    }
  };

  createEffect(() => {
    const val = source();
    const motion = kernMotion();
    if (val) {
      clearTimers();
      setRetained(() => val as NonFalse<T>);
      setMounted(true);
      if (motion === "off") {
        setPhase("open");
        return;
      }
      setPhase("entering");
      rafA = window.requestAnimationFrame(() => {
        rafB = window.requestAnimationFrame(() => {
          setPhase("open");
        });
      });
    } else if (mounted()) {
      clearTimers();
      const duration =
        motion === "off" || (typeof window !== "undefined" && window.matchMedia?.("(prefers-reduced-motion: reduce)").matches)
          ? 0
          : motion === "reduced"
            ? Math.min(exitMs, 110)
            : exitMs;
      if (duration <= 0) {
        setPhase("closed");
        setMounted(false);
        return;
      }
      setPhase("exiting");
      exitTimer = window.setTimeout(() => {
        exitTimer = undefined;
        setPhase("closed");
        setMounted(false);
      }, duration);
    }
  });

  onCleanup(clearTimers);

  return {
    mounted,
    phase,
    value: retained,
  };
}

/**
 * Huly-inspired cursor spotlight tracker: updates `--mx` / `--my` percentages
 * for soft specular highlights and rim light on interactive surfaces.
 */
export function useCursorGlow(el: () => HTMLElement | undefined) {
  if (typeof window === "undefined") return;
  const move = (event: PointerEvent) => {
    const node = el();
    if (!node || kernMotion() === "off") return;
    const rect = node.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;
    const x = Math.max(0, Math.min(100, ((event.clientX - rect.left) / rect.width) * 100));
    const y = Math.max(0, Math.min(100, ((event.clientY - rect.top) / rect.height) * 100));
    node.style.setProperty("--mx", `${x.toFixed(1)}%`);
    node.style.setProperty("--my", `${y.toFixed(1)}%`);
  };
  const leave = () => {
    const node = el();
    if (!node) return;
    node.style.setProperty("--mx", "50%");
    node.style.setProperty("--my", "50%");
  };

  queueMicrotask(() => {
    const node = el();
    if (!node) return;
    node.addEventListener("pointermove", move, { passive: true });
    node.addEventListener("pointerleave", leave, { passive: true });
  });

  onCleanup(() => {
    const node = el();
    if (!node) return;
    node.removeEventListener("pointermove", move);
    node.removeEventListener("pointerleave", leave);
  });
}

const GLOW_SELECTOR =
  ".btn.primary, .send-btn, .huly-glow, .huly-site-cta, .huly-shell-switch-pill";
const SEG_SELECTOR =
  ".segmented, .notif-filters, .huly-dock-inbox-filters, .onlook-vp-group";

function syncSegmentedGlide(container: HTMLElement) {
  if (!container.isConnected) return;
  const active = container.querySelector<HTMLElement>(":scope > .active");
  let glide = container.querySelector<HTMLElement>(":scope > .seg-glide");
  if (!active) {
    if (glide) glide.style.opacity = "0";
    return;
  }
  const cRect = container.getBoundingClientRect();
  const aRect = active.getBoundingClientRect();
  if (cRect.width <= 0 || aRect.width <= 0) return;

  const justCreated = !glide;
  if (!glide) {
    glide = document.createElement("span");
    glide.className = "seg-glide";
    glide.setAttribute("aria-hidden", "true");
    container.prepend(glide);
    container.dataset.gliding = "true";
  }

  const x = Math.round(aRect.left - cRect.left);
  const y = Math.round(aRect.top - cRect.top);
  const w = Math.round(aRect.width);
  const h = Math.round(aRect.height);

  if (justCreated) {
    glide.style.transition = "none";
  }
  glide.style.opacity = "1";
  glide.style.width = `${w}px`;
  glide.style.height = `${h}px`;
  glide.style.transform = `translate3d(${x}px, ${y}px, 0)`;
  if (justCreated) {
    // Force initial placement without animating from 0x0 on mount/reopen.
    void glide.offsetWidth;
    glide.style.transition = "";
  }
}

/**
 * Installs delegated cursor-spotlight tracking and automatic spring sliding-pill
 * choreography across all segmented bars, tab switchers, and primary CTAs.
 */
export function initGlobalMotionEffects(): () => void {
  if (typeof window === "undefined" || typeof document === "undefined") {
    return () => undefined;
  }

  let activeGlowTarget: HTMLElement | null = null;
  let pendingSegments = new Set<HTMLElement>();
  let observedSegments = new WeakSet<Element>();
  let segRaf = 0;

  const flushSegments = () => {
    segRaf = 0;
    const list = Array.from(pendingSegments);
    pendingSegments.clear();
    for (const seg of list) syncSegmentedGlide(seg);
  };

  const scheduleSegment = (seg: HTMLElement) => {
    pendingSegments.add(seg);
    if (!segRaf) segRaf = window.requestAnimationFrame(flushSegments);
  };

  const resizeObserver =
    typeof ResizeObserver !== "undefined"
      ? new ResizeObserver((entries) => {
          for (const entry of entries) {
            const el = entry.target;
            if (el instanceof HTMLElement) {
              const seg = el.matches(SEG_SELECTOR)
                ? el
                : el.closest<HTMLElement>(SEG_SELECTOR);
              if (seg) scheduleSegment(seg);
            }
          }
        })
      : null;

  const observeSegmentTree = (seg: HTMLElement) => {
    if (resizeObserver && !observedSegments.has(seg)) {
      observedSegments.add(seg);
      resizeObserver.observe(seg);
      seg.querySelectorAll<HTMLElement>(":scope > button").forEach((btn) => {
        if (!observedSegments.has(btn)) {
          observedSegments.add(btn);
          resizeObserver.observe(btn);
        }
      });
    }
    scheduleSegment(seg);
  };

  const scanSegments = (root: ParentNode = document) => {
    root.querySelectorAll<HTMLElement>(SEG_SELECTOR).forEach(observeSegmentTree);
  };

  const onPointerMove = (event: PointerEvent) => {
    if (kernMotion() === "off") return;
    const target = (event.target as HTMLElement | null)?.closest<HTMLElement>(GLOW_SELECTOR);
    if (activeGlowTarget && activeGlowTarget !== target) {
      activeGlowTarget.style.setProperty("--mx", "50%");
      activeGlowTarget.style.setProperty("--my", "50%");
    }
    activeGlowTarget = target ?? null;
    if (!target) return;
    const rect = target.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;
    const x = Math.max(0, Math.min(100, ((event.clientX - rect.left) / rect.width) * 100));
    const y = Math.max(0, Math.min(100, ((event.clientY - rect.top) / rect.height) * 100));
    target.style.setProperty("--mx", `${x.toFixed(1)}%`);
    target.style.setProperty("--my", `${y.toFixed(1)}%`);
  };

  const onPointerOut = (event: PointerEvent) => {
    if (!activeGlowTarget) return;
    const rel = event.relatedTarget as Node | null;
    if (!rel || !activeGlowTarget.contains(rel)) {
      activeGlowTarget.style.setProperty("--mx", "50%");
      activeGlowTarget.style.setProperty("--my", "50%");
      activeGlowTarget = null;
    }
  };

  const onResize = () => scanSegments();
  const onTransitionEnd = (event: TransitionEvent) => {
    if (event.target instanceof HTMLElement && (event.target.matches(".huly-dock-slot") || event.target.matches(".huly-navigator"))) {
      scanSegments(event.target);
    }
  };

  const observer = new MutationObserver((mutations) => {
    for (const m of mutations) {
      if (m.type === "characterData") {
        const parentEl = m.target.parentElement;
        const seg = parentEl?.closest<HTMLElement>(SEG_SELECTOR);
        if (seg) scheduleSegment(seg);
      } else if (m.type === "attributes" && m.target instanceof HTMLElement) {
        const seg = m.target.closest<HTMLElement>(SEG_SELECTOR);
        if (seg) observeSegmentTree(seg);
      } else if (m.type === "childList") {
        const targetSeg = m.target instanceof HTMLElement ? m.target.closest<HTMLElement>(SEG_SELECTOR) : null;
        if (targetSeg) observeSegmentTree(targetSeg);
        m.addedNodes.forEach((node) => {
          if (node instanceof HTMLElement) {
            if (node.matches(SEG_SELECTOR)) observeSegmentTree(node);
            scanSegments(node);
          }
        });
      }
    }
  });

  document.addEventListener("pointermove", onPointerMove, { passive: true });
  document.addEventListener("pointerout", onPointerOut, { passive: true });
  document.addEventListener("transitionend", onTransitionEnd, { passive: true });
  window.addEventListener("resize", onResize, { passive: true });
  observer.observe(document.body, {
    subtree: true,
    childList: true,
    characterData: true,
    attributes: true,
    attributeFilter: ["class"],
  });

  scanSegments();

  return () => {
    document.removeEventListener("pointermove", onPointerMove);
    document.removeEventListener("pointerout", onPointerOut);
    document.removeEventListener("transitionend", onTransitionEnd);
    window.removeEventListener("resize", onResize);
    observer.disconnect();
    resizeObserver?.disconnect();
    if (segRaf) window.cancelAnimationFrame(segRaf);
  };
}

/**
 * Gentle synthesized Web Audio chime inspired by Onlook's settleChime.
 * Zero external assets; triggers only when enabled and meaningful.
 */
export function playSettleChime(kind: "done" | "attention") {
  if (typeof window === "undefined" || !kernSound()) return;
  try {
    const Ctor =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
    if (!Ctor) return;
    if (!audioCtx) audioCtx = new Ctor();
    if (audioCtx.state === "suspended") {
      void audioCtx.resume();
    }
    const now = audioCtx.currentTime;
    const notes = kind === "attention" ? [587.33, 783.99] : [523.25, 659.25];
    notes.forEach((freq, idx) => {
      if (!audioCtx) return;
      const osc = audioCtx.createOscillator();
      const gain = audioCtx.createGain();
      osc.type = "sine";
      osc.frequency.setValueAtTime(freq, now + idx * 0.085);
      gain.gain.setValueAtTime(0.0001, now + idx * 0.085);
      gain.gain.exponentialRampToValueAtTime(0.032, now + idx * 0.085 + 0.02);
      gain.gain.exponentialRampToValueAtTime(0.0001, now + idx * 0.085 + 0.24);
      osc.connect(gain);
      gain.connect(audioCtx.destination);
      osc.start(now + idx * 0.085);
      osc.stop(now + idx * 0.085 + 0.26);
    });
  } catch {
    // Audio playback may be blocked until user gesture; fail silently.
  }
}
