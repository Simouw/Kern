export function readStore<T>(key: string, fallback: T): T {
  try {
    const raw = localStorage.getItem(key);
    if (!raw) return fallback;
    return JSON.parse(raw) as T;
  } catch {
    return fallback;
  }
}

export function writeStore(key: string, value: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    /* Storage can be unavailable (private mode); the UI stays functional. */
  }
}

export function basename(path: string | null | undefined) {
  if (!path) return "—";
  const parts = path.split(/[\\/]/).filter(Boolean);
  return parts[parts.length - 1] ?? path;
}

export function modelKey(model: { providerID: string; modelID: string }) {
  return `${model.providerID}/${model.modelID}`;
}

export function modelLabel(value: string | null | undefined) {
  if (!value) return "Default model";
  const slash = value.indexOf("/");
  if (slash === -1) return value;
  return value.slice(slash + 1);
}

export function providerOf(value: string | null | undefined) {
  if (!value) return "";
  const slash = value.indexOf("/");
  return slash === -1 ? "" : value.slice(0, slash);
}

export function relativeTime(value: number, lang: "fr" | "en" = "fr") {
  if (!value) return "—";
  const stamp = value < 10_000_000_000 ? value * 1000 : value;
  const delta = Date.now() - stamp;
  const minute = 60_000;
  const hour = 60 * minute;
  const day = 24 * hour;
  if (delta < minute) return lang === "fr" ? "à l'instant" : "just now";
  if (delta < hour) {
    const count = Math.floor(delta / minute);
    return lang === "fr" ? `il y a ${count} min` : `${count} min ago`;
  }
  if (delta < day) {
    const count = Math.floor(delta / hour);
    return lang === "fr" ? `il y a ${count} h` : `${count} h ago`;
  }
  if (delta < 7 * day) {
    const count = Math.floor(delta / day);
    return lang === "fr"
      ? `il y a ${count} jour${count > 1 ? "s" : ""}`
      : `${count} day${count > 1 ? "s" : ""} ago`;
  }
  return new Date(stamp).toLocaleDateString(lang === "fr" ? "fr-FR" : "en-US", {
    day: "2-digit",
    month: "short",
    year: new Date(stamp).getFullYear() === new Date().getFullYear() ? undefined : "numeric",
  });
}

export function dateGroup(value: number, lang: "fr" | "en" = "fr") {
  const stamp = value < 10_000_000_000 ? value * 1000 : value;
  const now = new Date();
  const date = new Date(stamp);
  const startOfDay = (input: Date) =>
    new Date(input.getFullYear(), input.getMonth(), input.getDate()).getTime();
  const days = Math.round((startOfDay(now) - startOfDay(date)) / 86_400_000);
  if (days <= 0) return lang === "fr" ? "Aujourd'hui" : "Today";
  if (days === 1) return lang === "fr" ? "Hier" : "Yesterday";
  if (days < 7) return lang === "fr" ? "7 derniers jours" : "Previous 7 days";
  if (days < 30) return lang === "fr" ? "30 derniers jours" : "Previous 30 days";
  return date.toLocaleDateString(lang === "fr" ? "fr-FR" : "en-US", {
    month: "long",
    year: "numeric",
  });
}

export function compactNumber(value: number | undefined | null) {
  const number = value ?? 0;
  if (number >= 1_000_000) return `${(number / 1_000_000).toFixed(1)}M`;
  if (number >= 1000) return `${Math.round(number / 1000)}k`;
  return String(number);
}

export function shortPath(path: string | null | undefined, max = 52) {
  if (!path) return "—";
  if (path.length <= max) return path;
  return `…${path.slice(-(max - 1))}`;
}

export function isMac() {
  return /(Mac|iPod|iPhone|iPad)/.test(navigator.platform);
}

export function shortcut(key: string) {
  return isMac() ? `⌘${key}` : `Ctrl+${key}`;
}

export function matches(haystack: string, needle: string) {
  const query = needle.trim().toLowerCase();
  if (!query) return true;
  const value = haystack.toLowerCase();
  let index = 0;
  for (const char of query) {
    index = value.indexOf(char, index);
    if (index === -1) return false;
    index += 1;
  }
  return true;
}

export function todayLabel(lang: "fr" | "en" = "fr") {
  return new Date().toLocaleDateString(lang === "fr" ? "fr-FR" : "en-US", {
    weekday: "long",
    day: "numeric",
    month: "long",
  });
}
