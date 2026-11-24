import { BRAND_ICONS, UI_ICONS } from "./icon-paths";

const ui = UI_ICONS as Record<string, string>;
const brands = BRAND_ICONS as Record<string, string>;

const ALIASES: Record<string, string> = {
  chat: "message-square",
  sliders: "sliders-horizontal",
  branch: "git-branch",
  sparkle: "sparkles",
  send: "arrow-up",
  close: "x",
  trash: "trash-2",
  "check-circle": "circle-check",
  "x-circle": "circle-x",
  alert: "alert-triangle",
  stop: "square",
  refresh: "refresh-cw",
  columns: "columns-2",
  expand: "maximize-2",
  minimize: "minimize-2",
  code: "code-2",
  diff: "file-diff",
  edit: "pencil",
  retry: "rotate-ccw",
  external: "external-link",
  dots: "ellipsis",
  more: "more-horizontal",
  grid: "grid-2x2",
  mute: "volume-x",
  key: "key-round",
  maximize: "maximize-2",
  "star-filled": "star",
};

export type IconName = keyof typeof UI_ICONS;
export type BrandName = keyof typeof BRAND_ICONS;

export function Icon(props: {
  name: string;
  size?: number;
  stroke?: number;
  class?: string;
}) {
  const key = ALIASES[props.name] ?? props.name;
  const paths = ui[key] ?? ui["message-square"] ?? "";
  return (
    <svg
      class={`icon ${props.class ?? ""}`}
      width={props.size ?? 18}
      height={props.size ?? 18}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width={props.stroke ?? 1.8}
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
      innerHTML={paths}
    />
  );
}

export function BrandIcon(props: {
  name: string;
  size?: number;
  color?: string;
  class?: string;
}) {
  const paths = brands[props.name] ?? brands.openai ?? "";
  return (
    <svg
      class={`brand-icon ${props.class ?? ""}`}
      width={props.size ?? 18}
      height={props.size ?? 18}
      viewBox="0 0 24 24"
      fill={props.color ?? "currentColor"}
      fill-rule="evenodd"
      aria-hidden="true"
      innerHTML={paths}
    />
  );
}

export const BRAND_COLORS: Record<string, string> = {
  openai: "#f5f5f7",
  anthropic: "#d4a27f",
  claude: "#d97757",
  google: "#4285f4",
  gemini: "#8e75b2",
  deepseek: "#5786fe",
  groq: "#f55036",
  mistral: "#fa520f",
  xai: "#f5f5f7",
  openrouter: "#94a3b8",
  nvidia: "#76b900",
  qwen: "#6950ef",
  kimi: "#f5f5f7",
  meta: "#0866ff",
  opencode: "#f5f5f7",
  alibaba: "#ff6a00",
  ollama: "#f5f5f7",
};

export function KernMark(props: { size?: number }) {
  const size = props.size ?? 30;
  return (
    <span class="kern-mark" style={{ width: `${size}px`, height: `${size}px` }} aria-hidden="true">
      <svg
        viewBox="0 0 24 24"
        width={Math.round(size * 0.62)}
        height={Math.round(size * 0.62)}
        fill="none"
        stroke="currentColor"
        stroke-width="2.1"
        stroke-linecap="round"
        stroke-linejoin="round"
      >
        <path d="M8 4.5v5.2M8 14.3v5.2M8 12l6.8-7.5M8 12l6.8 7.5" />
        <path d="M4.8 15.2 11.2 8.8" stroke="rgba(8,9,11,.95)" stroke-width="2.8" />
      </svg>
    </span>
  );
}
