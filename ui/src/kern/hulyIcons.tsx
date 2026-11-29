/**
 * Pro vector icon set for the Huly Workbench shell + official Huly animations
 * (SquareSpinner & huly.io directional CTA arrow).
 */

type IconDef = {
  viewBox: string;
  paths: string;
  stroke?: boolean;
};

export const HULY_SVG_PATHS: Record<string, IconDef> = {
  inbox: {
    viewBox: "0 0 24 24",
    stroke: true,
    paths: `<polyline points="22 12 16 12 14 15 10 15 8 12 2 12" /><path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z" />`,
  },
  notifications: {
    viewBox: "0 0 24 24",
    stroke: true,
    paths: `<path d="M10.268 21a2 2 0 0 0 3.464 0" /><path d="M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326" />`,
  },
  thread: {
    viewBox: "0 0 24 24",
    stroke: true,
    paths: `<path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z" />`,
  },
  search: {
    viewBox: "0 0 24 24",
    stroke: true,
    paths: `<circle cx="11" cy="11" r="8" /><path d="m21 21-4.3-4.3" />`,
  },
  settings: {
    viewBox: "0 0 24 24",
    stroke: true,
    paths: `<path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z" /><circle cx="12" cy="12" r="3" />`,
  },
  folder: {
    viewBox: "0 0 24 24",
    stroke: true,
    paths: `<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z" />`,
  },
  add: {
    viewBox: "0 0 24 24",
    stroke: true,
    paths: `<path d="M5 12h14" /><path d="M12 5v14" />`,
  },
  close: {
    viewBox: "0 0 24 24",
    stroke: true,
    paths: `<path d="M18 6 6 18" /><path d="m6 6 12 12" />`,
  },
  todoCheck: {
    viewBox: "0 0 24 24",
    stroke: true,
    paths: `<circle cx="12" cy="12" r="10" /><path d="m9 12 2 2 4-4" />`,
  },
  topmenu: {
    viewBox: "0 0 24 24",
    stroke: true,
    paths: `<rect width="18" height="18" x="3" y="3" rx="2" /><path d="M9 3v18" />`,
  },
  chevronRight: {
    viewBox: "0 0 24 24",
    stroke: true,
    paths: `<path d="m9 18 6-6-6-6" />`,
  },
  arrowRightCta: {
    viewBox: "0 0 17 9",
    paths: `<path fill-rule="evenodd" d="m12.495 0 4.495 4.495-4.495 4.495-.99-.99 2.805-2.805H0v-1.4h14.31L11.505.99z" clip-rule="evenodd" />`,
  },
  scribble: {
    viewBox: "0 0 24 24",
    stroke: true,
    paths: `<path d="M16 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V8Z" /><path d="M15 3v4a2 2 0 0 0 2 2h4" /><path d="M8 13h6" /><path d="M8 17h4" />`,
  },
  terminal: {
    viewBox: "0 0 24 24",
    stroke: true,
    paths: `<rect width="18" height="18" x="3" y="3" rx="2" /><path d="m8 9 3 3-3 3" /><path d="M13 15h3" />`,
  },
  git: {
    viewBox: "0 0 24 24",
    stroke: true,
    paths: `<line x1="6" x2="6" y1="3" y2="15" /><circle cx="18" cy="6" r="3" /><circle cx="6" cy="18" r="3" /><path d="M18 9a9 9 0 0 1-9 9" />`,
  },
  studio: {
    viewBox: "0 0 24 24",
    stroke: true,
    paths: `<rect width="18" height="18" x="3" y="3" rx="2" /><path d="M12 3v18" />`,
  },
  missions: {
    viewBox: "0 0 24 24",
    stroke: true,
    paths: `<circle cx="18" cy="18" r="3" /><circle cx="6" cy="6" r="3" /><path d="M6 21V9a9 9 0 0 0 9 9" />`,
  },
  problems: {
    viewBox: "0 0 24 24",
    stroke: true,
    paths: `<circle cx="12" cy="12" r="10" /><line x1="12" x2="12" y1="8" y2="12" /><line x1="12" x2="12.01" y1="16" y2="16" />`,
  },
  re: {
    viewBox: "0 0 24 24",
    stroke: true,
    paths: `<path d="M3 7V5a2 2 0 0 1 2-2h2" /><path d="M17 3h2a2 2 0 0 1 2 2v2" /><path d="M21 17v2a2 2 0 0 1-2 2h-2" /><path d="M7 21H5a2 2 0 0 1-2-2v-2" /><circle cx="11.5" cy="11.5" r="4" /><path d="m14.5 14.5 3 3" />`,
  },
};

export function HulyIcon(props: { name: string; size?: number; class?: string }) {
  const def = () => HULY_SVG_PATHS[props.name] ?? HULY_SVG_PATHS.thread;
  return (
    <svg
      class={`huly-svg ${props.class ?? ""}`}
      width={props.size ?? 16}
      height={props.size ?? 16}
      viewBox={def().viewBox}
      fill={def().stroke ? "none" : "currentColor"}
      stroke={def().stroke ? "currentColor" : "none"}
      stroke-width={def().stroke ? "1.85" : undefined}
      stroke-linecap={def().stroke ? "round" : undefined}
      stroke-linejoin={def().stroke ? "round" : undefined}
      aria-hidden="true"
      innerHTML={def().paths}
    />
  );
}

/** Authentic Huly 4-point box-shadow SquareSpinner extracted from SquareSpinner.svelte */
export function HulySquareSpinner(props: { size?: "small" | "medium" }) {
  return (
    <span class={`huly-sq-spinner ${props.size === "small" ? "sm" : "md"}`} aria-hidden="true">
      <span class="huly-sq-loader" />
    </span>
  );
}
