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
  const key = () => ALIASES[props.name] ?? props.name;
  const paths = () => ui[key()] ?? ui["message-square"] ?? "";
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
      innerHTML={paths()}
    />
  );
}

export function BrandIcon(props: {
  name: string;
  size?: number;
  color?: string;
  class?: string;
}) {
  const paths = () => brands[props.name] ?? brands.openai ?? "";
  return (
    <svg
      class={`brand-icon ${props.class ?? ""}`}
      width={props.size ?? 18}
      height={props.size ?? 18}
      viewBox="0 0 24 24"
      fill={props.color ?? "currentColor"}
      fill-rule="evenodd"
      aria-hidden="true"
      innerHTML={paths()}
    />
  );
}

export const BRAND_COLORS: Record<string, string> = {
  openai: "currentColor",
  anthropic: "#d4a27f",
  claude: "#d97757",
  google: "#4285f4",
  gemini: "#8e75b2",
  deepseek: "#5786fe",
  groq: "#f55036",
  mistral: "#fa520f",
  xai: "currentColor",
  openrouter: "var(--text-secondary)",
  nvidia: "#76b900",
  qwen: "#6950ef",
  kimi: "currentColor",
  meta: "#0866ff",
  opencode: "currentColor",
  alibaba: "#ff6a00",
  ollama: "currentColor",
};

export function KernMark(props: {
  size?: number;
  working?: boolean;
  live?: boolean;
  forceHover?: boolean;
}) {
  const size = () => props.size ?? 30;
  const flight = () => (props.working && props.live !== false ? "flying" : "perched");
  return (
    <svg
      class={`kern-mark-svg ${props.forceHover ? "force-hover" : ""}`}
      width={size()}
      height={size()}
      viewBox="0 0 36 36"
      fill="none"
      aria-hidden="true"
      data-kern-flight={flight()}
      style={{ "flex-shrink": 0, display: "block" }}
    >
      <g class="kern-mark-group">
        <path
          d="M8.7 7H13V29H8.7C8.04 29 7.5 28.46 7.5 27.8V8.2C7.5 7.54 8.04 7 8.7 7Z"
          fill="var(--ember-fill, #E4683B)"
        />
        <path
          d="M22 7H27.6C28.35 7 28.76 7.87 28.29 8.45L20.4 18L28.29 27.55C28.76 28.13 28.35 29 27.6 29H22L15.1 19.65C14.7 19.1 14.7 16.9 15.1 16.35Z"
          fill="var(--ember-fill, #E4683B)"
        />
      </g>
    </svg>
  );
}
