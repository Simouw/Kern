import { createEffect, createSignal, onCleanup, onMount } from "solid-js";
import { kernMotion } from "./themePrefs";

export type GlyphMode = "thinking" | "writing" | "searching" | "running" | "compacting";

type Point = { x: number; y: number };

const MORPH_MS = 450;

function pointsFor(mode: GlyphMode, t: number): [Point, Point, Point] {
  const s = t * 0.001;
  switch (mode) {
    case "writing": {
      const a0 = Math.sin(s * 5.2) * 3.1;
      const a1 = Math.sin(s * 5.2 - 1.05) * 3.1;
      const a2 = Math.sin(s * 5.2 - 2.1) * 3.1;
      return [
        { x: 6, y: 12 + a0 },
        { x: 12, y: 12 + a1 },
        { x: 18, y: 12 + a2 },
      ];
    }
    case "searching": {
      const sweep = Math.sin(s * 3.4);
      const lift = Math.cos(s * 6.8) * 1.4;
      return [
        { x: 7 + sweep * 2.5, y: 9 - lift },
        { x: 15 + Math.cos(s * 3.4) * 2.2, y: 12 + lift },
        { x: 10 - sweep * 2.0, y: 16 - lift * 0.7 },
      ];
    }
    case "running": {
      const phase = s * 4.4;
      return [
        { x: 12 + Math.cos(phase) * 5.2, y: 12 + Math.sin(phase) * 3.2 },
        { x: 12 + Math.cos(phase + 2.094) * 5.2, y: 12 + Math.sin(phase + 2.094) * 3.2 },
        { x: 12 + Math.cos(phase + 4.188) * 5.2, y: 12 + Math.sin(phase + 4.188) * 3.2 },
      ];
    }
    case "compacting": {
      const k = 2.6 + Math.sin(s * 4.0) * 1.8;
      return [
        { x: 12 - k, y: 12 - k * 0.55 },
        { x: 12 + k, y: 12 - k * 0.55 },
        { x: 12, y: 12 + k * 0.85 },
      ];
    }
    case "thinking":
    default: {
      const r = 4.6;
      const a = s * 3.1;
      return [
        { x: 12 + Math.cos(a) * r, y: 12 + Math.sin(a) * r },
        { x: 12 + Math.cos(a + 2.094) * r, y: 12 + Math.sin(a + 2.094) * r },
        { x: 12 + Math.cos(a + 4.188) * r, y: 12 + Math.sin(a + 4.188) * r },
      ];
    }
  }
}

export function inferGlyphMode(action?: string): GlyphMode {
  const a = (action ?? "").toLowerCase();
  if (!a || a.includes("think") || a.includes("reason") || a.includes("plan")) return "thinking";
  if (a.includes("compact")) return "compacting";
  if (a.includes("read") || a.includes("grep") || a.includes("glob") || a.includes("search") || a.includes("list") || a.includes("find")) {
    return "searching";
  }
  if (a.includes("bash") || a.includes("shell") || a.includes("run") || a.includes("exec") || a.includes("test") || a.includes("build")) {
    return "running";
  }
  return "writing";
}

/**
 * 3-point morphing status glyph adapted from Solid Glass.
 * Morphs smoothly between motion equations across tool/thinking transitions.
 */
export function StatusGlyph(props: { mode?: GlyphMode; size?: number; class?: string }) {
  let svgRef: SVGSVGElement | undefined;
  let visible = true;
  let running = false;
  let rafId = 0;

  let currentMode: GlyphMode = props.mode ?? "thinking";
  let fromPoints = pointsFor(currentMode, 0);
  let morphStart = 0;
  const [pts, setPts] = createSignal<[Point, Point, Point]>(fromPoints);

  const still = (): [Point, Point, Point] => [
    { x: 6, y: 12 },
    { x: 12, y: 12 },
    { x: 18, y: 12 },
  ];

  const shouldAnimate = () =>
    visible && kernMotion() === "full" && !document.hidden;

  const stop = () => {
    running = false;
    if (rafId) {
      window.cancelAnimationFrame(rafId);
      rafId = 0;
    }
    if (kernMotion() !== "full") setPts(still());
  };

  const tick = (now: number) => {
    if (!shouldAnimate()) {
      stop();
      return;
    }
    const target = pointsFor(currentMode, now);
    const dt = now - morphStart;
    if (morphStart > 0 && dt < MORPH_MS) {
      const ease = 1 - Math.pow(1 - dt / MORPH_MS, 3);
      setPts([
        {
          x: fromPoints[0].x + (target[0].x - fromPoints[0].x) * ease,
          y: fromPoints[0].y + (target[0].y - fromPoints[0].y) * ease,
        },
        {
          x: fromPoints[1].x + (target[1].x - fromPoints[1].x) * ease,
          y: fromPoints[1].y + (target[1].y - fromPoints[1].y) * ease,
        },
        {
          x: fromPoints[2].x + (target[2].x - fromPoints[2].x) * ease,
          y: fromPoints[2].y + (target[2].y - fromPoints[2].y) * ease,
        },
      ]);
    } else {
      setPts(target);
    }
    rafId = window.requestAnimationFrame(tick);
  };

  const start = () => {
    if (!shouldAnimate() || running) return;
    running = true;
    rafId = window.requestAnimationFrame(tick);
  };

  const sync = () => {
    if (shouldAnimate()) start();
    else stop();
  };

  createEffect(() => {
    const next = props.mode ?? "thinking";
    if (next !== currentMode) {
      fromPoints = pts();
      morphStart = performance.now();
      currentMode = next;
    }
  });

  createEffect(() => {
    kernMotion();
    sync();
  });

  onMount(() => {
    const observer =
      typeof IntersectionObserver !== "undefined"
        ? new IntersectionObserver((entries) => {
            visible = entries.some((entry) => entry.isIntersecting);
            sync();
          })
        : null;
    if (svgRef && observer) observer.observe(svgRef);
    const onVisibility = () => sync();
    document.addEventListener("visibilitychange", onVisibility);
    sync();

    onCleanup(() => {
      document.removeEventListener("visibilitychange", onVisibility);
      stop();
      observer?.disconnect();
    });
  });

  const size = () => props.size ?? 16;
  return (
    <svg
      ref={svgRef}
      class={`status-glyph ${props.class ?? ""}`}
      width={size()}
      height={size()}
      viewBox="0 0 24 24"
      aria-hidden="true"
    >
      <circle cx={pts()[0].x} cy={pts()[0].y} r="2.15" fill="currentColor" opacity="0.95" />
      <circle cx={pts()[1].x} cy={pts()[1].y} r="2.15" fill="currentColor" opacity="0.82" />
      <circle cx={pts()[2].x} cy={pts()[2].y} r="2.15" fill="currentColor" opacity="0.68" />
    </svg>
  );
}

/** Smoothly interpolates numeric counters (tokens, lines, items) like Solid Glass RollingNumber. */
export function RollingNumber(props: { value: number; class?: string }) {
  const [display, setDisplay] = createSignal(props.value);
  let raf = 0;

  createEffect(() => {
    const target = Math.max(0, Math.round(props.value));
    const startVal = display();
    if (startVal === target) return;
    if (kernMotion() === "off") {
      setDisplay(target);
      return;
    }
    const start = performance.now();
    const dur = 260;
    const step = (now: number) => {
      const p = Math.min(1, (now - start) / dur);
      const ease = 1 - Math.pow(1 - p, 3);
      setDisplay(Math.round(startVal + (target - startVal) * ease));
      if (p < 1) raf = window.requestAnimationFrame(step);
    };
    window.cancelAnimationFrame(raf);
    raf = window.requestAnimationFrame(step);
  });

  onCleanup(() => window.cancelAnimationFrame(raf));
  return <span class={`rolling-num ${props.class ?? ""}`}>{display().toLocaleString()}</span>;
}
