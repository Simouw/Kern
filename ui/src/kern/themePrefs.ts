import { createEffect, createSignal } from "solid-js";

export type KernTheme = "obsidian" | "bone";
export type KernAccent = "ember" | "cobalt" | "jade" | "violet" | "amber" | "crimson";
export type KernDensity = "comfortable" | "compact";
export type KernMotion = "full" | "reduced" | "off";

export const ACCENT_OPTIONS: Array<{
  id: KernAccent;
  label: string;
  darkHex: string;
  lightHex: string;
}> = [
  { id: "ember", label: "Ember", darkHex: "#E4683B", lightHex: "#C44A22" },
  { id: "cobalt", label: "Cobalt", darkHex: "#5496F5", lightHex: "#2563EB" },
  { id: "jade", label: "Jade", darkHex: "#3DBA82", lightHex: "#177A50" },
  { id: "violet", label: "Violet", darkHex: "#9B7DF7", lightHex: "#6D42D8" },
  { id: "amber", label: "Amber", darkHex: "#DCA02C", lightHex: "#9E6500" },
  { id: "crimson", label: "Crimson", darkHex: "#EC5E70", lightHex: "#C72C48" },
];

type StoredPrefs = {
  theme?: KernTheme;
  accent?: KernAccent;
  density?: KernDensity;
  motion?: KernMotion;
  liveLogo?: boolean;
  sound?: boolean;
};

const STORAGE_KEY = "kern.ui.prefs.v1";

function loadInitial(): StoredPrefs {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (raw) return JSON.parse(raw) as StoredPrefs;
  } catch {
    // ignore storage errors
  }
  return {};
}

const initial = loadInitial();

export const [kernTheme, setKernTheme] = createSignal<KernTheme>(initial.theme ?? "obsidian");
export const [kernAccent, setKernAccent] = createSignal<KernAccent>(initial.accent ?? "ember");
export const [kernDensity, setKernDensity] = createSignal<KernDensity>(initial.density ?? "comfortable");
export const [kernMotion, setKernMotion] = createSignal<KernMotion>(initial.motion ?? "full");
export const [kernLiveLogo, setKernLiveLogo] = createSignal<boolean>(initial.liveLogo ?? true);
export const [kernSound, setKernSound] = createSignal<boolean>(initial.sound ?? true);

export function buildKernFaviconHref(hex: string) {
  const c = encodeURIComponent(hex || "#E4683B");
  return `data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 36 36'%3E%3Cpath d='M8.7 7H13V29H8.7C8.04 29 7.5 28.46 7.5 27.8V8.2C7.5 7.54 8.04 7 8.7 7Z' fill='${c}'/%3E%3Cpath d='M22 7H27.6C28.35 7 28.76 7.87 28.29 8.45L20.4 18L28.29 27.55C28.76 28.13 28.35 29 27.6 29H22L15.1 19.65C14.7 19.1 14.7 16.9 15.1 16.35Z' fill='${c}'/%3E%3C/svg%3E`;
}

export function initThemeSync() {
  createEffect(() => {
    const theme = kernTheme();
    const accent = kernAccent();
    const density = kernDensity();
    const motion = kernMotion();
    const liveLogo = kernLiveLogo();
    const sound = kernSound();

    const root = document.documentElement;
    root.setAttribute("data-theme", theme);
    root.setAttribute("data-accent", accent);
    root.setAttribute("data-density", density);
    root.setAttribute("data-motion", motion);
    root.setAttribute("data-shell", "huly");
    root.style.colorScheme = theme === "bone" ? "light" : "dark";

    const accentObj = ACCENT_OPTIONS.find((a) => a.id === accent) ?? ACCENT_OPTIONS[0];
    const hex = theme === "bone" ? accentObj.lightHex : accentObj.darkHex;

    let link = document.querySelector<HTMLLinkElement>('link[rel="icon"]');
    if (!link) {
      link = document.createElement("link");
      link.rel = "icon";
      link.type = "image/svg+xml";
      document.head.appendChild(link);
    }
    link.href = buildKernFaviconHref(hex);

    const metaTheme = document.querySelector<HTMLMetaElement>('meta[name="theme-color"]');
    if (metaTheme) metaTheme.content = theme === "bone" ? "#F3EEE4" : "#0A0A08";

    try {
      window.localStorage.setItem(
        STORAGE_KEY,
        JSON.stringify({ theme, accent, density, motion, liveLogo, sound }),
      );
    } catch {
      // ignore
    }
  });
}
