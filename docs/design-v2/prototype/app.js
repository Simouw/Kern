/* ==========================================================================
   Kern — design prototype
   Vanilla JS, no build step. Mock data only.
   ========================================================================== */

const app = document.getElementById("app");

/* ------------------------------------------------------------------ utils */

const esc = (value = "") =>
  String(value).replace(/[&<>"']/g, (ch) => ({
    "&": "&amp;",
    "<": "&lt;",
    ">": "&gt;",
    '"': "&quot;",
    "'": "&#39;",
  }[ch]));

const clamp = (value, min, max) => Math.min(max, Math.max(min, value));

const iconAlias = {
  chat: "message-square",
  sliders: "sliders-horizontal",
  branch: "git-branch",
  sparkle: "sparkles",
  "arrow-up": "arrow-up",
  "arrow-left": "arrow-left",
  "arrow-right": "arrow-right",
  "chevron-down": "chevron-down",
  "chevron-right": "chevron-right",
  "chevron-left": "chevron-left",
  close: "x",
  pin: "pin",
  archive: "archive",
  trash: "trash-2",
  check: "check",
  "check-circle": "circle-check",
  alert: "alert-triangle",
  shield: "shield",
  clock: "clock",
  play: "play",
  stop: "square",
  refresh: "refresh-cw",
  target: "target",
  columns: "columns-2",
  expand: "maximize-2",
  minimize: "minimize-2",
  code: "code-2",
  file: "file",
  diff: "file-diff",
  terminal: "terminal",
  cpu: "cpu",
  paperclip: "paperclip",
  image: "image",
  edit: "pencil",
  copy: "copy",
  retry: "rotate-ccw",
  external: "external-link",
  lock: "lock",
  globe: "globe",
  command: "command",
  dots: "ellipsis",
  more: "more-horizontal",
  grid: "grid-2x2",
  list: "list",
  inbox: "inbox",
  filter: "filter",
  volume: "volume-2",
  mute: "volume-x",
  eye: "eye",
  "eye-off": "eye-off",
  zap: "zap",
  layers: "layers",
  database: "database",
  key: "key-round",
  wallet: "wallet",
  gauge: "gauge",
  keyboard: "keyboard",
  "panel-left": "panel-left",
  "panel-right": "panel-right",
  moon: "moon",
  sun: "sun",
  info: "info",
  circle: "circle",
  user: "user",
};

const icon = (name, size = 18, extra = "", stroke = 1.8) => {
  const key = iconAlias[name] || name;
  const paths = (window.UI_ICONS && (window.UI_ICONS[key] || window.UI_ICONS[name])) || "";
  return `<svg class="icon ${extra}" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${stroke}" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${paths}</svg>`;
};

const brandAlias = {
  "openai": "openai",
  "anthropic": "anthropic",
  "claude": "claude",
  "google": "google",
  "gemini": "gemini",
  "deepseek": "deepseek",
  "groq": "groq",
  "mistral": "mistral",
  "xai": "xai",
  "openrouter": "openrouter",
  "nvidia": "nvidia",
  "qwen": "qwen",
  "kimi": "kimi",
  "meta": "meta",
  "opencode": "opencode",
  "alibaba": "alibaba",
  "ollama": "ollama",
};

const brandIcon = (name, size = 18, color = "currentColor", extra = "") => {
  const key = brandAlias[name] || name;
  const paths = (window.BRAND_ICONS && (window.BRAND_ICONS[key] || window.BRAND_ICONS[name])) || "";
  return `<svg class="brand-icon ${extra}" width="${size}" height="${size}" viewBox="0 0 24 24" fill="${color}" fill-rule="evenodd" aria-hidden="true">${paths}</svg>`;
};
const mark = (size = 30) => `
  <span class="kern-mark" style="width:${size}px;height:${size}px" aria-hidden="true">
    <svg viewBox="0 0 24 24" width="${Math.round(size * 0.62)}" height="${Math.round(size * 0.62)}" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round">
      <path d="M8 4.5v5.2M8 14.3v5.2M8 12l6.8-7.5M8 12l6.8 7.5"/>
      <path d="M4.8 15.2 11.2 8.8" stroke="rgba(8,9,11,.95)" stroke-width="2.8"/>
    </svg>
  </span>`;

/* ------------------------------------------------------------------- data */

const spaces = [
  { id: "aurora", name: "Aurora", path: "~/code/aurora", branch: "feat/auth-settings", color: "#7A9CC6", glyph: "A" },
  { id: "northwind", name: "Northwind", path: "~/code/northwind", branch: "main", color: "#74B3A8", glyph: "N" },
  { id: "personal", name: "Personal", path: "~/code/personal", branch: "main", color: "#A08CC6", glyph: "P" },
];

const statusText = {
  working: "Working",
  attention: "Needs approval",
  failed: "Failed",
  done: "Done",
  idle: "Idle",
};

const chatStore = {
  aurora: [
    {
      id: "auth-flow",
      title: "Refine the auth flow",
      time: "12:41",
      group: "Today",
      status: "attention",
      pinned: true,
      read: true,
      messages: [
        {
          role: "user",
          time: "12:38",
          text: "The settings screen is getting crowded. Can you simplify the auth section and keep the device flow?",
        },
        {
          role: "agent",
          time: "12:38",
          html: `<p>I’ll inspect the settings screen and the auth API, then simplify the section without changing the device flow.</p>`,
        },
        {
          role: "agent",
          time: "12:39",
          tool: {
            key: "explore",
            kind: "explore",
            label: "Explored 6 files · 3 searches",
            time: "12s",
            rows: [
              { name: "read", target: "src/components/Settings.tsx", meta: "142 lines" },
              { name: "read", target: "src/api/auth.ts", meta: "88 lines" },
              { name: "grep", target: "device flow", meta: "6 matches" },
              { name: "glob", target: "**/settings*", meta: "4 files" },
              { name: "read", target: "src/styles/settings.css", meta: "210 lines" },
              { name: "list", target: "src/components/auth", meta: "8 files" },
            ],
          },
        },
        {
          role: "agent",
          time: "12:39",
          html: `<p>The auth section currently mixes three concerns: provider keys, Console device flow, and the session token. I’ll split them into three blocks and move the token to <strong>Advanced</strong>.</p>`,
          code: {
            lang: "tsx",
            lines: [
              '<span class="tok-key">export function</span> <span class="tok-fn">AuthSettings</span>() {',
              '  <span class="tok-key">return</span> (',
              '    &lt;<span class="tok-fn">Section</span> title=<span class="tok-str">"Authentication"</span>&gt;',
              '      &lt;<span class="tok-fn">DeviceFlow</span> /&gt;',
              '      &lt;<span class="tok-fn">ProviderKeys</span> /&gt;',
              '      &lt;<span class="tok-fn">Advanced</span>&gt;',
              '        &lt;<span class="tok-fn">SessionToken</span> /&gt;',
              '      &lt;/<span class="tok-fn">Advanced</span>&gt;',
              '    &lt;/<span class="tok-fn">Section</span>&gt;',
              '  );',
              '}',
            ],
          },
        },
        {
          role: "agent",
          time: "12:40",
          tool: {
            key: "edit",
            kind: "edit",
            label: "Edited 2 files · +42 −8",
            time: "4s",
            rows: [
              { name: "edit", target: "src/components/Settings.tsx", meta: "+34 −6", ok: true },
              { name: "edit", target: "src/components/auth/DeviceFlow.tsx", meta: "+8 −2", ok: true },
            ],
          },
        },
        {
          role: "agent",
          time: "12:40",
          tool: {
            key: "run",
            kind: "run",
            label: "Ran 3 commands · 3 passed",
            time: "18s",
            rows: [
              { name: "npm test", target: "exit 0", meta: "8.2s", ok: true },
              { name: "npm run lint", target: "exit 0", meta: "2.1s", ok: true },
              { name: "npm run build", target: "exit 0", meta: "7.7s", ok: true },
            ],
          },
        },
        {
          role: "agent",
          time: "12:41",
          html: `<p>Done. The device flow now lives in its own block, and the token is only shown in Advanced. Tests and build pass.</p>`,
          changes: { files: 5, add: 128, del: 42 },
        },
      ],
    },
    {
      id: "flaky-test",
      title: "Fix the flaky test",
      time: "11:18",
      group: "Today",
      status: "working",
      pinned: false,
      read: true,
      messages: [
        { role: "user", time: "11:02", text: "The auth test fails intermittently on CI. Can you find the race condition?" },
        { role: "agent", time: "11:03", html: `<p>I’m reproducing it locally with repeated runs and inspecting the async setup.</p>` },
        {
          role: "agent",
          time: "11:10",
          tool: {
            key: "run",
            kind: "run",
            label: "Ran 12 test runs · 2 failed",
            time: "1m 42s",
            rows: [
              { name: "npm test -- --repeat 10", target: "8 passed, 2 failed", meta: "1m 38s", ok: false },
            ],
          },
        },
        { role: "agent", time: "11:18", html: `<p>I found a missing await in the fixture setup. I’m applying the fix and re-running the suite.</p>` },
      ],
    },
    {
      id: "api-contract",
      title: "Review the API contract",
      time: "Yesterday",
      group: "Yesterday",
      status: "done",
      pinned: false,
      read: false,
      messages: [
        { role: "user", time: "Yesterday", text: "Review the API contract before we ship the SDK." },
        { role: "agent", time: "Yesterday", html: `<p>I checked the request/response shapes, error codes, and versioning. Two fields need to be optional and one error code is undocumented.</p>` },
        { role: "agent", time: "Yesterday", html: `<p>I wrote the findings in <strong>docs/api-contract.md</strong>.</p>`, changes: { files: 1, add: 38, del: 2 } },
      ],
    },
    {
      id: "settings-redesign",
      title: "Ship the settings redesign",
      time: "Yesterday",
      group: "Yesterday",
      status: "idle",
      pinned: true,
      read: true,
      messages: [],
    },
    {
      id: "empty-states",
      title: "Polish the empty states",
      time: "Mon",
      group: "Previous 7 days",
      status: "done",
      pinned: false,
      read: true,
      messages: [
        { role: "user", time: "Mon", text: "Make the empty states feel intentional." },
        { role: "agent", time: "Mon", html: `<p>I added copy, a monogram, and a single next action for each empty state.</p>`, changes: { files: 3, add: 54, del: 12 } },
      ],
    },
  ],
  northwind: [
    {
      id: "build-failure",
      title: "Build failure on main",
      time: "10:02",
      group: "Today",
      status: "failed",
      pinned: false,
      read: false,
      messages: [
        { role: "user", time: "09:58", text: "The build is broken on main. Find and fix it." },
        { role: "agent", time: "10:00", html: `<p>The build fails because <code>@types/node</code> was bumped to a version incompatible with the current TypeScript config.</p>` },
        { role: "agent", time: "10:02", html: `<p>I pinned the version and re-ran the build. It still fails in the packaging step; I need your call on the Node version.</p>` },
      ],
    },
    {
      id: "migration",
      title: "Migrate the database",
      time: "Yesterday",
      group: "Yesterday",
      status: "working",
      pinned: false,
      read: true,
      messages: [
        { role: "user", time: "Yesterday", text: "Migrate the sessions table to the new schema." },
        { role: "agent", time: "Yesterday", html: `<p>I’m writing the migration and the rollback path, then I’ll run it against a temp copy.</p>` },
      ],
    },
  ],
  personal: [
    {
      id: "portfolio",
      title: "Portfolio refresh",
      time: "Sun",
      group: "Previous 7 days",
      status: "idle",
      pinned: false,
      read: true,
      messages: [
        { role: "user", time: "Sun", text: "Tighten the typography and remove the gradient." },
        { role: "agent", time: "Sun", html: `<p>I’ll keep the layout and replace the gradient with a solid warm surface.</p>` },
      ],
    },
  ],
};

const models = [
  { id: "openai/gpt-5", name: "GPT-5", provider: "OpenAI", providerBrand: "openai", modelBrand: "openai", context: "400k", tags: "tools, reasoning", favorite: true, available: true },
  { id: "anthropic/claude-sonnet-4.5", name: "Claude Sonnet 4.5", provider: "Anthropic", providerBrand: "anthropic", modelBrand: "claude", context: "200k", tags: "tools, reasoning", favorite: true, available: true },
  { id: "google/gemini-2.5-pro", name: "Gemini 2.5 Pro", provider: "Google", providerBrand: "google", modelBrand: "gemini", context: "1M", tags: "tools", favorite: false, available: true },
  { id: "opencode-go/deepseek-v4.1-flash", name: "DeepSeek V4.1 Flash", provider: "OpenCode Go", providerBrand: "opencode", modelBrand: "deepseek", context: "128k", tags: "tools", favorite: false, available: true },
  { id: "groq/llama-4-scout", name: "Llama 4 Scout", provider: "Groq", providerBrand: "groq", modelBrand: "meta", context: "128k", tags: "fast", favorite: false, available: true },
  { id: "mistral/mistral-large", name: "Mistral Large", provider: "Mistral", providerBrand: "mistral", modelBrand: "mistral", context: "128k", tags: "tools", favorite: false, available: false },
  { id: "xai/grok-3", name: "Grok 3", provider: "xAI", providerBrand: "xai", modelBrand: "xai", context: "131k", tags: "reasoning", favorite: false, available: false },
  { id: "qwen/qwen3-coder", name: "Qwen3 Coder", provider: "Alibaba", providerBrand: "alibaba", modelBrand: "qwen", context: "256k", tags: "tools, code", favorite: false, available: true },
  { id: "moonshot/kimi-k2", name: "Kimi K2", provider: "Moonshot", providerBrand: "kimi", modelBrand: "kimi", context: "256k", tags: "tools, code", favorite: false, available: true },
  { id: "openrouter/claude-sonnet-4.5", name: "Claude Sonnet 4.5", provider: "OpenRouter", providerBrand: "openrouter", modelBrand: "claude", context: "200k", tags: "routed", favorite: false, available: true },
  { id: "nvidia/llama-3.1-nemotron", name: "Nemotron 3.1", provider: "NVIDIA", providerBrand: "nvidia", modelBrand: "meta", context: "128k", tags: "fast", favorite: false, available: false },
];

const chatModelMap = {
  "auth-flow": "anthropic/claude-sonnet-4.5",
  "flaky-test": "openai/gpt-5",
  "api-contract": "google/gemini-2.5-pro",
  "settings-redesign": "opencode-go/deepseek-v4.1-flash",
  "empty-states": "qwen/qwen3-coder",
  "build-failure": "opencode-go/deepseek-v4.1-flash",
  "migration": "groq/llama-4-scout",
  "portfolio": "mistral/mistral-large",
};

const brandColors = {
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

const providerBrands = {
  OpenAI: "openai",
  Anthropic: "anthropic",
  Google: "google",
  "OpenCode Go": "opencode",
  Groq: "groq",
  Mistral: "mistral",
  xAI: "xai",
  Alibaba: "alibaba",
  Moonshot: "kimi",
  OpenRouter: "openrouter",
  NVIDIA: "nvidia",
};
const providerBrand = (name) => providerBrands[name] || "openai";

const modelIdForChat = (chat) => chat.modelId || chatModelMap[chat.id] || state.model;
const modelForChat = (chat) => models.find((model) => model.id === modelIdForChat(chat)) || models[0];

const notifications = [
  {
    id: "n1",
    type: "attention",
    space: "Aurora",
    title: "Approve npm test",
    detail: "Shell · execute in ~/code/aurora",
    chatId: "auth-flow",
    actions: ["allow", "deny", "open"],
    when: "12:41",
  },
  {
    id: "n2",
    type: "failed",
    space: "Northwind",
    title: "Build failed on main",
    detail: "exit 1 · packaging step",
    chatId: "build-failure",
    actions: ["open"],
    when: "10:02",
  },
  {
    id: "n3",
    type: "done",
    space: "Aurora",
    title: "Auth flow ready",
    detail: "5 files changed · tests passed",
    chatId: "auth-flow",
    actions: ["open"],
    when: "12:41",
  },
];

const queueSeed = {
  "auth-flow": [
    { id: "q1", text: "Also update the README", steer: false },
    { id: "q2", text: "Run the e2e tests", steer: false },
  ],
};

const files = [
  { path: "src/components/Settings.tsx", status: "M", add: 34, del: 6, staged: true },
  { path: "src/components/auth/DeviceFlow.tsx", status: "M", add: 8, del: 2, staged: false },
  { path: "src/components/auth/SessionToken.tsx", status: "A", add: 46, del: 0, staged: false },
  { path: "src/styles/settings.css", status: "M", add: 28, del: 22, staged: false },
  { path: "docs/auth.md", status: "M", add: 12, del: 12, staged: false },
];

const gitDiff = [
  { line: "@@ -142,10 +142,18 @@ export function Settings() {", kind: "meta" },
  { line: "   return (", kind: "" },
  { line: "     <Page title=\"Settings\">", kind: "" },
  { line: "-      <AuthSection />", kind: "del" },
  { line: "+      <Section title=\"Authentication\">", kind: "add" },
  { line: "+        <DeviceFlow />", kind: "add" },
  { line: "+        <ProviderKeys />", kind: "add" },
  { line: "+        <Advanced>", kind: "add" },
  { line: "+          <SessionToken />", kind: "add" },
  { line: "+        </Advanced>", kind: "add" },
  { line: "+      </Section>", kind: "add" },
  { line: "     </Page>", kind: "" },
  { line: "   );", kind: "" },
];

const gitCommits = [
  { hash: "a1c9f3e", subject: "Split auth settings into focused blocks", author: "you", when: "12:41" },
  { hash: "7b2d1aa", subject: "Add device flow status to Console card", author: "you", when: "Yesterday" },
  { hash: "3e8c0d2", subject: "Move session token to Advanced", author: "you", when: "Yesterday" },
  { hash: "9f4a6b1", subject: "Polish settings spacing and hairlines", author: "you", when: "Mon" },
];

const gitBranches = [
  { name: "feat/auth-settings", current: true, ahead: 3, behind: 0 },
  { name: "main", current: false, ahead: 0, behind: 0 },
  { name: "fix/flaky-auth-test", current: false, ahead: 2, behind: 1 },
  { name: "chore/deps", current: false, ahead: 0, behind: 4 },
];

const gitPulls = [
  { number: 128, title: "Split auth settings into focused blocks", head: "feat/auth-settings", base: "main", state: "open" },
  { number: 126, title: "Add Console device flow status", head: "feat/device-flow", base: "main", state: "merged" },
];

const gitIssues = [
  { number: 84, title: "Token should be hidden by default", state: "open" },
  { number: 81, title: "Device flow code expires too fast", state: "open" },
];

const gitReleases = [
  { tag: "v0.8.0", name: "Settings refresh", state: "draft" },
  { tag: "v0.7.2", name: "Stability", state: "published" },
];

const projectsUsage = [
  { label: "Rolling", percent: 42, reset: "4h 12m" },
  { label: "Weekly", percent: 68, reset: "2d 4h" },
  { label: "Monthly", percent: 31, reset: "18d" },
];

/* ------------------------------------------------------------------ state */

let lastStatus = new Map();
let statusChanges = new Set();

function storedSortMode() {
  try {
    return localStorage.getItem("kern.sidebar.sort") === "project" ? "project" : "date";
  } catch {
    return "date";
  }
}

const state = {
  locked: false,
  onboarding: false,
  onboardStep: 0,
  currentSpace: "aurora",
  activeChat: "auth-flow",
  sortMode: storedSortMode(),
  tabs: {
    aurora: ["auth-flow", "flaky-test", "api-contract"],
    northwind: ["build-failure"],
    personal: ["portfolio"],
  },
  mobileTab: "chats",
  spaceMenu: false,
  toolMenu: false,
  composerMenu: null,
  chatMenu: null,
  queueMenu: null,
  notificationsOpen: false,
  notifPanel: false,
  notifFilter: "needs",
  dismissedNotifications: [],
  spotlight: false,
  spotlightQuery: "",
  spotlightIndex: 0,
  studio: {
    select: false,
    annotation: null,
    expanded: false,
  },
  studioOpenBySpace: { aurora: false, northwind: false, personal: false },
  recrafter: false,
  info: false,
  modelPicker: false,
  modelQuery: "",
  modelCatalog: false,
  catalogProvider: null,
  catalogQuery: "",
  recentModels: ["anthropic/claude-sonnet-4.5", "openai/gpt-5"],
  model: "anthropic/claude-sonnet-4.5",
  agent: "build",
  fullAccessConfirm: false,
  fullAccessEnabled: false,
  projectPicker: false,
  projectQuery: "",
  settings: null,
  settingsSection: "general",
  appearance: {
    density: "Auto",
    glass: "Full",
    motion: "Full",
    sounds: true,
    textSize: "M",
    startup: "Last chat",
    badge: "Count",
  },
  git: false,
  gitSection: "changes",
  gitSelectedFile: "src/components/Settings.tsx",
  gitConfirm: {},
  gitMessage: "",
  dialog: null,
  toast: null,
  composer: "",
  composerFocus: false,
  approval: { chatId: "auth-flow", open: true, allowed: null, noteOpen: false, note: "" },
  queues: JSON.parse(JSON.stringify(queueSeed)),
  studioAttachments: [],
  expandedTools: {},
  streaming: false,
  windows: {
    studio: { x: null, y: null, w: 560, h: 430 },
    info: { x: null, y: null, w: 360, h: 500 },
    model: { x: null, y: null, w: 460, h: 560 },
  },
};

/* --------------------------------------------------------------- accessors */

const spaceById = (id) => spaces.find((space) => space.id === id) || spaces[0];
const currentSpace = () => spaceById(state.currentSpace);
const chatsOf = (spaceId) => chatStore[spaceId] || [];
const currentTabs = () => state.tabs[state.currentSpace] || [];
const findChat = (id) => {
  for (const space of spaces) {
    const chat = chatsOf(space.id).find((item) => item.id === id);
    if (chat) return { chat, space };
  }
  return { chat: null, space: currentSpace() };
};
const activeChat = () => findChat(state.activeChat).chat;
const activeSpace = () => findChat(state.activeChat).space;
const queueFor = (chatId) => state.queues[chatId] || [];
const studioOpen = () => Boolean(state.studioOpenBySpace[state.currentSpace]);
const visibleNotifications = () =>
  notifications.filter((notification) => !state.dismissedNotifications.includes(notification.id));
const blockingNotifications = () =>
  visibleNotifications().filter((notification) => notification.type === "attention" || notification.type === "failed");

function stateGlyph(chat) {
  if (chat.status === "working") return `<span class="row-state working" title="Working">${icon("pencil", 13)}</span>`;
  if (chat.status === "attention") return `<span class="row-state attention" title="Needs attention">${icon("bell", 13)}</span>`;
  if (chat.status === "failed") return `<span class="row-state failed" title="Failed">${icon("alert", 13)}</span>`;
  if (chat.status === "done") return `<span class="row-state done" title="Done">${icon("check-circle", 13)}</span>`;
  return "";
}

function statusAvatar(chat, size = 26, compact = false) {
  const model = modelForChat(chat);
  const brand = model.modelBrand || "openai";
  let overlay = "";
  if (chat.status === "working") {
    overlay = `<span class="avatar-state working">${icon("edit", compact ? 7 : 9, "", 2.3)}</span>`;
  } else if (chat.status === "attention") {
    overlay = `<span class="avatar-state attention">${icon("bell", compact ? 7 : 9, "", 2.3)}</span>`;
  } else if (chat.status === "failed") {
    overlay = `<span class="avatar-state failed">${icon("alert", compact ? 7 : 9, "", 2.3)}</span>`;
  } else if (chat.status === "done") {
    overlay = compact
      ? `<span class="avatar-state done">${icon("check", 7, "", 2.4)}</span>`
      : `<span class="avatar-zzz" aria-hidden="true"><i>z</i><i>z</i><i>z</i></span>`;
  }
  const animate = statusChanges.has(chat.id) ? "status-animate" : "";
  const liveWorking = !compact && chat.id === state.activeChat && chat.status === "working" ? "live-working" : "";
  return `<span class="model-avatar ${chat.status} ${compact ? "compact" : ""} ${animate} ${liveWorking}" style="--avatar-size:${size}px" title="${statusText[chat.status] || chat.status} · ${esc(model.name)}" aria-label="${statusText[chat.status] || chat.status} · ${esc(model.name)}">
    ${brandIcon(brand, Math.round(size * 0.56))}
    ${overlay}
  </span>`;
}

/* ---------------------------------------------------------------- actions */

function setSortMode(mode) {
  state.sortMode = mode === "project" ? "project" : "date";
  try {
    localStorage.setItem("kern.sidebar.sort", state.sortMode);
  } catch {
    /* storage can be unavailable; the switch still works */
  }
  render();
}

let toastTimer;
function showToast(message, tone = "success") {
  state.toast = { message, tone };
  render();
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    state.toast = null;
    render();
  }, 2600);
}

function openDialog(dialog) {
  state.dialog = dialog;
  render({ focus: "dialog-input" });
}

function closeDialog() {
  state.dialog = null;
  render();
}

function openChat(id, { mobile = false } = {}) {
  const { chat, space } = findChat(id);
  if (!chat) return;
  state.currentSpace = space.id;
  state.activeChat = id;
  if (chat.modelId) state.model = chat.modelId;
  else if (chatModelMap[chat.id]) state.model = chatModelMap[chat.id];
  if (!state.tabs[space.id]) state.tabs[space.id] = [];
  if (!state.tabs[space.id].includes(id)) state.tabs[space.id].push(id);
  state.spaceMenu = false;
  state.toolMenu = false;
  state.chatMenu = null;
  state.queueMenu = null;
  state.composerMenu = null;
  if (mobile || window.innerWidth <= 819) state.mobileTab = "chat";
  state.composer = "";
  render({ scrollToLastUser: true });
}

function closeTab(id, event) {
  event?.stopPropagation();
  const spaceId = state.currentSpace;
  const tabs = state.tabs[spaceId] || [];
  const index = tabs.indexOf(id);
  state.tabs[spaceId] = tabs.filter((tab) => tab !== id);
  if (state.activeChat === id) {
    const next = state.tabs[spaceId][Math.max(0, index - 1)] || state.tabs[spaceId][0];
    if (next) state.activeChat = next;
    else state.activeChat = null;
  }
  if (state.activeChat) state.activeChat && render({ scrollBottom: true });
  else render();
}

function createChat(spaceId) {
  const id = `new-${Date.now()}`;
  const chat = {
    id,
    title: "New chat",
    time: "now",
    group: "Today",
    status: "idle",
    pinned: false,
    read: true,
    modelId: state.model,
    messages: [],
  };
  if (!chatStore[spaceId]) chatStore[spaceId] = [];
  chatStore[spaceId].unshift(chat);
  state.currentSpace = spaceId;
  state.activeChat = id;
  if (!state.tabs[spaceId]) state.tabs[spaceId] = [];
  state.tabs[spaceId].push(id);
  state.projectPicker = false;
  state.toolMenu = false;
  state.spaceMenu = false;
  if (window.innerWidth <= 819) state.mobileTab = "chat";
  render({ scrollBottom: true, focus: "composer-input" });
}

function openSettings(section = "general") {
  state.settings = section;
  state.settingsSection = section;
  state.modelCatalog = false;
  state.modelPicker = false;
  state.toolMenu = false;
  state.spaceMenu = false;
  state.notifPanel = false;
  render();
}

function closeSettings() {
  state.settings = null;
  if (window.innerWidth <= 819) state.mobileTab = "chats";
  render();
}

function openGit() {
  state.git = true;
  state.gitSection = "changes";
  state.toolMenu = false;
  render();
}

function closeGit() {
  state.git = false;
  render();
}

function openStudio() {
  const win = state.windows.studio;
  if (win.x == null) {
    win.x = Math.max(16, window.innerWidth - win.w - 24);
    win.y = 108;
  }
  state.studioOpenBySpace[state.currentSpace] = true;
  state.toolMenu = false;
  render();
}

function closeStudio() {
  state.studioOpenBySpace[state.currentSpace] = false;
  state.studio.annotation = null;
  state.studio.select = false;
  render();
}

function toggleRecrafter() {
  state.recrafter = !state.recrafter;
  state.composerMenu = null;
  state.toolMenu = false;
  showToast(state.recrafter ? "Recrafter armed. The next run will inventory the project." : "Recrafter off.", "info");
}

function openModelCatalog() {
  state.modelCatalog = true;
  state.modelPicker = false;
  state.catalogProvider = null;
  state.catalogQuery = "";
  render({ focus: "catalog-search" });
}

function closeModelCatalog() {
  state.modelCatalog = false;
  render();
}

function openInfo() {
  const win = state.windows.info;
  if (win.x == null) {
    win.x = Math.max(16, window.innerWidth - win.w - 24);
    win.y = 108;
  }
  state.info = true;
  state.toolMenu = false;
  render();
}

function openModelPicker() {
  const win = state.windows.model;
  if (win.x == null) {
    win.x = Math.max(16, (window.innerWidth - win.w) / 2);
    win.y = 96;
  }
  state.modelPicker = true;
  state.modelCatalog = false;
  state.modelQuery = "";
  state.composerMenu = null;
  render({ focus: "model-search" });
}

function openSpotlight() {
  state.spotlight = true;
  state.spotlightQuery = "";
  state.spotlightIndex = 0;
  state.spaceMenu = false;
  state.toolMenu = false;
  state.composerMenu = null;
  render({ focus: "spotlight-input" });
}

function closeSpotlight() {
  state.spotlight = false;
  render();
}

function toggleNotifications() {
  state.notificationsOpen = !state.notificationsOpen;
  state.notifPanel = false;
  render();
}

function openNotifPanel() {
  state.notifPanel = true;
  state.notificationsOpen = true;
  render();
}

function closeNotifPanel() {
  state.notifPanel = false;
  render();
}

function allowApproval(source = "card") {
  if (!state.approval) return;
  state.notificationsOpen = false;
  state.approval.allowed = "allowed";
  state.approval.noteOpen = false;
  state.dismissedNotifications = [...new Set([...state.dismissedNotifications, "n1"])];
  const chat = findChat(state.approval.chatId).chat;
  if (chat) chat.status = "working";
  showToast("Allowed. Running the command.", "success");
  setTimeout(() => {
    if (chat) {
      chat.status = "done";
      chat.messages.push({
        role: "agent",
        time: "now",
        html: `<p>Tests passed. The auth section is ready to review.</p>`,
        changes: { files: 5, add: 128, del: 42 },
      });
    }
    render({ scrollBottom: true });
  }, 1600);
}

function denyApproval() {
  if (!state.approval) return;
  state.notificationsOpen = false;
  state.approval.allowed = "denied";
  state.approval.noteOpen = false;
  state.dismissedNotifications = [...new Set([...state.dismissedNotifications, "n1"])];
  const chat = findChat(state.approval.chatId).chat;
  if (chat) chat.status = "idle";
  showToast("Denied.", "info");
}

function resolveNotification(id, op) {
  if (op === "allow") {
    state.approval = { chatId: "auth-flow", open: true, allowed: null, noteOpen: false, note: "" };
    allowApproval("notification");
    return;
  }
  if (op === "deny") {
    state.approval = { chatId: "auth-flow", open: true, allowed: null, noteOpen: false, note: "" };
    denyApproval();
    return;
  }
  if (op === "open") {
    const notification = notifications.find((item) => item.id === id);
    if (notification) {
      openChat(notification.chatId);
      if (notification.id === "n3") state.dismissedNotifications.push("n3");
    }
  }
}

function sendMessage() {
  const text = state.composer.trim();
  if (!text) return;
  const chat = activeChat();
  if (!chat) return;
  chat.messages.push({ role: "user", time: "now", text });
  state.composer = "";
  chat.status = "working";
  state.streaming = true;
  if (state.recrafter) {
    chat.messages.push({
      role: "agent",
      time: "now",
      tool: {
        key: `recrafter-${Date.now()}`,
        kind: "explore",
        label: "Recrafter scanned 214 files · 12 routes · 86 components",
        time: "3s",
        rows: [
          { name: "framework", target: "React · Vite", meta: "detected" },
          { name: "routes", target: "12 routes", meta: "indexed" },
          { name: "components", target: "86 components", meta: "indexed" },
          { name: "assets", target: "38 assets", meta: "indexed" },
        ],
      },
    });
  }
  render({ scrollBottom: true });

  setTimeout(() => {
    chat.messages.push({
      role: "agent",
      time: "now",
      html: `<p>I’ll take a look. First, I’ll inspect the relevant files and run the checks.</p>`,
    });
    chat.messages.push({
      role: "agent",
      time: "now",
      tool: {
        key: `stream-explore-${Date.now()}`,
        kind: "explore",
        label: "Explored 4 files",
        time: "6s",
        rows: [
          { name: "read", target: "src/components/Settings.tsx", meta: "142 lines" },
          { name: "read", target: "src/api/auth.ts", meta: "88 lines" },
          { name: "grep", target: "device flow", meta: "6 matches" },
          { name: "read", target: "src/styles/settings.css", meta: "210 lines" },
        ],
      },
    });
    render({ scrollBottom: true });
  }, 700);

  setTimeout(() => {
    chat.messages.push({
      role: "agent",
      time: "now",
      tool: {
        key: `stream-run-${Date.now()}`,
        kind: "run",
        label: "Ran 2 commands · 2 passed",
        time: "7s",
        rows: [
          { name: "npm test", target: "exit 0", meta: "8.2s", ok: true },
          { name: "npm run build", target: "exit 0", meta: "7.7s", ok: true },
        ],
      },
    });
    chat.messages.push({
      role: "agent",
      time: "now",
      html: `<p>Done. I updated the relevant files and verified the build.</p>`,
      changes: { files: 3, add: 56, del: 18 },
    });
    chat.status = "done";
    state.streaming = false;
    notifications.unshift({
      id: `nd-${Date.now()}`,
      type: "done",
      space: activeSpace().name,
      title: "Chat ready",
      detail: "3 files changed · build passed",
      chatId: chat.id,
      actions: ["open"],
      when: "now",
    });
    render({ scrollBottom: true });
  }, 1900);
}

function stopRun() {
  state.streaming = false;
  const chat = activeChat();
  if (chat) chat.status = "idle";
  showToast("Stopped.", "info");
}

/* ------------------------------------------------------------------ icons */

function statusMark(status, size = 18) {
  if (status === "working") {
    return `<span class="working-mark" style="color:var(--state-working)"><i></i><i></i><i></i></span>`;
  }
  const name = status === "attention" ? "shield" : status === "failed" ? "alert" : status === "done" ? "check" : "circle";
  return icon(name, size);
}

/* ----------------------------------------------------------------- render */

let resizeObserver;

function render({ scrollBottom = false, scrollToLastUser = false, focus = null } = {}) {
  const nextStatus = new Map();
  const changes = new Set();
  for (const space of spaces) {
    for (const chat of chatsOf(space.id)) {
      const previous = lastStatus.get(chat.id);
      if (previous !== undefined && previous !== chat.status) changes.add(chat.id);
      nextStatus.set(chat.id, chat.status);
    }
  }
  lastStatus = nextStatus;
  statusChanges = changes;

  const scroll = document.querySelector(".chat-scroll");
  const previousScroll = scroll ? scroll.scrollTop : 0;
  const space = currentSpace();
  document.body.style.setProperty("--space-accent", space.color);

  app.style.setProperty("--space-accent", space.color);
  app.innerHTML = `
    <div class="app" style="--space-accent:${space.color}">
      ${renderSidebar()}
      <main class="stage">
        ${renderStage()}
      </main>
      ${renderMobileTabbar()}
      ${renderNotificationStack()}
      ${renderOverlays()}
      ${state.toast ? renderToast() : ""}
    </div>
  `;

  const nextScroll = document.querySelector(".chat-scroll");
  if (nextScroll) {
    if (scrollBottom) nextScroll.scrollTop = nextScroll.scrollHeight;
    else if (scrollToLastUser) {
      const users = nextScroll.querySelectorAll(".message.user");
      const last = users[users.length - 1];
      if (last) nextScroll.scrollTop = Math.max(0, last.offsetTop - 24);
      else nextScroll.scrollTop = 0;
    } else nextScroll.scrollTop = previousScroll;
  }

  if (focus) {
    const el = document.getElementById(focus);
    if (el) {
      el.focus();
      if (el.setSelectionRange && el.value != null) el.setSelectionRange(el.value.length, el.value.length);
    }
  }

  observeFloating();
  attachHeaderScroll();
}

function observeFloating() {
  if (resizeObserver) resizeObserver.disconnect();
  resizeObserver = new ResizeObserver((entries) => {
    for (const entry of entries) {
      const el = entry.target;
      const win = el.dataset.window;
      if (!win || !state.windows[win]) continue;
      state.windows[win].w = el.offsetWidth;
      state.windows[win].h = el.offsetHeight;
    }
  });
  document.querySelectorAll(".floating[data-window]").forEach((el) => resizeObserver.observe(el));
}

function attachHeaderScroll() {
  const scroller = document.querySelector(".chat-scroll");
  const header = document.querySelector(".stage-header");
  if (!scroller || !header) return;
  scroller.addEventListener("scroll", () => {
    header.classList.toggle("scrolled", scroller.scrollTop > 8);
  }, { passive: true });
}

/* ---------------------------------------------------------------- sidebar */

function renderSidebar() {
  const space = currentSpace();
  return `
    <aside class="sidebar" aria-label="Sidebar">
      <button class="space-switcher" data-action="space-menu" aria-haspopup="menu" aria-expanded="${state.spaceMenu}">
        <span class="space-glyph">${esc(space.glyph)}</span>
        <span class="space-switcher-copy">
          <span class="space-switcher-name">${esc(space.name)}</span>
          <span class="space-switcher-meta">${esc(space.branch)}</span>
        </span>
        ${icon("chevron-down", 14)}
      </button>

      <button class="sidebar-search" data-action="open-spotlight" aria-label="Search">
        ${icon("search", 15)}
        <span>Search</span>
        <kbd class="kbd">⌘K</kbd>
      </button>

      <div class="sidebar-sort">
        <span class="sidebar-sort-label">Sort</span>
        ${renderSortSwitch()}
      </div>

      <div class="sidebar-scroll">
        ${renderChatGroups()}
      </div>

      <div class="sidebar-footer">
        <span class="connection">
          <span class="connection-check">${icon("check-circle", 12)}</span>
          Local · connected
        </span>
      </div>
    </aside>
  `;
}

function renderSortSwitch() {
  const mode = state.sortMode;
  return `
    <div class="sort-switch" role="tablist" aria-label="Sort chats">
      <button class="${mode === "date" ? "active" : ""}" data-action="set-sort" data-mode="date" role="tab" aria-selected="${mode === "date"}">
        ${icon("clock", 12)}<span>Date</span>
      </button>
      <button class="${mode === "project" ? "active" : ""}" data-action="set-sort" data-mode="project" role="tab" aria-selected="${mode === "project"}">
        ${icon("folder", 12)}<span>Project</span>
      </button>
    </div>
  `;
}

function renderChatGroups() {
  return state.sortMode === "project" ? renderProjectGroups() : renderDateGroups();
}

function renderDateGroups() {
  const chats = chatsOf(state.currentSpace);
  if (!chats.length) return `<div class="sidebar-empty">No chats yet.</div>`;

  const pinned = chats.filter((chat) => chat.pinned);
  const groups = new Map();
  for (const chat of chats.filter((item) => !item.pinned)) {
    const key = chat.group || "Older";
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push(chat);
  }

  let html = "";
  if (pinned.length) {
    html += `<section class="sidebar-section">
      <div class="sidebar-label"><span>Pinned</span></div>
      ${pinned.map((chat) => renderChatRow(chat)).join("")}
    </section>`;
  }
  for (const [group, items] of groups) {
    html += `<section class="sidebar-section">
      <div class="sidebar-label"><span>${esc(group)}</span></div>
      ${items.map((chat) => renderChatRow(chat)).join("")}
    </section>`;
  }
  return html;
}

function renderProjectGroups() {
  const projects = spaces
    .map((space) => ({ space, chats: chatsOf(space.id) }))
    .filter((entry) => entry.chats.length > 0);

  if (!projects.length) return `<div class="sidebar-empty">No chats yet.</div>`;

  return projects.map(({ space, chats }) => {
    const ordered = [...chats].sort((a, b) => Number(b.pinned) - Number(a.pinned));
    return `
      <section class="sidebar-section project-group">
        <div class="sidebar-project-head ${space.id === state.currentSpace ? "active" : ""}">
          <span class="space-glyph" style="color:${space.color}">${esc(space.glyph)}</span>
          <span class="sidebar-project-name">${esc(space.name)}</span>
          <span class="sidebar-project-count">${chats.length}</span>
        </div>
        ${ordered.map((chat) => renderChatRow(chat, { showPin: chat.pinned })).join("")}
      </section>
    `;
  }).join("");
}

function renderChatRow(chat, options = {}) {
  const showPin = Boolean(options.showPin);
  return `
    <button class="chat-row ${chat.id === state.activeChat ? "active" : ""} ${chat.pinned ? "pinned" : ""}"
      data-action="open-chat" data-chat="${chat.id}" data-context="chat-row" title="${esc(chat.title)}">
      ${statusAvatar(chat, 30)}
      <span class="chat-row-title">${esc(chat.title)}</span>
      ${stateGlyph(chat)}
      ${showPin ? `<span class="chat-row-pin" title="Pinned">${icon("pin", 11)}</span>` : ""}
      <span class="chat-row-time">${esc(chat.time)}</span>
    </button>
  `;
}

/* ------------------------------------------------------------------ stage */

function renderStage() {
  if (window.innerWidth <= 819) return renderMobileStage();

  if (!currentTabs().length) return renderChatList();
  return renderChatStage();
}

function renderTabs() {
  const tabs = currentTabs();
  if (!tabs.length) return "";
  return `
    <div class="tabbar" role="tablist" aria-label="Open chats">
      ${tabs.map((id) => {
        const { chat } = findChat(id);
        if (!chat) return "";
        return `
          <button class="tab ${id === state.activeChat ? "active" : ""}" role="tab"
            aria-selected="${id === state.activeChat}" data-action="open-chat" data-chat="${id}">
            ${statusAvatar(chat, 20, true)}
            <span class="tab-title">${esc(chat.title)}</span>
            <span class="tab-close" role="button" aria-label="Close tab" data-action="close-tab" data-chat="${id}">
              ${icon("close", 10)}
            </span>
          </button>
        `;
      }).join("")}
      <button class="tab-new" data-action="new-chat" aria-label="New chat">${icon("plus", 14)}</button>
    </div>
  `;
}

function renderChatStage() {
  const chat = activeChat();
  if (!chat) return renderChatList();
  const space = activeSpace();
  if (!chat.messages.length) {
    return `
      ${renderTabs()}
      ${renderHeader(chat, space)}
      <div class="empty-stage">
        <div class="empty-stage-composer">${renderComposer(chat)}</div>
      </div>
    `;
  }
  return `
    ${renderTabs()}
    ${renderHeader(chat, space)}
    <div class="chat-scroll" aria-label="Conversation">
      <div class="chat-column">
        <div class="day-divider">Today</div>
        ${chat.messages.map((message, index) => renderMessage(message, index, chat)).join("")}
        ${state.approval && state.approval.chatId === chat.id ? renderApproval() : ""}
        ${state.streaming && chat.id === state.activeChat ? `
          <div class="message agent">
            <div class="message-meta">${mark(18)}<b>Kern</b><span>working</span></div>
            <div class="agent-body"><span class="working-mark" style="color:var(--state-working)"><i></i><i></i><i></i></span> <span style="color:var(--text-tertiary)">Working…</span></div>
          </div>
        ` : ""}
        <div class="live-edge">You’re at the live edge.</div>
      </div>
    </div>
    ${renderQueue(chat)}
    ${renderComposer(chat)}
  `;
}

function renderHeader(chat, space) {
  return `
    <header class="stage-header">
      ${window.innerWidth <= 819 ? `<button class="icon-btn" data-action="mobile-back" aria-label="Back">${icon("arrow-left", 17)}</button>` : ""}
      <div class="header-copy">
        <div class="header-title">${esc(chat.title)}</div>
        <div class="header-space">${icon("folder", 11)} <b>${esc(space.name)}</b> · ${esc(space.branch)}</div>
      </div>
      <div class="header-actions">
        <button class="icon-btn bell" aria-label="Notifications${blockingNotifications().length ? `, ${blockingNotifications().length} need you` : ""}" data-action="toggle-notifications">
          ${icon("bell", 17)}
          ${blockingNotifications().length ? `<span class="dot-badge"></span>` : ""}
        </button>
        ${window.innerWidth > 819 ? `
          <button class="icon-btn ${studioOpen() ? "active" : ""}" aria-label="Studio" title="Studio" data-action="open-studio" aria-pressed="${studioOpen()}">
            ${icon("columns", 18)}
          </button>
          <button class="icon-btn ${state.git ? "active" : ""}" aria-label="Git" title="Git" data-action="open-git" aria-pressed="${state.git}">
            ${icon("git-branch", 18)}
          </button>
          <button class="icon-btn ${state.info ? "active" : ""}" aria-label="Info" title="Info" data-action="open-info" aria-pressed="${state.info}">
            ${icon("info", 18)}
          </button>
          <span class="header-sep" aria-hidden="true"></span>
          <button class="icon-btn" aria-label="More" title="More" data-action="tool-menu" aria-haspopup="menu" aria-expanded="${state.toolMenu}">
            ${icon("grid", 18)}
          </button>
          <button class="icon-btn" aria-label="New chat" title="New chat" data-action="new-chat">
            ${icon("plus", 18)}
          </button>
          <button class="icon-btn ${state.settings ? "active" : ""}" aria-label="Settings" title="Settings" data-action="open-settings" aria-pressed="${Boolean(state.settings)}">
            ${icon("settings", 18)}
          </button>
        ` : `
          <button class="icon-btn" aria-label="New chat" title="New chat" data-action="new-chat">
            ${icon("plus", 18)}
          </button>
        `}
      </div>
    </header>
  `;
}

function renderMessage(message, index, chat) {
  if (message.role === "user") {
    return `
      <div class="message user">
        <div>
          <div class="user-bubble">${esc(message.text)}</div>
          <div class="message-meta" style="justify-content:flex-end;margin-top:6px;margin-bottom:0">
            <span>${esc(message.time)}</span>
            <span class="message-actions">
              <button class="icon-btn" data-action="copy-text" data-text="${esc(message.text)}" aria-label="Copy">${icon("copy", 13)}</button>
              <button class="icon-btn" data-action="edit-message" aria-label="Edit">${icon("edit", 13)}</button>
              <button class="icon-btn" data-action="retry-message" aria-label="Retry">${icon("retry", 13)}</button>
            </span>
          </div>
        </div>
      </div>
    `;
  }

  return `
    <div class="message agent">
      <div class="message-meta">
        ${mark(18)}
        <b>Kern</b>
        <span>${esc(message.time)}</span>
        <span class="message-actions">
          <button class="icon-btn" data-action="copy-message" aria-label="Copy">${icon("copy", 13)}</button>
          <button class="icon-btn" data-action="retry-message" aria-label="Retry">${icon("retry", 13)}</button>
          <button class="icon-btn" data-action="branch-message" aria-label="Branch">${icon("branch", 13)}</button>
        </span>
      </div>
      ${message.html ? `<div class="agent-body">${message.html}</div>` : ""}
      ${message.code ? renderCode(message.code) : ""}
      ${message.tool ? renderTool(message.tool, `${chat.id}-${message.tool.key || index}`) : ""}
      ${message.changes ? renderChanges(message.changes) : ""}
      ${message.approval ? renderApproval() : ""}
      ${message.thinking ? renderThinking(message.thinking) : ""}
    </div>
  `;
}

function renderThinking(text) {
  return `
    <details class="thinking">
      <summary>${icon("sparkle", 13)} Thinking</summary>
      <div class="thinking-body">${esc(text)}</div>
    </details>
  `;
}

function renderCode(code) {
  return `
    <div class="code-block">
      <div class="code-head">
        <span>${esc(code.lang)}</span>
        <button class="icon-btn" data-action="copy-code" aria-label="Copy code">${icon("copy", 13)}</button>
      </div>
      <pre>${code.lines.join("\n")}</pre>
    </div>
  `;
}

function renderTool(tool, key) {
  const open = Boolean(state.expandedTools[key]);
  return `
    <div class="tool-line">
      <button class="tool-head" data-action="tool-toggle" data-key="${esc(key)}" aria-expanded="${open}">
        ${icon(open ? "chevron-down" : "chevron-right", 12)}
        ${icon(tool.kind === "run" ? "terminal" : tool.kind === "edit" ? "diff" : "search", 14)}
        <span class="tool-label">${esc(tool.label)}</span>
        <span class="tool-time">${esc(tool.time)}</span>
      </button>
      ${open ? `
        <div class="tool-detail">
          ${tool.rows.map((row) => `
            <div class="tool-row">
              <span>${icon(row.name.includes("npm") ? "terminal" : row.name === "edit" ? "edit" : "file", 12)}</span>
              <code>${esc(row.name)}</code>
              <code>${esc(row.target)}</code>
              <span class="${row.ok === false ? "bad" : row.ok ? "ok" : ""}" style="margin-left:auto">${esc(row.meta)}</span>
            </div>
          `).join("")}
        </div>
      ` : ""}
    </div>
  `;
}

function renderChanges(changes) {
  return `
    <button class="changes-row" data-action="open-git">
      ${icon("diff", 15)}
      <span class="changes-label">Changes</span>
      <span class="changes-stat">${changes.files} files <span class="add">+${changes.add}</span> <span class="del">−${changes.del}</span></span>
      ${icon("chevron-right", 13)}
    </button>
  `;
}

function renderApproval() {
  if (!state.approval || !state.approval.open) return "";
  const resolved = state.approval.allowed;
  if (resolved) {
    return `
      <div class="approval-card" style="border-color:${resolved === "allowed" ? "color-mix(in srgb, var(--state-success) 28%, var(--border-faint))" : "var(--border-faint)"}">
        <div class="approval-head">
          <span style="color:${resolved === "allowed" ? "var(--state-success)" : "var(--state-tertiary)"}">${icon(resolved === "allowed" ? "check-circle" : "shield", 15)}</span>
          <span>${resolved === "allowed" ? "Allowed once" : "Denied"}</span>
          <span class="risk">${resolved === "allowed" ? "running" : "stopped"}</span>
        </div>
        <div class="approval-command"><span class="prompt">$</span>npm test</div>
        <div class="approval-actions">
          <span style="color:var(--text-tertiary);font-size:11px">Shell · execute in ~/code/aurora</span>
        </div>
      </div>
    `;
  }
  return `
    <div class="approval-card">
      <div class="approval-head">
        <span style="color:var(--state-attention)">${icon("shield", 15)}</span>
        <span>Shell · execute</span>
        <span class="risk">Risk: high</span>
      </div>
      <div class="approval-command"><span class="prompt">$</span>npm test</div>
      <div class="approval-meta">in ~/code/aurora <span>·</span> 5.2s timeout</div>
      ${state.approval.noteOpen ? `
        <div class="deny-note">
          <input id="deny-note-input" placeholder="Tell Kern what to do instead…" value="${esc(state.approval.note)}" data-input="deny-note" />
          <button class="btn small" data-action="deny-submit">Send</button>
        </div>
      ` : ""}
      <div class="approval-actions">
        <button class="btn primary small" data-action="allow">Allow</button>
        <button class="btn small" data-action="deny">Deny</button>
        <button class="link-btn" data-action="deny-note" style="font-size:11.5px">Deny with note…</button>
        <button class="link-btn full-access" data-action="full-access">Full Access →</button>
      </div>
    </div>
  `;
}

function renderQueue(chat) {
  const queue = queueFor(chat.id);
  if (!queue.length) return "";
  const visible = queue.slice(0, 3);
  return `
    <div class="queue" aria-label="Queued messages">
      ${visible.map((entry) => `
        <button class="queue-chip" data-action="queue-menu" data-queue="${entry.id}">
          ${icon(entry.steer ? "zap" : "clock", 12)}
          <span>${esc(entry.text)}</span>
          ${icon("chevron-down", 11)}
        </button>
      `).join("")}
      ${queue.length > 3 ? `<span class="queue-more">+${queue.length - 3}</span>` : ""}
    </div>
  `;
}

function renderComposer(chat) {
  const readOnly = Boolean(chat.readOnly);
  const activeModel = models.find((model) => model.id === state.model) || models[0];
  return `
    <div class="composer-wrap">
      ${state.recrafter || state.studioAttachments.length ? `
        <div class="attachments">
          ${state.recrafter ? `
            <span class="attachment-chip mode-chip">
              ${icon("scan-search", 12)}
              <span>Recrafter</span>
              <span class="chip-sub">project inventory</span>
              <button class="icon-btn" data-action="toggle-recrafter" aria-label="Turn off Recrafter">${icon("close", 10)}</button>
            </span>
          ` : ""}
          ${state.studioAttachments.map((attachment) => `
            <span class="attachment-chip">
              ${icon("target", 11)}
              <span>${esc(attachment.title)}</span>
              <button class="icon-btn" data-action="remove-attachment" data-id="${attachment.id}" aria-label="Remove">${icon("close", 10)}</button>
            </span>
          `).join("")}
        </div>
      ` : ""}
      <div class="composer ${state.composerFocus ? "focus" : ""}">
        <textarea id="composer-input" rows="1" placeholder="${readOnly ? "This session is read-only. Adopt to continue." : state.recrafter ? "Ask Recrafter to inventory this project or site…" : "Ask Kern to build, fix, review…"}"
          ${readOnly ? "disabled" : ""}>${esc(state.composer)}</textarea>
        <div class="composer-bar">
          <button class="model-inline" data-action="open-model" title="Change model">
            <span class="model-inline-logo">${brandIcon(activeModel.modelBrand, 13, brandColors[activeModel.modelBrand] || "currentColor")}</span>
            <span>${esc(activeModel.name)}</span>
            ${icon("chevron-down", 11)}
          </button>
          <button class="icon-btn" data-action="composer-menu" aria-label="Add" aria-haspopup="menu" aria-expanded="${Boolean(state.composerMenu)}">
            ${icon("plus", 16)}
          </button>
          <span class="composer-spacer"></span>
          ${readOnly ? `<button class="btn small" data-action="adopt">Adopt</button>` : ""}
          ${state.streaming ? `<button class="stop-btn" data-action="stop">${icon("stop", 12)} Stop</button>` : ""}
          <span class="composer-hint">↵ send · ⇧↵ line</span>
          <button class="send-btn" data-action="send" aria-label="Send" ${readOnly ? "disabled" : ""}>
            ${icon("arrow-up", 16)}
          </button>
        </div>
      </div>
    </div>
  `;
}

function renderChatList() {
  const space = currentSpace();
  const chats = chatsOf(space.id);
  return `
    <header class="stage-header">
      <div class="header-copy">
        <div class="header-title">Chats</div>
        <div class="header-space">${icon("folder", 11)} <b>${esc(space.name)}</b> · ${esc(space.path)}</div>
      </div>
      <div class="header-actions">
        <button class="btn small" data-action="new-chat">${icon("plus", 13)} New chat</button>
      </div>
    </header>
    <div class="chat-list-view">
      <div class="chat-list-inner">
        <div class="chat-list-hero">
          <h1>Pick up where you left off.</h1>
          <p>${chats.length} chats in ${esc(space.name)}. Everything stays local.</p>
        </div>
        ${renderChatGroups()}
      </div>
    </div>
  `;
}

/* -------------------------------------------------------------- overlays */

function renderOverlays() {
  return `
    ${state.spaceMenu ? renderSpaceMenu() : ""}
    ${state.toolMenu ? renderToolMenu() : ""}
    ${state.chatMenu ? renderChatMenu() : ""}
    ${state.queueMenu ? renderQueueMenu() : ""}
    ${state.composerMenu ? renderComposerMenu() : ""}
    ${state.notifPanel ? renderNotifPanel() : ""}
    ${state.spotlight ? renderSpotlight() : ""}
    ${state.settings ? renderSettings() : ""}
    ${state.git ? renderGit() : ""}
    ${studioOpen() ? renderStudio() : ""}
    ${state.info ? renderInfo() : ""}
    ${state.modelPicker ? renderModelPicker() : ""}
    ${state.modelCatalog ? renderModelCatalog() : ""}
    ${state.projectPicker ? renderProjectPicker() : ""}
    ${state.fullAccessConfirm ? renderFullAccess() : ""}
    ${state.dialog ? renderDialog() : ""}
    ${state.onboarding ? renderOnboarding() : ""}
    ${state.locked ? renderUnlock() : ""}
  `;
}

function renderNotificationStack() {
  const count = blockingNotifications().length;
  if (!state.notificationsOpen) {
    if (!count) return "";
    return `
      <button class="notification-pill" data-action="toggle-notifications" aria-label="Open notifications">
        ${icon("bell", 14)}
        <span class="notification-pill-count">${count}</span>
        <span>Needs you</span>
      </button>
    `;
  }
  const items = visibleNotifications().slice(0, 3);
  if (!items.length) return "";
  return `
    <div class="notification-stack" role="status" aria-live="polite">
      <div class="notification-stack-head">
        <span>Notifications</span>
        <button class="icon-btn" data-action="toggle-notifications" aria-label="Hide notifications">${icon("close", 14)}</button>
      </div>
      ${items.map((notification) => renderNotificationCard(notification)).join("")}
      ${visibleNotifications().length > 3 ? `
        <button class="notification-view-all" data-action="open-notif-panel">
          ${icon("bell", 13)} View all (${visibleNotifications().length})
        </button>
      ` : `<button class="notification-view-all" data-action="open-notif-panel">View all</button>`}
    </div>
  `;
}

function renderNotificationCard(notification) {
  return `
    <div class="notification-card ${notification.type}">
      <div class="notification-top">
        <span class="notification-icon">${icon(notification.type === "failed" ? "alert" : notification.type === "done" ? "check" : "shield", 13)}</span>
        <span>${notification.type === "failed" ? "Run failed" : notification.type === "done" ? "Ready to review" : "Needs approval"}</span>
        <span class="space">${esc(notification.space)} · ${esc(notification.when)}</span>
      </div>
      <div class="notification-title">${esc(notification.title)}</div>
      <div class="notification-copy">${esc(notification.detail)}</div>
      <div class="notification-actions">
        ${notification.actions.includes("allow") ? `<button class="btn primary tiny" data-action="notif-action" data-notif="${notification.id}" data-op="allow">Allow</button>` : ""}
        ${notification.actions.includes("deny") ? `<button class="btn tiny" data-action="notif-action" data-notif="${notification.id}" data-op="deny">Deny</button>` : ""}
        ${notification.actions.includes("open") ? `<button class="btn tiny" data-action="notif-action" data-notif="${notification.id}" data-op="open">Open</button>` : ""}
        <button class="close" data-action="dismiss-notif" data-notif="${notification.id}">Dismiss</button>
      </div>
    </div>
  `;
}

function renderNotifPanel() {
  const filters = [
    ["needs", "Needs you"],
    ["working", "Working"],
    ["review", "To review"],
    ["all", "All"],
  ];
  const list = visibleNotifications().filter((notification) => {
    if (state.notifFilter === "needs") return notification.type === "attention" || notification.type === "failed";
    if (state.notifFilter === "working") return notification.type === "working";
    if (state.notifFilter === "review") return notification.type === "done";
    return true;
  });
  return `
    <div class="menu-scrim" data-action="close-notif-panel"></div>
    <aside class="notif-panel" aria-label="Notifications">
      <div class="notif-panel-head">
        <h3>Notifications</h3>
        <span style="margin-left:auto;color:var(--text-tertiary);font-size:10.5px">${list.length} items</span>
        <button class="icon-btn" data-action="close-notif-panel" aria-label="Close">${icon("close", 15)}</button>
      </div>
      <div class="notif-filters">
        ${filters.map(([id, label]) => `
          <button class="notif-filter ${state.notifFilter === id ? "active" : ""}" data-action="notif-filter" data-filter="${id}">${label}</button>
        `).join("")}
      </div>
      <div class="notif-list">
        ${list.length ? list.map((notification) => `
          <div class="notif-row">
            <span class="notification-icon">${icon(notification.type === "failed" ? "alert" : notification.type === "done" ? "check" : "shield", 13)}</span>
            <div class="notif-row-copy">
              <div class="notif-row-title">${esc(notification.title)}</div>
              <div class="notif-row-meta">${esc(notification.space)} · ${esc(notification.detail)}</div>
              <div class="notif-row-actions">
                ${notification.actions.includes("allow") ? `<button class="btn primary tiny" data-action="notif-action" data-notif="${notification.id}" data-op="allow">Allow</button>` : ""}
                ${notification.actions.includes("deny") ? `<button class="btn tiny" data-action="notif-action" data-notif="${notification.id}" data-op="deny">Deny</button>` : ""}
                <button class="btn ghost tiny" data-action="notif-action" data-notif="${notification.id}" data-op="open">Open</button>
              </div>
            </div>
          </div>
        `).join("") : `<p style="color:var(--text-tertiary);font-size:11.5px;padding:20px;text-align:center">Nothing here.</p>`}
      </div>
    </aside>
  `;
}

/* ----------------------------------------------------------------- menus */

function renderSpaceMenu() {
  return `
    <div class="menu-scrim" data-action="close-menus"></div>
    <div class="menu-popover space-menu" role="menu" aria-label="Spaces">
      <div class="menu-head">Spaces</div>
      ${spaces.map((space) => `
        <button class="menu-row ${space.id === state.currentSpace ? "active" : ""}" data-action="select-space" data-space="${space.id}">
          <span class="space-glyph" style="color:${space.color};width:24px;height:24px;font-size:10px">${esc(space.glyph)}</span>
          <span class="menu-row-copy"><b>${esc(space.name)}</b><span>${esc(space.path)}</span></span>
          ${space.id === state.currentSpace ? icon("check", 14) : ""}
        </button>
      `).join("")}
      <div class="menu-sep"></div>
      <button class="menu-row" data-action="add-project">${icon("plus", 15)}<span class="menu-row-copy"><b>Add project…</b></span></button>
      <button class="menu-row" data-action="open-settings" data-section="spaces">${icon("sliders", 15)}<span class="menu-row-copy"><b>Manage Spaces…</b></span></button>
    </div>
  `;
}

function renderToolMenu() {
  return `
    <div class="menu-scrim" data-action="close-menus"></div>
    <div class="menu-popover tool-menu" role="menu" aria-label="More">
      <div class="menu-head">More</div>
      <button class="menu-row" data-action="full-access">
        ${icon("shield", 16)}
        <span class="menu-row-copy"><b>Full Access</b><span>${state.fullAccessEnabled ? "Enabled" : "Disabled"}</span></span>
        <span class="menu-switch ${state.fullAccessEnabled ? "on" : ""}"></span>
      </button>
      <div class="menu-sep"></div>
      <button class="menu-row" data-action="open-settings" data-section="shortcuts">
        ${icon("keyboard", 16)}<span class="menu-row-copy"><b>Keyboard shortcuts</b></span><kbd class="kbd">⌘/</kbd>
      </button>
      <button class="menu-row" data-action="show-onboarding">
        ${icon("sparkles", 16)}<span class="menu-row-copy"><b>Onboarding</b><span>Prototype screen</span></span>
      </button>
    </div>
  `;
}

function renderChatMenu() {
  const chat = findChat(state.chatMenu.chatId).chat;
  if (!chat) return "";
  return `
    <div class="menu-scrim" data-action="close-menus"></div>
    <div class="menu-popover context-menu" style="left:${clamp(state.chatMenu.x, 10, window.innerWidth - 240)}px;top:${clamp(state.chatMenu.y, 10, window.innerHeight - 300)}px" role="menu">
      <button class="menu-row" data-action="chat-op" data-chat="${chat.id}" data-op="pin">${icon("pin", 15)}<span class="menu-row-copy"><b>${chat.pinned ? "Unpin" : "Pin"}</b></span></button>
      <button class="menu-row" data-action="chat-op" data-chat="${chat.id}" data-op="read">${icon(chat.read ? "eye-off" : "eye", 15)}<span class="menu-row-copy"><b>Mark as ${chat.read ? "unread" : "read"}</b></span></button>
      <button class="menu-row" data-action="chat-op" data-chat="${chat.id}" data-op="archive">${icon("archive", 15)}<span class="menu-row-copy"><b>Archive</b></span></button>
      <button class="menu-row" data-action="chat-op" data-chat="${chat.id}" data-op="rename">${icon("edit", 15)}<span class="menu-row-copy"><b>Rename</b></span></button>
      <button class="menu-row" data-action="chat-op" data-chat="${chat.id}" data-op="duplicate">${icon("copy", 15)}<span class="menu-row-copy"><b>Duplicate</b></span></button>
      <button class="menu-row" data-action="chat-op" data-chat="${chat.id}" data-op="export">${icon("external", 15)}<span class="menu-row-copy"><b>Export</b></span></button>
      <div class="menu-sep"></div>
      <button class="menu-row danger" data-action="chat-op" data-chat="${chat.id}" data-op="delete">${icon("trash", 15)}<span class="menu-row-copy"><b>Delete</b></span></button>
    </div>
  `;
}

function renderQueueMenu() {
  const entry = queueFor(state.activeChat).find((item) => item.id === state.queueMenu.id);
  if (!entry) return "";
  return `
    <div class="menu-scrim" data-action="close-menus"></div>
    <div class="menu-popover queue-menu" style="left:${clamp(state.queueMenu.x - 120, 10, window.innerWidth - 250)}px;top:${clamp(state.queueMenu.y - 250, 10, window.innerHeight - 260)}px" role="menu">
      <div class="menu-head">Queued message</div>
      <button class="menu-row" data-action="queue-op" data-queue="${entry.id}" data-op="edit">${icon("edit", 15)}<span class="menu-row-copy"><b>Edit</b></span></button>
      <button class="menu-row" data-action="queue-op" data-queue="${entry.id}" data-op="send">${icon("arrow-up", 15)}<span class="menu-row-copy"><b>Send now</b></span></button>
      <button class="menu-row" data-action="queue-op" data-queue="${entry.id}" data-op="up">${icon("chevron-left", 15)}<span class="menu-row-copy"><b>Move up</b></span></button>
      <button class="menu-row" data-action="queue-op" data-queue="${entry.id}" data-op="down">${icon("chevron-right", 15)}<span class="menu-row-copy"><b>Move down</b></span></button>
      <button class="menu-row" data-action="queue-op" data-queue="${entry.id}" data-op="steer">${icon("zap", 15)}<span class="menu-row-copy"><b>Steer into run</b></span></button>
      <div class="menu-sep"></div>
      <button class="menu-row danger" data-action="queue-op" data-queue="${entry.id}" data-op="delete">${icon("trash", 15)}<span class="menu-row-copy"><b>Delete</b></span></button>
    </div>
  `;
}

function renderComposerMenu() {
  return `
    <div class="menu-scrim" data-action="close-menus"></div>
    <div class="menu-popover composer-menu" role="menu" aria-label="Add">
      <button class="menu-row" data-action="attach-file">${icon("paperclip", 15)}<span class="menu-row-copy"><b>Attach file…</b></span></button>
      <button class="menu-row" data-action="attach-image">${icon("image", 15)}<span class="menu-row-copy"><b>Attach image…</b></span></button>
      <div class="menu-sep"></div>
      <div class="menu-head">Agent</div>
      ${["build", "plan", "general"].map((agent) => `
        <button class="menu-row ${state.agent === agent ? "active" : ""}" data-action="select-agent" data-agent="${agent}">
          ${icon("sparkle", 15)}<span class="menu-row-copy"><b>${agent[0].toUpperCase() + agent.slice(1)}</b></span>
          ${state.agent === agent ? icon("check", 14) : ""}
        </button>
      `).join("")}
      <div class="menu-sep"></div>
      <button class="menu-row" data-action="toggle-recrafter">
        ${icon("scan-search", 15)}
        <span class="menu-row-copy"><b>Recrafter</b><span>Project / site inventory</span></span>
        <span class="menu-switch ${state.recrafter ? "on" : ""}"></span>
      </button>
      <button class="menu-row" data-action="studio-select-open">${icon("target", 15)}<span class="menu-row-copy"><b>Select in Studio</b></span></button>
      <button class="menu-row" data-action="open-settings" data-section="permissions">${icon("shield", 15)}<span class="menu-row-copy"><b>Permissions</b></span></button>
    </div>
  `;
}

/* ------------------------------------------------------------- spotlight */

function spotlightResults() {
  const query = state.spotlightQuery.trim().toLowerCase();
  const results = [];

  for (const space of spaces) {
    for (const chat of chatsOf(space.id)) {
      if (!query || `${chat.title} ${space.name} ${space.path}`.toLowerCase().includes(query)) {
        results.push({
          id: `chat-${chat.id}`,
          type: "Chats",
          title: chat.title,
          meta: `${space.name} · ${statusText[chat.status]}`,
          icon: "chat",
          chatId: chat.id,
        });
      }
      for (const message of chat.messages) {
        const text = message.text || message.html || "";
        if (query && text.toLowerCase().includes(query)) {
          results.push({
            id: `msg-${chat.id}-${results.length}`,
            type: "Messages",
            title: chat.title,
            meta: text.replace(/<[^>]+>/g, "").slice(0, 90),
            icon: "chat",
            chatId: chat.id,
          });
        }
      }
    }
  }

  for (const file of files) {
    if (!query || file.path.toLowerCase().includes(query)) {
      results.push({ id: `file-${file.path}`, type: "Files", title: file.path, meta: `${file.status} · +${file.add} −${file.del}`, icon: "file", action: "open-git" });
    }
  }

  for (const command of ["npm test", "npm run build", "git status", "npm run lint"]) {
    if (!query || command.toLowerCase().includes(query)) {
      results.push({ id: `cmd-${command}`, type: "Commands", title: command, meta: "Run again", icon: "terminal", action: "run-command" });
    }
  }

  const actions = [
    { id: "a-new", title: "New chat", meta: "⌘N", icon: "plus", action: "new-chat" },
    ...(window.innerWidth > 819
      ? [
          { id: "a-git", title: "Open Git", meta: "⌘⇧G", icon: "branch", action: "open-git" },
          { id: "a-studio", title: "Open Studio", meta: "⌘⇧D", icon: "columns", action: "open-studio" },
        ]
      : []),
    { id: "a-settings", title: "Open Settings", meta: "⌘,", icon: "sliders", action: "open-settings" },
    { id: "a-full", title: "Full Access", meta: "Permissions", icon: "shield", action: "full-access" },
    { id: "a-onboard", title: "Show onboarding", meta: "Prototype", icon: "sparkle", action: "show-onboarding" },
  ];
  for (const action of actions) {
    if (!query || `${action.title} ${action.meta}`.toLowerCase().includes(query)) {
      results.push({ id: action.id, type: "Actions", title: action.title, meta: action.meta, icon: action.icon, action: action.action });
    }
  }

  return results;
}

function renderSpotlight() {
  const results = spotlightResults();
  const groups = [];
  for (const result of results) {
    let group = groups.find((item) => item.type === result.type);
    if (!group) {
      group = { type: result.type, items: [] };
      groups.push(group);
    }
    group.items.push(result);
  }
  return `
    <div class="scrim" data-action="close-spotlight"></div>
    <div class="spotlight" role="dialog" aria-modal="true" aria-label="Search">
      <div class="spotlight-search">
        ${icon("search", 17)}
        <input id="spotlight-input" value="${esc(state.spotlightQuery)}" placeholder="Search chats, messages, files, commands…" data-input="spotlight" autocomplete="off" spellcheck="false" />
        <kbd class="kbd">esc</kbd>
      </div>
      <div class="spotlight-results">
        ${groups.length ? groups.map((group) => `
          <div class="spotlight-section">${group.type}</div>
          ${group.items.map((result) => {
            const index = results.indexOf(result);
            return `
              <button class="spotlight-row ${index === state.spotlightIndex ? "active" : ""}" data-action="spotlight-open" data-kind="${result.chatId ? "chat" : "action"}" data-id="${result.chatId || result.action}" data-index="${index}">
                ${icon(result.icon, 15)}
                <span class="spotlight-row-copy">
                  <span class="spotlight-row-title">${esc(result.title)}</span>
                  <span class="spotlight-row-meta">${esc(result.meta)}</span>
                </span>
                ${result.chatId ? `<kbd class="kbd">↵</kbd>` : ""}
              </button>
            `;
          }).join("")}
        `).join("") : `<p style="color:var(--text-tertiary);font-size:12px;padding:26px;text-align:center">No results.</p>`}
      </div>
      <div class="spotlight-foot">
        <span>↑↓ navigate</span><span>↵ open</span><span>esc close</span>
        <span style="margin-left:auto">Kern</span>
      </div>
    </div>
  `;
}

/* --------------------------------------------------------------- settings */

function renderSettings() {
  const sections = [
    ["general", "General", "settings"],
    ["spaces", "Spaces", "folder"],
    ["appearance", "Appearance", "moon"],
    ["providers", "Providers", "layers"],
    ["connection", "Connection", "lock"],
    ["usage", "Usage", "gauge"],
    ["permissions", "Permissions", "shield"],
    ["shortcuts", "Shortcuts", "keyboard"],
    ["notifications", "Notifications", "bell"],
    ["about", "About", "info"],
  ];
  const section = state.settings || "general";
  return `
    <div class="fullscreen" role="dialog" aria-modal="true" aria-label="Settings">
      <aside class="fullscreen-side">
        <div class="fullscreen-side-head">
          ${mark(26)}
          <b>Settings</b>
          <button class="icon-btn" style="margin-left:auto" data-action="close-settings" aria-label="Close">${icon("close", 15)}</button>
        </div>
        <nav class="fullscreen-nav">
          ${sections.map(([id, label, iconName]) => `
            <button class="${section === id ? "active" : ""}" data-action="settings-section" data-section="${id}">
              ${icon(iconName, 15)} ${label}
            </button>
          `).join("")}
        </nav>
      </aside>
      <main class="fullscreen-main">
        <header class="fullscreen-head">
          <button class="icon-btn" data-action="close-settings" aria-label="Back">${icon("arrow-left", 16)}</button>
          <h2>${sections.find(([id]) => id === section)?.[1] || "Settings"}</h2>
          <span style="margin-left:auto;color:var(--text-tertiary);font-size:10.5px">Kern · local</span>
        </header>
        <div class="mobile-section-nav">
          ${sections.map(([id, label]) => `<button class="${section === id ? "active" : ""}" data-action="settings-section" data-section="${id}">${label}</button>`).join("")}
        </div>
        <div class="fullscreen-content">
          ${renderSettingsSection(section)}
        </div>
      </main>
    </div>
  `;
}

function settingsBlock(title, hint, body) {
  return `
    <section class="settings-block">
      <div class="settings-block-head"><b>${title}</b>${hint ? `<span>${hint}</span>` : ""}</div>
      ${body}
    </section>
  `;
}

function settingRow(title, hint, control) {
  return `
    <div class="setting-row">
      <div class="setting-copy"><b>${title}</b>${hint ? `<span>${hint}</span>` : ""}</div>
      <div class="setting-control">${control}</div>
    </div>
  `;
}

function segmented(name, options, value) {
  return `<div class="segmented">${options.map((option) => `<button class="${value === option ? "active" : ""}" data-action="set-${name}" data-value="${option}">${option}</button>`).join("")}</div>`;
}

function renderSettingsSection(section) {
  if (section === "general") {
    return `
      ${settingsBlock("Startup", "What happens when Kern opens.", `
        ${settingRow("Open at launch", "Restore your last chat, the chat list, or a new chat.", segmented("startup", ["Last chat", "Chat list", "New chat"], state.appearance.startup))}
        ${settingRow("Language", "The interface is English only in this build.", `<span style="color:var(--text-tertiary);font-size:11.5px">English</span>`)}
      `)}
      ${settingsBlock("Server", "Local only. The token never leaves this machine.", `
        ${settingRow("Session token", "Printed by rcode serve.", `<input class="text-input" value="••••••••••••••••" style="width:180px" readonly />`)}
        ${settingRow("Connection", "Loopback · per-process token.", `<span style="display:inline-flex;align-items:center;gap:6px;color:var(--state-success);font-size:11px">${icon("check-circle", 13)} Connected</span>`)}
      `)}
    `;
  }

  if (section === "spaces") {
    return `
      ${settingsBlock("Your Spaces", "A Space is a project folder. Only one is active at a time.", `
        ${spaces.map((space) => `
          <div class="space-setting">
            <span class="space-glyph" style="color:${space.color}">${esc(space.glyph)}</span>
            <div style="flex:1;min-width:0"><b>${esc(space.name)}</b><span>${esc(space.path)} · ${esc(space.branch)}</span></div>
            <button class="btn ghost small" data-action="select-space" data-space="${space.id}">Open</button>
          </div>
        `).join("")}
        <div class="setting-row">
          <button class="btn small" data-action="add-project">${icon("plus", 13)} Add project</button>
          <span style="margin-left:auto;color:var(--text-tertiary);font-size:10.5px">${spaces.length} Spaces</span>
        </div>
      `)}
      ${settingsBlock("Active Space", "Settings for the selected Space.", `
        ${settingRow("Name", "Shown in the sidebar and tabs.", `<input class="text-input" value="${esc(currentSpace().name)}" style="width:180px" />`)}
        ${settingRow("Path", "The real workspace folder.", `<input class="text-input" value="${esc(currentSpace().path)}" style="width:220px" readonly />`)}
        ${settingRow("Git branch", "Used by the Git view.", `<span style="color:var(--text-secondary);font-size:11.5px">${esc(currentSpace().branch)}</span>`)}
        ${settingRow("Color", "Used for the Space glyph and active tab.", `<div style="display:flex;gap:5px">${["#7A9CC6","#74B3A8","#A08CC6","#C6A472","#C68C9C","#8FBF8A"].map((color) => `<button style="width:20px;height:20px;border-radius:6px;background:${color};border:1px solid rgba(255,255,255,.18)" data-action="set-space-color" data-color="${color}" aria-label="${color}"></button>`).join("")}</div>`)}
        ${settingRow("Default model", "Used for new chats in this Space.", `<select class="select-input"><option>${esc(models.find((m) => m.id === state.model)?.name)}</option><option>Claude Sonnet 4.5</option><option>Gemini 2.5 Pro</option></select>`)}
        ${settingRow("Default agent", "Used for new chats in this Space.", `<select class="select-input"><option>build</option><option>plan</option><option>general</option></select>`)}
      `)}
      ${settingsBlock("Project instructions", "Injected into every run in this Space.", `
        <div style="padding:12px 15px">
          <textarea class="text-area" placeholder="e.g. Use TypeScript strict mode. Prefer small components. Run tests before finishing.">Keep the design system consistent. Use the local UI primitives. Do not add new dependencies without asking.</textarea>
          <div style="display:flex;gap:7px;margin-top:9px"><button class="btn small primary" data-action="save-instructions">Save</button><span style="color:var(--text-tertiary);font-size:10.5px;align-self:center">Backend gap: not wired yet.</span></div>
        </div>
      `)}
    `;
  }

  if (section === "appearance") {
    return `
      ${settingsBlock("Density", "How much information fits on screen.", `
        ${settingRow("Density", "Auto adapts to the window and content.", segmented("density", ["Auto", "Compact", "Comfortable"], state.appearance.density))}
        ${settingRow("Text size", "Body text and code scale together.", segmented("text-size", ["S", "M", "L"], state.appearance.textSize))}
      `)}
      ${settingsBlock("Materials", "Liquid glass intensity. The content stays solid.", `
        ${settingRow("Glass", "Chrome, floating windows and sheets.", segmented("glass", ["Full", "Medium", "Light", "Off"], state.appearance.glass))}
        ${settingRow("Motion", "Springs and transitions.", segmented("motion", ["Full", "Reduced", "Off"], state.appearance.motion))}
      `)}
      ${settingsBlock("Sound", "Subtle cues for send, receive, approval and errors.", `
        ${settingRow("Interface sounds", "Synthesized, 25% volume.", `<button class="toggle ${state.appearance.sounds ? "on" : ""}" data-action="toggle-sounds" aria-pressed="${state.appearance.sounds}"></button>`)}
        ${settingRow("Test sound", "Hear the send cue.", `<button class="btn small" data-action="test-sound">${icon("volume", 13)} Play</button>`)}
      `)}
    `;
  }

  if (section === "providers") {
    const providers = [
      ["OpenCode", "Connected", "opencode", true],
      ["OpenAI", "API key", "openai", true],
      ["Anthropic", "API key", "anthropic", true],
      ["Google", "Not connected", "google", false],
      ["Groq", "Not connected", "groq", false],
      ["Mistral", "Not connected", "mistral", false],
      ["xAI", "Not connected", "xai", false],
      ["OpenRouter", "Not connected", "openrouter", false],
      ["NVIDIA", "Not connected", "nvidia", false],
      ["Alibaba", "Not connected", "alibaba", false],
      ["Moonshot", "Not connected", "kimi", false],
    ];
    return `
      ${settingsBlock("Providers", "The catalog is local. Keys stay in the OS keyring or vault.", `
        <div style="padding:12px 15px 4px"><div class="model-search" style="margin:0"><span>${icon("search", 14)}</span><input placeholder="Search providers…" /></div></div>
        ${providers.map(([name, status, brand, configured]) => `
          <div class="provider-row">
            <span class="provider-logo">${brandIcon(brand, 15, brandColors[brand] || "currentColor")}</span>
            <div class="provider-copy"><b>${name}</b><span>${status}</span></div>
            <span style="color:${configured ? "var(--state-success)" : "var(--text-tertiary)"};display:grid;place-items:center">${icon(configured ? "check-circle" : "circle", 14)}</span>
            <button class="btn ghost small" data-action="${configured ? "provider-manage" : "provider-connect"}">${configured ? "Manage" : "Connect"}</button>
          </div>
        `).join("")}
        <div class="setting-row"><button class="btn small" data-action="provider-custom">${icon("plus", 13)} Add custom provider</button><button class="btn ghost small" style="margin-left:auto" data-action="refresh-catalog">${icon("refresh", 13)} Refresh catalog</button></div>
      `)}
    `;
  }

  if (section === "connection") {
    return `
      ${settingsBlock("OpenCode Console", "Device flow. The code and token stay on this machine.", `
        <div style="padding:14px 15px">
          <div style="display:flex;align-items:center;gap:8px;margin-bottom:10px"><span class="provider-logo">${brandIcon("opencode", 15)}</span><span style="display:flex;align-items:center;gap:6px;color:var(--state-success)">${icon("check-circle", 14)} <span style="font-size:11.5px">Connected</span></span><span style="margin-left:auto;font-size:10.5px;color:var(--text-tertiary)">org_aurora</span></div>
          <div style="display:flex;gap:8px;align-items:center">
            <div style="flex:1;padding:10px;border-radius:10px;background:var(--bg-inset);border:1px solid var(--border-faint);font-family:var(--font-mono);font-size:18px;letter-spacing:.18em;text-align:center">K7F2-9QXA</div>
            <button class="btn small" data-action="copy-text" data-text="K7F2-9QXA">${icon("copy", 13)} Copy</button>
            <button class="btn small" data-action="open-device">Open page</button>
          </div>
          <p style="color:var(--text-tertiary);font-size:10.5px;margin:8px 0 0">Waiting for confirmation…</p>
        </div>
      `)}
      ${settingsBlock("API key", "Service account or provider key.", `
        <div style="padding:12px 15px;display:flex;gap:8px">
          <input class="text-input" type="password" placeholder="sk-…" style="flex:1" />
          <button class="btn small primary" data-action="save-key">Save</button>
        </div>
      `)}
      ${settingsBlock("Credentials", "Stored in the OS keyring or encrypted vault.", `
        <div class="provider-row"><span class="provider-logo">${brandIcon("opencode", 15)}</span><div class="provider-copy"><b>OpenCode Console</b><span>device · org_aurora</span></div><button class="btn ghost small" data-action="logout">Log out</button></div>
        <div class="provider-row"><span class="provider-logo">${brandIcon("openai", 15)}</span><div class="provider-copy"><b>OpenAI</b><span>API key</span></div><button class="btn ghost small" data-action="logout">Remove</button></div>
      `)}
    `;
  }

  if (section === "usage") {
    return `
      ${settingsBlock("OpenCode Go", "Rolling, weekly and monthly budgets.", `
        ${projectsUsage.map((meter) => `
          <div class="meter-row">
            <span style="color:var(--text-secondary)">${meter.label}</span>
            <div class="meter"><span style="width:${meter.percent}%"></span></div>
            <span style="text-align:right;font-variant-numeric:tabular-nums">${meter.percent}%</span>
          </div>
        `).join("")}
        <div class="setting-row"><span style="color:var(--text-tertiary);font-size:10.5px">Resets in 4h 12m</span><button class="btn ghost small" style="margin-left:auto" data-action="usage-refresh">${icon("refresh", 13)} Refresh</button></div>
      `)}
    `;
  }

  if (section === "permissions") {
    return `
      ${settingsBlock("Full Access", "Runs every sensitive action without confirmation, across the app.", `
        ${settingRow("Full Access", state.fullAccessEnabled ? "Enabled. Every action runs without asking." : "Supervised. Sensitive actions ask for approval.", `<button class="toggle ${state.fullAccessEnabled ? "on" : ""}" data-action="full-access" aria-pressed="${state.fullAccessEnabled}"></button>`)}
        ${state.fullAccessEnabled ? `<div class="warning-row">${icon("alert", 15)}<span>Full Access is on. Deny rules, workspace confinement and secret-file protection still apply.</span></div>` : ""}
      `)}
      ${settingsBlock("Safety facts", "These protections stay active.", `
        <div class="fact-row">${icon("check", 13)} Deny rules still take precedence.</div>
        <div class="fact-row">${icon("check", 13)} Paths outside the workspace are refused.</div>
        <div class="fact-row">${icon("check", 13)} .env, keys and .ssh stay protected.</div>
      `)}
      ${settingsBlock("Rules", "Ordered. Deny wins over allow.", `
        <div class="provider-row"><span class="provider-logo">sh</span><div class="provider-copy"><b>shell</b><span>ask · rm -rf denied</span></div><span style="font-size:10.5px;color:var(--text-tertiary)">3 rules</span></div>
        <div class="provider-row"><span class="provider-logo">fs</span><div class="provider-copy"><b>write / edit</b><span>ask · workspace only</span></div><span style="font-size:10.5px;color:var(--text-tertiary)">2 rules</span></div>
        <div class="provider-row"><span class="provider-logo">web</span><div class="provider-copy"><b>webfetch</b><span>ask · private ranges blocked</span></div><span style="font-size:10.5px;color:var(--text-tertiary)">1 rule</span></div>
      `)}
    `;
  }

  if (section === "shortcuts") {
    const rows = [
      ["New chat", "⌘N"],
      ["New tab", "⌘T"],
      ["Close tab", "⌘W"],
      ["Settings", "⌘,"],
      ["Search", "⌘K"],
      ["Search in chat", "⌘F"],
      ["Send", "↵"],
      ["New line", "⇧↵"],
      ["Close overlay", "esc"],
    ];
    return settingsBlock("Keyboard", "Minimal macOS shortcuts.", rows.map(([label, key]) => `<div class="setting-row"><div class="setting-copy"><b>${label}</b></div><kbd class="kbd">${key}</kbd></div>`).join(""));
  }

  if (section === "notifications") {
    return `
      ${settingsBlock("System notifications", "Even when Kern is in the background.", `
        ${settingRow("Needs you", "Approvals, questions and failures.", `<button class="toggle on" data-action="toggle-notif-setting" data-key="os-blocking"></button>`)}
        ${settingRow("Runs finished", "When a chat completes.", `<button class="toggle on" data-action="toggle-notif-setting" data-key="os-done"></button>`)}
      `)}
      ${settingsBlock("In-app", "The floating stack and badge.", `
        ${settingRow("Sounds", "Send, receive, approval and error.", `<button class="toggle ${state.appearance.sounds ? "on" : ""}" data-action="toggle-sounds"></button>`)}
        ${settingRow("Badge", "Numeric count on the bell.", segmented("badge", ["Count", "Dot", "Off"], state.appearance.badge))}
        ${settingRow("Do Not Disturb", "Silence notifications for a period.", `<button class="toggle" data-action="toggle-notif-setting" data-key="dnd"></button>`)}
      `)}
    `;
  }

  return `
    ${settingsBlock("Kern", "Local coding agent control room.", `
      ${settingRow("Version", "Design prototype.", `<span style="color:var(--text-tertiary);font-size:11.5px">0.1.0 · prototype</span>`)}
      ${settingRow("Engine", "Rust · axum · SQLite · SSE.", `<span style="color:var(--text-tertiary);font-size:11.5px">local</span>`)}
      ${settingRow("Transport", "Loopback only, per-process token.", `<span style="color:var(--text-tertiary);font-size:11.5px">HTTP + SSE</span>`)}
      ${settingRow("Fonts", "Instrument Sans (OFL) + JetBrains Mono.", `<span style="color:var(--text-tertiary);font-size:11.5px">bundled</span>`)}
    `)}
    ${settingsBlock("Prototype screens", "Jump to a specific state for review.", `
      <div style="display:flex;flex-wrap:wrap;gap:7px;padding:12px 15px">
        <button class="btn small" data-action="show-onboarding">${icon("sparkle", 13)} Onboarding</button>
        <button class="btn small" data-action="show-unlock">${icon("lock", 13)} Unlock</button>
        <button class="btn small" data-action="show-project-picker">${icon("folder", 13)} Project picker</button>
        <button class="btn small" data-action="show-empty-chat">${icon("chat", 13)} Empty chat</button>
        <button class="btn small" data-action="show-readonly">${icon("eye", 13)} Read-only</button>
      </div>
    `)}
  `;
}

/* -------------------------------------------------------------------- git */

function renderGit() {
  const sections = [
    ["changes", "Changes", "diff"],
    ["history", "History", "clock"],
    ["branches", "Branches", "branch"],
    ["pulls", "Pull requests", "git-pull-request"],
    ["issues", "Issues", "alert"],
    ["releases", "Releases", "archive"],
  ];
  return `
    <div class="git" role="dialog" aria-modal="true" aria-label="Git">
      <aside class="git-side">
        <div class="git-side-head">
          ${icon("branch", 16)}
          <b>Git</b>
          <button class="icon-btn" style="margin-left:auto" data-action="close-git" aria-label="Close">${icon("close", 15)}</button>
        </div>
        <nav class="fullscreen-nav">
          ${sections.map(([id, label, iconName]) => `
            <button class="${state.gitSection === id ? "active" : ""}" data-action="git-section" data-section="${id}">
              ${icon(iconName, 15)} ${label}
            </button>
          `).join("")}
        </nav>
        <div style="margin-top:auto;padding:8px">
          <button class="btn ghost small" style="width:100%;justify-content:flex-start" data-action="close-git">${icon("arrow-left", 13)} Back to chat</button>
        </div>
      </aside>
      <main class="git-main">
        <header class="git-head">
          <button class="icon-btn" data-action="close-git" aria-label="Back">${icon("arrow-left", 16)}</button>
          <div class="git-repo">
            <b>Aurora</b>
            <span>feat/auth-settings · ↑3 ↓0 · 5 changes</span>
          </div>
          <button class="btn ghost small" data-action="git-fetch">Fetch</button>
          <button class="btn ghost small" data-action="git-pull">Pull</button>
          <button class="btn small" data-action="git-push">Push</button>
        </header>
        <div class="mobile-section-nav">
          ${sections.map(([id, label]) => `<button class="${state.gitSection === id ? "active" : ""}" data-action="git-section" data-section="${id}">${label}</button>`).join("")}
        </div>
        <div class="git-content">
          ${renderGitSection()}
        </div>
      </main>
    </div>
  `;
}

function renderGitSection() {
  if (state.gitSection === "changes") {
    return `
      <div class="commit-box">
        <div class="head"><span>Commit</span><button class="link-btn" style="margin-left:auto;font-size:10.5px" data-action="git-ai">AI message</button></div>
        <textarea placeholder="type(scope): summary" data-input="git-message">${esc(state.gitMessage)}</textarea>
        <div class="commit-actions">
          <button class="btn small" data-action="git-commit">Commit</button>
          <button class="btn small primary" data-action="git-commit-push">Commit &amp; push</button>
          <span style="margin-left:auto;color:var(--text-tertiary);font-size:10.5px">3 staged · 2 unstaged</span>
        </div>
      </div>
      <div class="git-columns">
        <div class="git-files">
          <div class="git-section-label"><span>Staged · 1</span><button class="link-btn" style="font-size:10px" data-action="git-unstage-all">Unstage all</button></div>
          ${files.filter((file) => file.staged).map(renderGitFile).join("")}
          <div class="git-section-label" style="margin-top:10px"><span>Changes · 4</span><button class="link-btn" style="font-size:10px" data-action="git-stage-all">Stage all</button></div>
          ${files.filter((file) => !file.staged).map(renderGitFile).join("")}
        </div>
        <div class="diff-pane">
          <div class="diff-head">
            ${icon("file", 13)}
            <code>${esc(state.gitSelectedFile)}</code>
            <span style="margin-left:auto;color:var(--text-tertiary);font-size:10px">modified</span>
            <button class="link-btn" style="font-size:10px" data-action="git-discard">Discard</button>
          </div>
          <pre class="diff-body">${gitDiff.map((line) => `<span class="diff-line ${line.kind}">${esc(line.line)}</span>`).join("")}</pre>
        </div>
      </div>
    `;
  }

  if (state.gitSection === "history") {
    return `
      <div class="git-list">
        ${gitCommits.map((commit) => `
          <div class="git-history-row">
            <span class="git-hash">${commit.hash}</span>
            <span class="subject">${esc(commit.subject)}</span>
            <span class="meta">${esc(commit.author)}</span>
            <span class="meta">${esc(commit.when)}</span>
          </div>
        `).join("")}
      </div>
    `;
  }

  if (state.gitSection === "branches") {
    return `
      <div style="display:flex;gap:7px;margin-bottom:12px">
        <input class="text-input" placeholder="new branch" style="flex:1" />
        <button class="btn small" data-action="git-branch-create">Create</button>
      </div>
      ${gitBranches.map((branch) => `
        <div class="git-history-row">
          <span class="git-hash">${branch.current ? "●" : "○"}</span>
          <span class="subject">${esc(branch.name)}</span>
          <span class="meta">↑${branch.ahead} ↓${branch.behind}</span>
          ${!branch.current ? `<button class="link-btn" style="font-size:10px" data-action="git-checkout" data-branch="${esc(branch.name)}">Checkout</button>` : `<span class="meta">current</span>`}
        </div>
      `).join("")}
    `;
  }

  if (state.gitSection === "pulls") {
    return `
      <div class="git-section-label"><span>Open pull requests</span><button class="btn ghost small" data-action="git-pr-create">${icon("plus", 12)} New</button></div>
      ${gitPulls.map((pull) => `
        <div class="git-history-row">
          <span class="git-hash">#${pull.number}</span>
          <span class="subject">${esc(pull.title)}</span>
          <span class="meta">${esc(pull.head)} → ${esc(pull.base)}</span>
          <span class="meta">${esc(pull.state)}</span>
          <button class="link-btn" style="font-size:10px" data-action="git-pr-open">Open</button>
        </div>
      `).join("")}
    `;
  }

  if (state.gitSection === "issues") {
    return `
      <div class="git-section-label"><span>Open issues</span></div>
      ${gitIssues.map((issue) => `
        <div class="git-history-row">
          <span class="git-hash">#${issue.number}</span>
          <span class="subject">${esc(issue.title)}</span>
          <span class="meta">${esc(issue.state)}</span>
          <button class="link-btn" style="font-size:10px" data-action="git-issue-open">Open</button>
        </div>
      `).join("")}
    `;
  }

  return `
    <div class="git-section-label"><span>Releases</span></div>
    ${gitReleases.map((release) => `
      <div class="git-history-row">
        <span class="git-hash">${esc(release.tag)}</span>
        <span class="subject">${esc(release.name)}</span>
        <span class="meta">${esc(release.state)}</span>
        <button class="link-btn" style="font-size:10px" data-action="git-release-open">Open</button>
      </div>
    `).join("")}
  `;
}

function renderGitFile(file) {
  const statusClass = file.status === "A" ? "" : file.status === "D" ? "del" : "mod";
  return `
    <button class="git-file ${state.gitSelectedFile === file.path ? "active" : ""}" data-action="git-file" data-file="${esc(file.path)}">
      <span class="git-status ${statusClass}">${esc(file.status)}</span>
      <span class="git-path">${esc(file.path)}</span>
      <span class="stat"><span class="add">+${file.add}</span> <span class="del">−${file.del}</span></span>
    </button>
  `;
}

/* ----------------------------------------------------------------- studio */

function renderStudio() {
  const win = state.windows.studio;
  const style = win.x == null ? "" : `left:${win.x}px;top:${win.y}px;width:${win.w}px;height:${win.h}px`;
  return `
    <section class="floating studio-window ${state.studio.expanded ? "expanded" : ""}" data-window="studio" style="${style}" aria-label="Studio">
      <header class="floating-head" data-drag="studio">
        <span class="floating-title"><b>Studio</b><span>${esc(currentSpace().name)} · live preview</span></span>
        <span class="studio-live">${icon("circle-check", 11)} Live</span>
        <button class="icon-btn ${state.studio.select ? "active" : ""}" data-action="studio-select" aria-label="Select element" title="Select element">${icon("target", 15)}</button>
        <button class="icon-btn" data-action="studio-refresh" aria-label="Refresh">${icon("refresh", 15)}</button>
        <button class="icon-btn" data-action="studio-expand" aria-label="Expand">${icon(state.studio.expanded ? "minimize" : "expand", 15)}</button>
        <button class="icon-btn" data-action="close-studio" aria-label="Close">${icon("close", 15)}</button>
      </header>
      ${renderStudioPreview()}
      <div class="studio-hint">${icon(state.studio.select ? "target" : "columns", 11)} ${state.studio.select ? "Click an element to annotate." : "Turn on select to annotate."} <span style="margin-left:auto">${state.studioAttachments.length} attached</span></div>
    </section>
  `;
}

function renderStudioPreview() {
  return `
    <div class="studio-frame">
      <div class="studio-canvas">
        <h4>Settings</h4>
        <p>Manage your workspace, providers and permissions.</p>
        <div class="studio-card ${state.studio.select ? "selectable" : ""}" data-action="studio-element" data-el="Authentication block" data-selector="section.auth">
          <span class="swatch"></span>
          <span><b>Authentication</b><span>Device flow · provider keys</span></span>
          <span class="toggle on"></span>
        </div>
        <div class="studio-card ${state.studio.select ? "selectable" : ""}" data-action="studio-element" data-el="Session token" data-selector=".session-token">
          <span class="swatch" style="background:linear-gradient(135deg,#c9d6e8,#eef2f8)"></span>
          <span><b>Session token</b><span>Advanced · local only</span></span>
          <span class="toggle"></span>
        </div>
        <div class="studio-card ${state.studio.select ? "selectable" : ""}" data-action="studio-element" data-el="Danger zone" data-selector=".danger-zone">
          <span class="swatch" style="background:linear-gradient(135deg,#e8c9c9,#f8eeee)"></span>
          <span><b>Danger zone</b><span>Delete workspace</span></span>
          <span style="color:#ff453a;font-size:10px">Delete</span>
        </div>
        ${state.studio.annotation ? renderStudioAnnotation() : ""}
      </div>
    </div>
  `;
}

function renderStudioAnnotation() {
  return `
    <div class="studio-popover" style="left:24px;bottom:18px">
      <div style="font-size:10px;font-weight:600;text-transform:uppercase;letter-spacing:.05em;color:#6e6e73;margin-bottom:4px">${esc(state.studio.annotation.selector)}</div>
      <textarea id="studio-note" placeholder="Describe the change…" data-input="studio-note">${esc(state.studio.annotation.note || "")}</textarea>
      <div class="actions">
        <button class="btn primary" data-action="studio-attach">Attach</button>
        <button class="btn" data-action="studio-cancel">Cancel</button>
      </div>
    </div>
  `;
}

/* --------------------------------------------------------------- info/model */

function renderInfo() {
  const win = state.windows.info;
  const style = win.x == null ? "" : `left:${win.x}px;top:${win.y}px;width:${win.w}px;height:${win.h}px`;
  return `
    <section class="floating info-window" data-window="info" style="${style}" aria-label="Session info">
      <header class="floating-head" data-drag="info">
        <span class="floating-title"><b>Info</b><span>${esc(activeChat()?.title || "Session")}</span></span>
        <button class="icon-btn" data-action="close-info" aria-label="Close">${icon("close", 15)}</button>
      </header>
      <div class="floating-body">
        <dl class="info-grid">
          <div class="info-row"><dt>Model</dt><dd style="display:flex;align-items:center;justify-content:flex-end;gap:6px">${brandIcon(models.find((m) => m.id === state.model)?.modelBrand || "openai", 12, brandColors[models.find((m) => m.id === state.model)?.modelBrand] || "currentColor")} ${esc(models.find((m) => m.id === state.model)?.name || state.model)}</dd></div>
          <div class="info-row"><dt>Agent</dt><dd>${esc(state.agent)}</dd></div>
          <div class="info-row"><dt>Status</dt><dd style="color:var(--state-attention)">${statusText[activeChat()?.status || "idle"]}</dd></div>
          <div class="info-row"><dt>Context</dt><dd>42k / 400k · 11%</dd></div>
          <div class="info-row"><dt>Tokens</dt><dd>128,402</dd></div>
          <div class="info-row"><dt>Cost</dt><dd>$0.84</dd></div>
          <div class="info-row"><dt>Queue</dt><dd>${queueFor(state.activeChat).length}</dd></div>
          <div class="info-row"><dt>Session</dt><dd style="font-family:var(--font-mono);font-size:10px">ses_8f2a…c19</dd></div>
          <div class="info-row"><dt>Directory</dt><dd style="font-size:10.5px">~/code/aurora</dd></div>
        </dl>
        <div style="display:flex;gap:6px;margin-top:12px">
          <button class="btn small" data-action="open-model">Change model</button>
          <button class="btn ghost small" data-action="open-settings" data-section="spaces">Space settings</button>
        </div>
      </div>
    </section>
  `;
}

function renderModelPicker() {
  const win = state.windows.model;
  const style = win.x == null ? "" : `left:${win.x}px;top:${win.y}px;width:${win.w}px;height:${win.h}px`;
  const query = state.modelQuery.trim().toLowerCase();
  const matches = (model) => !query || `${model.name} ${model.provider} ${model.tags}`.toLowerCase().includes(query);
  const favorites = models.filter((model) => model.favorite && matches(model));
  const recents = state.recentModels
    .map((id) => models.find((model) => model.id === id))
    .filter((model) => model && !model.favorite && matches(model));
  const rest = models.filter((model) => !model.favorite && !recents.includes(model) && matches(model));
  const suggested = query ? rest.slice(0, 20) : rest.slice(0, 6);
  const providerCount = new Set(models.map((model) => model.provider)).size;
  return `
    <section class="floating model-window" data-window="model" style="${style}" aria-label="Models">
      <header class="floating-head" data-drag="model">
        <span class="floating-title"><b>Models</b><span>${models.length} available · ${providerCount} providers</span></span>
        <button class="icon-btn" data-action="close-model" aria-label="Close">${icon("close", 15)}</button>
      </header>
      <div class="floating-body model-picker-body">
        <div class="model-search" style="margin:0 0 8px">
          ${icon("search", 14)}
          <input id="model-search" placeholder="Search a model or provider…" value="${esc(state.modelQuery)}" data-input="model-search" spellcheck="false" />
        </div>
        <div class="model-picker-scroll">
          ${favorites.length ? `<div class="model-section">Favorites</div>${favorites.map(renderModelRow).join("")}` : ""}
          ${recents.length && !query ? `<div class="model-section">Recent</div>${recents.map(renderModelRow).join("")}` : ""}
          ${suggested.length ? `<div class="model-section">${query ? "Results" : "More models"}</div>${suggested.map(renderModelRow).join("")}` : ""}
          ${!favorites.length && !recents.length && !suggested.length ? `<p style="color:var(--text-tertiary);font-size:11.5px;text-align:center;padding:20px">No models match.</p>` : ""}
        </div>
        <div class="model-picker-footer">
          <button class="btn small" data-action="open-model-catalog">${icon("layers", 13)} Browse all models &amp; providers</button>
          <span>${models.length} models · ${providerCount} providers</span>
        </div>
      </div>
    </section>
  `;
}

function renderModelRow(model) {
  const modelColor = brandColors[model.modelBrand] || "currentColor";
  const providerColor = brandColors[model.providerBrand] || "currentColor";
  return `
    <button class="model-row ${model.id === state.model ? "active" : ""}" data-action="select-model" data-model="${model.id}" ${!model.available ? "disabled" : ""}>
      <span class="model-logo-stack">
        <span class="model-logo-main">${brandIcon(model.modelBrand, 18, modelColor)}</span>
        <span class="model-logo-provider">${brandIcon(model.providerBrand, 9, providerColor)}</span>
      </span>
      <span class="model-row-copy">
        <span class="model-row-name">${esc(model.name)}</span>
        <span class="model-row-meta">${esc(model.provider)} · ${esc(model.context)} · ${esc(model.tags)}${model.available ? "" : " · not configured"}</span>
      </span>
      ${model.id === state.model ? `<span class="check">${icon("check", 14)}</span>` : ""}
    </button>
  `;
}

function renderModelCatalog() {
  const providers = [...new Set(models.map((model) => model.provider))];
  const connected = new Set(["OpenCode Go", "OpenAI", "Anthropic"]);
  const query = state.catalogQuery.trim().toLowerCase();
  const selected = state.catalogProvider;
  const matches = (model) => !query || `${model.name} ${model.provider} ${model.tags}`.toLowerCase().includes(query);
  const filtered = models.filter((model) => (!selected || model.provider === selected) && matches(model));
  const groups = providers
    .filter((provider) => !selected || provider === selected)
    .map((provider) => ({
      provider,
      models: filtered.filter((model) => model.provider === provider),
    }))
    .filter((group) => group.models.length);
  return `
    <div class="fullscreen catalog" role="dialog" aria-modal="true" aria-label="Models and providers">
      <aside class="fullscreen-side">
        <div class="fullscreen-side-head">
          ${mark(26)}
          <b>Models &amp; Providers</b>
          <button class="icon-btn" style="margin-left:auto" data-action="close-model-catalog" aria-label="Close">${icon("close", 15)}</button>
        </div>
        <nav class="fullscreen-nav">
          <button class="${selected ? "" : "active"}" data-action="catalog-provider" data-provider="">
            ${icon("layers", 15)} All providers <span class="catalog-count">${providers.length}</span>
          </button>
          ${providers.map((provider) => `
            <button class="${selected === provider ? "active" : ""}" data-action="catalog-provider" data-provider="${esc(provider)}">
              <span class="catalog-provider-logo">${brandIcon(providerBrand(provider), 14, brandColors[providerBrand(provider)] || "currentColor")}</span>
              ${esc(provider)}
              ${connected.has(provider) ? `<span class="catalog-connected" title="Connected">${icon("check", 11)}</span>` : ""}
            </button>
          `).join("")}
        </nav>
        <div style="margin-top:auto;padding:8px">
          <button class="btn ghost small" style="width:100%;justify-content:flex-start" data-action="open-settings" data-section="providers">
            ${icon("plus", 13)} Add provider
          </button>
        </div>
      </aside>
      <main class="fullscreen-main">
        <header class="fullscreen-head">
          <button class="icon-btn" data-action="close-model-catalog" aria-label="Back">${icon("arrow-left", 16)}</button>
          <h2>Models &amp; Providers</h2>
          <div class="model-search" style="width:260px;margin-left:auto">
            ${icon("search", 14)}
            <input id="catalog-search" placeholder="Search models…" value="${esc(state.catalogQuery)}" data-input="catalog-search" spellcheck="false" />
          </div>
        </header>
        <div class="fullscreen-content">
          ${groups.length ? groups.map((group) => `
            <section class="catalog-group">
              <div class="catalog-group-head">
                <span class="catalog-provider-logo">${brandIcon(providerBrand(group.provider), 16, brandColors[providerBrand(group.provider)] || "currentColor")}</span>
                <b>${esc(group.provider)}</b>
                <span>${group.models.length} ${group.models.length === 1 ? "model" : "models"}</span>
                <button class="link-btn" style="margin-left:auto;font-size:10.5px" data-action="open-settings" data-section="providers">Manage</button>
              </div>
              ${group.models.map(renderModelRow).join("")}
            </section>
          `).join("") : `<p style="color:var(--text-tertiary);font-size:12px;padding:30px;text-align:center">No models match.</p>`}
        </div>
      </main>
    </div>
  `;
}

/* ------------------------------------------------------------ project picker */

function renderProjectPicker() {
  const query = state.projectQuery.trim().toLowerCase();
  const list = spaces.filter((space) => !query || `${space.name} ${space.path}`.toLowerCase().includes(query));
  return `
    <div class="overlay-center" data-action="close-project-picker">
      <div class="dialog project-picker" data-action="noop">
        <div class="dialog-head">
          <span class="dialog-icon" style="color:var(--text-secondary);background:rgba(255,255,255,.06);border-color:var(--border-faint)">${icon("folder", 17)}</span>
          <div class="dialog-copy"><h3>New chat</h3><p>Choose a Space to start a chat. A Space is a real project folder.</p></div>
          <button class="icon-btn" data-action="close-project-picker" aria-label="Close">${icon("close", 15)}</button>
        </div>
        <div class="dialog-body">
          <div class="model-search" style="margin:0 0 8px">
            ${icon("search", 14)}
            <input id="project-search" placeholder="Search projects…" value="${esc(state.projectQuery)}" data-input="project-search" />
          </div>
        </div>
        <div class="project-list">
          ${list.map((space) => `
            <button class="project-row" data-action="create-chat-in-space" data-space="${space.id}">
              <span class="space-glyph" style="color:${space.color}">${esc(space.glyph)}</span>
              <span class="project-copy"><b>${esc(space.name)}</b><span>${esc(space.path)} · ${esc(space.branch)}</span></span>
              ${icon("arrow-right", 14)}
            </button>
          `).join("")}
          ${!list.length ? `<p style="color:var(--text-tertiary);font-size:11.5px;text-align:center;padding:20px">No projects match.</p>` : ""}
        </div>
        <button class="project-add" data-action="add-project">${icon("plus", 14)} Add project folder…</button>
      </div>
    </div>
  `;
}

/* ----------------------------------------------------------------- dialogs */

function renderDialog() {
  const dialog = state.dialog;
  return `
    <div class="overlay-center" data-action="close-dialog">
      <div class="dialog" data-action="noop" style="width:min(${dialog.wide ? 560 : 440}px,100%)">
        <div class="dialog-head">
          <span class="dialog-icon ${dialog.danger ? "danger" : ""}">${icon(dialog.icon || (dialog.danger ? "alert" : "edit"), 17)}</span>
          <div class="dialog-copy">
            <h3>${esc(dialog.title)}</h3>
            <p>${esc(dialog.message || "")}</p>
          </div>
        </div>
        ${dialog.input ? `
          <div class="dialog-body">
            <input id="dialog-input" value="${esc(dialog.value || "")}" placeholder="${esc(dialog.placeholder || "")}" data-input="dialog" />
          </div>
        ` : ""}
        <div class="dialog-actions">
          <button class="btn small" data-action="close-dialog">Cancel</button>
          <button class="btn small ${dialog.danger ? "danger" : "primary"}" data-action="dialog-confirm">${esc(dialog.confirmLabel || "Confirm")}</button>
        </div>
      </div>
    </div>
  `;
}

function renderFullAccess() {
  return `
    <div class="overlay-center" data-action="full-access-cancel">
      <div class="dialog" data-action="noop" style="width:min(470px,100%)">
        <div class="dialog-head">
          <span class="dialog-icon danger">${icon("shield", 17)}</span>
          <div class="dialog-copy">
            <h3>Turn on Full Access?</h3>
            <p>Kern will run every sensitive action without asking, across all Spaces. Deny rules, workspace confinement and secret-file protection still apply.</p>
          </div>
        </div>
        <div class="dialog-body" style="display:flex;flex-direction:column;gap:7px">
          <div class="fact-row">${icon("check", 13)} Deny rules still take precedence.</div>
          <div class="fact-row">${icon("check", 13)} Paths outside the workspace are refused.</div>
          <div class="fact-row">${icon("check", 13)} .env, keys and .ssh stay protected.</div>
          <div class="fact-row" style="color:var(--state-danger)">${icon("alert", 13)} You can turn it off at any time in Settings → Permissions.</div>
        </div>
        <div class="dialog-actions">
          <button class="btn small" data-action="full-access-cancel">Cancel</button>
          <button class="btn small danger" data-action="full-access-confirm">Turn on Full Access</button>
        </div>
      </div>
    </div>
  `;
}

function renderOnboarding() {
  const steps = [
    { id: "provider", title: "Connect a provider", copy: "Use OpenCode Console or an API key. Your key stays local.", action: "Connect a provider" },
    { id: "project", title: "Add a project", copy: "Pick a real folder. Kern works directly in your workspace.", action: "Add project" },
    { id: "chat", title: "Start a chat", copy: "Describe a task. Kern reads, edits and verifies.", action: "Start a chat" },
  ];
  return `
    <div class="onboarding">
      <div class="onboarding-card">
        <div class="onboarding-head">
          ${mark(44)}
          <div style="flex:1">
            <h2>Welcome to Kern.</h2>
            <p>Three steps to your first agent run.</p>
          </div>
          <button class="btn ghost small" data-action="skip-onboarding">Skip</button>
        </div>
        <div class="onboarding-steps">
          ${steps.map((step, index) => `
            <button class="onboarding-step ${index < state.onboardStep ? "done" : ""}" data-action="onboard-step" data-step="${step.id}">
              <span class="step-num">${index < state.onboardStep ? icon("check", 13) : String(index + 1).padStart(2, "0")}</span>
              <b>${step.title}</b>
              <span>${step.copy}</span>
              <span class="step-action">${index < state.onboardStep ? "Done" : step.action} →</span>
            </button>
          `).join("")}
        </div>
        <div class="onboarding-foot">
          <div class="progress"><span style="width:${(state.onboardStep / 3) * 100}%"></span></div>
          <span style="color:var(--text-tertiary);font-size:10.5px">${state.onboardStep}/3</span>
        </div>
      </div>
    </div>
  `;
}

function renderUnlock() {
  return `
    <div class="unlock">
      <div class="unlock-card">
        ${mark(64)}
        <h1>Kern</h1>
        <p>Enter the token printed by the local server. It never leaves this machine.</p>
        <div class="unlock-input">
          <input id="unlock-input" placeholder="Paste token" autocomplete="off" spellcheck="false" />
          <button class="btn primary" data-action="unlock">Unlock</button>
        </div>
      </div>
    </div>
  `;
}

function renderToast() {
  return `
    <div class="toast ${state.toast.tone === "error" ? "error" : ""}" role="status">
      ${icon(state.toast.tone === "error" ? "alert" : state.toast.tone === "info" ? "clock" : "check", 14)}
      <span>${esc(state.toast.message)}</span>
    </div>
  `;
}

/* ----------------------------------------------------------------- mobile */

function renderMobileStage() {
  if (state.mobileTab === "chats") return renderMobileChats();
  if (state.mobileTab === "inbox") return renderMobileInbox();
  if (state.mobileTab === "spaces") return renderMobileSpaces();
  if (state.mobileTab === "settings") return "";
  if (state.mobileTab === "chat") {
    const chat = activeChat();
    if (!chat) return renderMobileChats();
    return renderChatStage();
  }
  return renderMobileChats();
}

function renderMobileChats() {
  const space = currentSpace();
  const subtitle = state.sortMode === "project"
    ? `${spaces.length} projects · ${spaces.reduce((sum, item) => sum + chatsOf(item.id).length, 0)} chats`
    : `${space.name} · ${chatsOf(space.id).length} chats`;
  return `
    <header class="stage-header">
      <button class="space-switcher" style="height:36px;padding:0 4px;flex:0 0 auto;width:auto" data-action="space-menu">
        <span class="space-glyph" style="width:26px;height:26px">${esc(space.glyph)}</span>
      </button>
      <div class="header-copy">
        <div class="header-title">Chats</div>
        <div class="header-space">${esc(subtitle)}</div>
      </div>
      <div class="header-actions">
        <button class="icon-btn" data-action="open-spotlight" aria-label="Search">${icon("search", 18)}</button>
        <button class="icon-btn" data-action="new-chat" aria-label="New chat">${icon("plus", 18)}</button>
      </div>
    </header>
    <div class="mobile-sort">
      <span class="sidebar-sort-label">Sort</span>
      ${renderSortSwitch()}
    </div>
    <div class="chat-list-view">
      <div class="chat-list-inner">
        ${renderChatGroups()}
      </div>
    </div>
  `;
}

function renderMobileInbox() {
  const list = visibleNotifications();
  return `
    <header class="stage-header">
      <div class="header-copy">
        <div class="header-title">Inbox</div>
        <div class="header-space">${list.length} items · blocking only</div>
      </div>
      <div class="header-actions">
        <button class="icon-btn" data-action="open-notif-panel" aria-label="Filters">${icon("filter", 18)}</button>
      </div>
    </header>
    <div class="chat-list-view">
      <div class="chat-list-inner">
        ${list.length ? list.map((notification) => `
          <div class="notif-row" style="background:rgba(255,255,255,.025);border:1px solid var(--border-faint);margin-bottom:8px;border-radius:14px">
            <span class="notification-icon">${icon(notification.type === "failed" ? "alert" : notification.type === "done" ? "check" : "shield", 13)}</span>
            <div class="notif-row-copy">
              <div class="notif-row-title">${esc(notification.title)}</div>
              <div class="notif-row-meta">${esc(notification.space)} · ${esc(notification.detail)}</div>
              <div class="notif-row-actions">
                ${notification.actions.includes("allow") ? `<button class="btn primary tiny" data-action="notif-action" data-notif="${notification.id}" data-op="allow">Allow</button>` : ""}
                ${notification.actions.includes("deny") ? `<button class="btn tiny" data-action="notif-action" data-notif="${notification.id}" data-op="deny">Deny</button>` : ""}
                <button class="btn ghost tiny" data-action="notif-action" data-notif="${notification.id}" data-op="open">Open</button>
              </div>
            </div>
          </div>
        `).join("") : `<p style="color:var(--text-tertiary);font-size:12px;padding:30px;text-align:center">Nothing needs you.</p>`}
      </div>
    </div>
  `;
}

function renderMobileSpaces() {
  return `
    <header class="stage-header">
      <div class="header-copy">
        <div class="header-title">Spaces</div>
        <div class="header-space">${spaces.length} projects</div>
      </div>
      <div class="header-actions">
        <button class="icon-btn" data-action="add-project" aria-label="Add project">${icon("plus", 18)}</button>
      </div>
    </header>
    <div class="chat-list-view">
      <div class="chat-list-inner">
        ${spaces.map((space) => `
          <button class="project-row" data-action="select-space" data-space="${space.id}" style="background:rgba(255,255,255,.025);border:1px solid var(--border-faint);margin-bottom:8px">
            <span class="space-glyph" style="color:${space.color}">${esc(space.glyph)}</span>
            <span class="project-copy"><b>${esc(space.name)}</b><span>${esc(space.path)} · ${chatsOf(space.id).length} chats</span></span>
            ${icon("chevron-right", 14)}
          </button>
        `).join("")}
      </div>
    </div>
  `;
}

function renderMobileSettings() {
  return renderSettings();
}

function renderMobileTabbar() {
  if (window.innerWidth > 819 || state.locked || state.onboarding || state.mobileTab === "chat") return "";
  const tab = state.mobileTab === "chat" ? "chats" : state.mobileTab;
  const items = [
    ["chats", "Chats", "chat"],
    ["inbox", "Inbox", "inbox"],
    ["spaces", "Spaces", "folder"],
    ["settings", "Settings", "sliders"],
  ];
  return `
    <nav class="mobile-tabbar" aria-label="Mobile">
      ${items.map(([id, label, iconName]) => `
        <button class="${tab === id ? "active" : ""}" data-action="mobile-tab" data-tab="${id}">
          <span style="position:relative">
            ${icon(iconName, 19)}
            ${id === "inbox" && blockingNotifications().length ? `<span class="badge">${blockingNotifications().length}</span>` : ""}
          </span>
          <span>${label}</span>
        </button>
      `).join("")}
    </nav>
  `;
}

/* -------------------------------------------------------------- event bus */

function closeMenus() {
  state.spaceMenu = false;
  state.toolMenu = false;
  state.chatMenu = null;
  state.queueMenu = null;
  state.composerMenu = null;
  render();
}

function closeTopOverlay() {
  if (state.locked) return;
  if (state.onboarding) { state.onboarding = false; render(); return; }
  if (state.dialog) { closeDialog(); return; }
  if (state.fullAccessConfirm) { state.fullAccessConfirm = false; render(); return; }
  if (state.spotlight) { closeSpotlight(); return; }
  if (state.projectPicker) { state.projectPicker = false; render(); return; }
  if (state.modelCatalog) { closeModelCatalog(); return; }
  if (state.modelPicker) { state.modelPicker = false; render(); return; }
  if (state.info) { state.info = false; render(); return; }
  if (studioOpen()) { closeStudio(); return; }
  if (state.notifPanel) { closeNotifPanel(); return; }
  if (state.settings) { closeSettings(); return; }
  if (state.git) { closeGit(); return; }
  if (state.spaceMenu || state.toolMenu || state.chatMenu || state.queueMenu || state.composerMenu) { closeMenus(); return; }
}

document.addEventListener("click", (event) => {
  const target = event.target.closest("[data-action]");
  if (!target) return;
  const action = target.dataset.action;

  if (action === "close-menus") { closeMenus(); return; }
  if (action === "close-dialog") { closeDialog(); return; }
  if (action === "close-project-picker") { state.projectPicker = false; render(); return; }
  if (action === "close-settings") { closeSettings(); return; }
  if (action === "close-git") { closeGit(); return; }
  if (action === "close-spotlight") { closeSpotlight(); return; }
  if (action === "close-notif-panel") { closeNotifPanel(); return; }
  if (action === "close-info") { state.info = false; render(); return; }
  if (action === "close-model") { state.modelPicker = false; render(); return; }
  if (action === "close-studio") { closeStudio(); return; }
  if (action === "full-access-cancel") { state.fullAccessConfirm = false; render(); return; }
  if (action === "close-project-picker") { state.projectPicker = false; render(); return; }

  switch (action) {
    case "noop":
      break;
    case "set-sort":
      setSortMode(target.dataset.mode);
      break;
    case "unlock":
      state.locked = false;
      render({ scrollBottom: true });
      break;
    case "space-menu":
      state.spaceMenu = !state.spaceMenu;
      state.toolMenu = false;
      render();
      break;
    case "select-space": {
      const spaceId = target.dataset.space;
      state.currentSpace = spaceId;
      state.spaceMenu = false;
      const first = state.tabs[spaceId]?.[0] || chatsOf(spaceId)[0]?.id;
      state.activeChat = first || null;
      if (first && !state.tabs[spaceId]?.includes(first)) {
        state.tabs[spaceId] = [first, ...(state.tabs[spaceId] || [])];
      }
      if (window.innerWidth <= 819) state.mobileTab = "chats";
      render({ scrollBottom: true });
      break;
    }
    case "open-chat":
      openChat(target.dataset.chat);
      break;
    case "close-tab":
      closeTab(target.dataset.chat, event);
      break;
    case "new-chat":
    case "new-tab":
      state.projectPicker = true;
      state.projectQuery = "";
      state.spaceMenu = false;
      state.toolMenu = false;
      render({ focus: "project-search" });
      break;
    case "create-chat-in-space":
      createChat(target.dataset.space);
      break;
    case "open-settings":
      openSettings(target.dataset.section || "general");
      break;
    case "settings-section":
      state.settingsSection = target.dataset.section;
      state.settings = target.dataset.section;
      render();
      break;
    case "open-git":
      openGit();
      break;
    case "git-section":
      state.gitSection = target.dataset.section;
      render();
      break;
    case "git-file":
      state.gitSelectedFile = target.dataset.file;
      render();
      break;
    case "git-ai":
      state.gitMessage = "feat(auth): split auth settings into focused blocks";
      showToast("AI message generated.", "success");
      break;
    case "git-commit":
    case "git-commit-push":
      showToast(action === "git-commit" ? "Committed." : "Committed and pushed.", "success");
      break;
    case "git-stage-all":
    case "git-unstage-all":
      showToast("Index updated.", "success");
      break;
    case "git-discard": {
      const key = "discard";
      if (!state.gitConfirm[key]) {
        state.gitConfirm[key] = true;
        showToast("Click Discard again to confirm.", "info");
        setTimeout(() => { state.gitConfirm[key] = false; }, 3000);
      } else {
        state.gitConfirm[key] = false;
        showToast("Changes discarded.", "info");
      }
      break;
    }
    case "git-fetch":
      showToast("Fetch complete.", "success");
      break;
    case "git-pull":
      showToast("Pull complete.", "success");
      break;
    case "git-push":
      showToast("Push complete.", "success");
      break;
    case "git-branch-create":
      showToast("Branch created.", "success");
      break;
    case "git-checkout":
      showToast("Checked out.", "success");
      break;
    case "git-pr-open":
    case "git-issue-open":
    case "git-release-open":
      showToast("Opened in browser (mock).", "info");
      break;
    case "git-pr-create":
      showToast("New pull request (mock).", "info");
      break;
    case "open-studio":
      openStudio();
      break;
    case "studio-select":
      state.studio.select = !state.studio.select;
      state.studio.annotation = null;
      render();
      break;
    case "studio-select-open":
      state.composerMenu = null;
      if (!studioOpen()) openStudio();
      state.studio.select = true;
      state.studio.annotation = null;
      render();
      break;
    case "studio-element":
      if (!state.studio.select) break;
      state.studio.annotation = { el: target.dataset.el, selector: target.dataset.selector || target.dataset.el, note: "" };
      render({ focus: "studio-note" });
      break;
    case "studio-attach": {
      if (!state.studio.annotation) break;
      const note = state.studio.annotation.note?.trim() || "Change this element.";
      state.studioAttachments.push({
        id: `att-${Date.now()}`,
        title: state.studio.annotation.el || state.studio.annotation.selector,
        note,
      });
      state.studio.annotation = null;
      state.studio.select = false;
      showToast("Attached to chat.", "success");
      break;
    }
    case "studio-cancel":
      state.studio.annotation = null;
      render();
      break;
    case "studio-refresh":
      showToast("Preview refreshed.", "info");
      break;
    case "studio-expand":
      state.studio.expanded = !state.studio.expanded;
      render();
      break;
    case "remove-attachment":
      state.studioAttachments = state.studioAttachments.filter((attachment) => attachment.id !== target.dataset.id);
      render();
      break;
    case "open-info":
      openInfo();
      break;
    case "open-model":
      openModelPicker();
      break;
    case "select-model": {
      state.model = target.dataset.model;
      state.recentModels = [state.model, ...state.recentModels.filter((id) => id !== state.model)].slice(0, 5);
      const chat = activeChat();
      if (chat) chat.modelId = state.model;
      state.modelPicker = false;
      state.modelCatalog = false;
      showToast(`Model set to ${models.find((model) => model.id === state.model)?.name}.`, "success");
      break;
    }
    case "open-model-catalog":
      openModelCatalog();
      break;
    case "close-model-catalog":
      closeModelCatalog();
      break;
    case "catalog-provider":
      state.catalogProvider = target.dataset.provider || null;
      render();
      break;
    case "toggle-recrafter":
      toggleRecrafter();
      break;
    case "open-spotlight":
      openSpotlight();
      break;
    case "spotlight-open": {
      if (target.dataset.kind === "chat") {
        closeSpotlight();
        openChat(target.dataset.id);
      } else {
        closeSpotlight();
        runAction(target.dataset.id);
      }
      break;
    }
    case "toggle-notifications":
      toggleNotifications();
      break;
    case "open-notif-panel":
      openNotifPanel();
      break;
    case "notif-filter":
      state.notifFilter = target.dataset.filter;
      render();
      break;
    case "notif-action":
      resolveNotification(target.dataset.notif, target.dataset.op);
      break;
    case "dismiss-notif":
      state.dismissedNotifications.push(target.dataset.notif);
      render();
      break;
    case "allow":
      allowApproval();
      break;
    case "deny":
      denyApproval();
      break;
    case "deny-note":
      state.approval.noteOpen = true;
      render({ focus: "deny-note-input" });
      break;
    case "deny-submit":
      state.approval.note = document.getElementById("deny-note-input")?.value || "";
      denyApproval();
      break;
    case "full-access":
      if (state.fullAccessEnabled) {
        state.fullAccessEnabled = false;
        showToast("Full Access disabled.", "info");
      } else {
        state.fullAccessConfirm = true;
        state.toolMenu = false;
        render();
      }
      break;
    case "full-access-confirm":
      state.fullAccessEnabled = true;
      state.fullAccessConfirm = false;
      state.approval.allowed = "allowed";
      state.dismissedNotifications.push("n1");
      const chat = findChat(state.approval.chatId).chat;
      if (chat) chat.status = "working";
      showToast("Full Access enabled. Every action runs without asking.", "info");
      break;
    case "tool-menu":
      state.toolMenu = !state.toolMenu;
      state.spaceMenu = false;
      render();
      break;
    case "composer-menu":
      state.composerMenu = { x: event.clientX, y: event.clientY };
      render();
      break;
    case "attach-file":
    case "attach-image":
      state.composerMenu = null;
      showToast("Attachment API is not wired in this prototype.", "info");
      break;
    case "select-agent":
      state.agent = target.dataset.agent;
      state.composerMenu = null;
      showToast(`Agent set to ${state.agent}.`, "success");
      break;
    case "queue-menu":
      state.queueMenu = { id: target.dataset.queue, x: event.clientX, y: event.clientY };
      render();
      break;
    case "queue-op": {
      const queue = queueFor(state.activeChat);
      const entry = queue.find((item) => item.id === target.dataset.queue);
      if (!entry) break;
      const op = target.dataset.op;
      if (op === "delete") {
        state.queues[state.activeChat] = queue.filter((item) => item.id !== entry.id);
        state.queueMenu = null;
        showToast("Queued message removed.", "info");
      } else if (op === "send") {
        state.queues[state.activeChat] = queue.filter((item) => item.id !== entry.id);
        state.composer = entry.text;
        state.queueMenu = null;
        sendMessage();
      } else if (op === "up" || op === "down") {
        const index = queue.indexOf(entry);
        const next = op === "up" ? index - 1 : index + 1;
        if (next >= 0 && next < queue.length) {
          queue.splice(index, 1);
          queue.splice(next, 0, entry);
        }
        state.queueMenu = null;
        showToast("Queue reordered.", "info");
      } else if (op === "steer") {
        entry.steer = !entry.steer;
        state.queueMenu = null;
        showToast(entry.steer ? "Will steer into the current run." : "Steer removed.", "info");
      } else if (op === "edit") {
        state.queueMenu = null;
        openDialog({
          kind: "queue-edit",
          title: "Edit queued message",
          message: "Change the text before it is sent.",
          icon: "edit",
          input: true,
          value: entry.text,
          confirmLabel: "Save",
          target: entry.id,
        });
        break;
      }
      render();
      break;
    }
    case "chat-op": {
      const chatId = target.dataset.chat;
      const op = target.dataset.op;
      const { chat } = findChat(chatId);
      if (!chat) break;
      state.chatMenu = null;
      if (op === "pin") {
        chat.pinned = !chat.pinned;
        showToast(chat.pinned ? "Pinned." : "Unpinned.", "success");
      } else if (op === "read") {
        chat.read = !chat.read;
        showToast(chat.read ? "Marked as read." : "Marked as unread.", "info");
      } else if (op === "archive") {
        state.tabs[state.currentSpace] = currentTabs().filter((id) => id !== chatId);
        if (state.activeChat === chatId) state.activeChat = currentTabs()[0] || null;
        showToast("Archived.", "info");
      } else if (op === "rename") {
        openDialog({ kind: "rename", title: "Rename chat", message: "Give this chat a clear name.", icon: "edit", input: true, value: chat.title, confirmLabel: "Save", target: chatId });
        return;
      } else if (op === "duplicate") {
        const copy = { ...chat, id: `${chat.id}-copy-${Date.now()}`, title: `${chat.title} copy`, time: "now", group: "Today", pinned: false };
        chatsOf(state.currentSpace).unshift(copy);
        state.tabs[state.currentSpace].push(copy.id);
        state.activeChat = copy.id;
        showToast("Duplicated.", "success");
      } else if (op === "export") {
        showToast("Exported as Markdown.", "success");
      } else if (op === "delete") {
        openDialog({ kind: "delete", title: "Delete chat?", message: "This removes the chat and its messages. This cannot be undone.", icon: "trash", confirmLabel: "Delete", danger: true, target: chatId });
        return;
      }
      render();
      break;
    }
    case "copy-text":
      navigator.clipboard?.writeText(target.dataset.text || "").then(() => showToast("Copied.", "success")).catch(() => showToast("Copy failed.", "error"));
      break;
    case "copy-message":
    case "copy-code": {
      const block = target.closest(".code-block");
      const text = block ? block.querySelector("pre")?.innerText || "" : target.closest(".message")?.innerText || "";
      navigator.clipboard?.writeText(text).then(() => showToast("Copied.", "success")).catch(() => showToast("Copy failed.", "error"));
      break;
    }
    case "edit-message":
      showToast("Edit is not wired in this prototype.", "info");
      break;
    case "retry-message":
      showToast("Retry is not wired in this prototype.", "info");
      break;
    case "branch-message":
      showToast("Branch is not wired in this prototype.", "info");
      break;
    case "tool-toggle":
      state.expandedTools[target.dataset.key] = !state.expandedTools[target.dataset.key];
      render();
      break;
    case "send":
      sendMessage();
      break;
    case "stop":
      stopRun();
      break;
    case "adopt": {
      const chat = activeChat();
      if (chat) {
        chat.readOnly = false;
        chat.messages.push({ role: "agent", time: "now", html: `<p>Session adopted. You can continue where it left off.</p>` });
      }
      showToast("Session adopted.", "success");
      break;
    }
    case "open-onboarding":
    case "show-onboarding":
      state.onboarding = true;
      state.onboardStep = 0;
      state.settings = null;
      render();
      break;
    case "onboard-step": {
      const step = target.dataset.step;
      state.onboardStep = Math.min(3, state.onboardStep + 1);
      if (step === "provider") { state.onboarding = false; openSettings("connection"); return; }
      if (step === "project") { state.onboarding = false; state.projectPicker = true; render({ focus: "project-search" }); return; }
      if (step === "chat") { state.onboarding = false; const first = chatsOf(state.currentSpace)[0]; if (first) openChat(first.id); else render(); return; }
      render();
      break;
    }
    case "skip-onboarding":
      state.onboarding = false;
      render();
      break;
    case "show-unlock":
      state.locked = true;
      state.settings = null;
      render({ focus: "unlock-input" });
      break;
    case "show-project-picker":
      state.settings = null;
      state.projectPicker = true;
      state.projectQuery = "";
      render({ focus: "project-search" });
      break;
    case "show-empty-chat": {
      state.settings = null;
      const id = `empty-${Date.now()}`;
      chatsOf(state.currentSpace).unshift({
        id, title: "New chat", time: "now", group: "Today", status: "idle", pinned: false, read: true, messages: [],
      });
      state.tabs[state.currentSpace].push(id);
      state.activeChat = id;
      render({ scrollBottom: true, focus: "composer-input" });
      break;
    }
    case "show-readonly": {
      state.settings = null;
      const id = `readonly-${Date.now()}`;
      chatsOf(state.currentSpace).unshift({
        id, title: "Imported session", time: "now", group: "Today", status: "idle", pinned: false, read: true,
        readOnly: true,
        messages: [{ role: "user", time: "Mon", text: "Imported from OpenCode. Adopt this session to continue." }],
      });
      state.tabs[state.currentSpace].push(id);
      state.activeChat = id;
      render({ scrollBottom: true });
      break;
    }
    case "add-project":
      state.projectPicker = false;
      state.spaceMenu = false;
      openDialog({
        kind: "add-project",
        title: "Add project",
        message: "Paste the absolute path of a folder. Kern works in the real workspace.",
        icon: "folder",
        input: true,
        value: "~/code/",
        placeholder: "~/code/project",
        confirmLabel: "Add project",
      });
      break;
    case "mobile-tab":
      state.mobileTab = target.dataset.tab;
      if (state.mobileTab === "settings") {
        openSettings("general");
      } else {
        state.settings = null;
        render();
      }
      break;
    case "mobile-back":
      state.mobileTab = "chats";
      render();
      break;
    case "dialog-confirm":
      confirmDialog();
      break;
    case "set-startup":
      state.appearance.startup = target.dataset.value;
      render();
      break;
    case "set-badge":
      state.appearance.badge = target.dataset.value;
      render();
      break;
    case "set-density":
      state.appearance.density = target.dataset.value;
      render();
      break;
    case "set-glass":
      state.appearance.glass = target.dataset.value;
      document.documentElement.dataset.glass = target.dataset.value;
      render();
      break;
    case "set-motion":
      state.appearance.motion = target.dataset.value;
      document.documentElement.dataset.motion = target.dataset.value;
      render();
      break;
    case "set-text-size":
      state.appearance.textSize = target.dataset.value;
      render();
      break;
    case "toggle-sounds":
      state.appearance.sounds = !state.appearance.sounds;
      render();
      break;
    case "test-sound":
      playSound("send");
      break;
    case "save-instructions":
      showToast("Instructions saved (mock).", "success");
      break;
    case "provider-connect":
    case "provider-manage":
      openSettings("connection");
      break;
    case "provider-custom":
      showToast("Custom provider form (mock).", "info");
      break;
    case "refresh-catalog":
      showToast("Catalog refreshed.", "success");
      break;
    case "save-key":
      showToast("Key saved to the vault.", "success");
      break;
    case "logout":
      showToast("Credential removed.", "info");
      break;
    case "usage-refresh":
      showToast("Usage refreshed.", "success");
      break;
    case "toggle-notif-setting":
      showToast("Preference saved.", "success");
      break;
    case "open-device":
      showToast("Opening verification page (mock).", "info");
      break;
    case "set-space-color":
      currentSpace().color = target.dataset.color;
      showToast("Space color updated.", "success");
      break;
    case "run-command":
      showToast("Command queued (mock).", "info");
      break;
    case "open-settings-section":
      openSettings(target.dataset.section);
      break;
    default:
      break;
  }
});

function runAction(action) {
  if (action === "new-chat") { state.projectPicker = true; render({ focus: "project-search" }); }
  else if (action === "open-git") openGit();
  else if (action === "open-studio") openStudio();
  else if (action === "open-settings") openSettings("general");
  else if (action === "full-access") { state.fullAccessConfirm = true; render(); }
  else if (action === "show-onboarding") { state.onboarding = true; state.onboardStep = 0; render(); }
}

function confirmDialog() {
  const dialog = state.dialog;
  if (!dialog) return;
  if (dialog.kind === "rename") {
    const value = document.getElementById("dialog-input")?.value?.trim();
    if (value) {
      const { chat } = findChat(dialog.target);
      if (chat) chat.title = value;
      showToast("Renamed.", "success");
    }
  } else if (dialog.kind === "delete") {
    const { chat, space } = findChat(dialog.target);
    if (chat) {
      chatStore[space.id] = chatsOf(space.id).filter((item) => item.id !== chat.id);
      state.tabs[space.id] = (state.tabs[space.id] || []).filter((id) => id !== chat.id);
      if (state.activeChat === chat.id) state.activeChat = state.tabs[space.id][0] || null;
      showToast("Deleted.", "info");
    }
  } else if (dialog.kind === "queue-edit") {
    const value = document.getElementById("dialog-input")?.value?.trim();
    if (value) {
      const entry = queueFor(state.activeChat).find((item) => item.id === dialog.target);
      if (entry) entry.text = value;
      showToast("Queued message updated.", "success");
    }
  } else if (dialog.kind === "add-project") {
    const value = document.getElementById("dialog-input")?.value?.trim();
    if (value) {
      const name = value.split("/").filter(Boolean).pop() || "Project";
      const id = `space-${Date.now()}`;
      const colors = ["#7A9CC6", "#74B3A8", "#A08CC6", "#C6A472", "#C68C9C", "#8FBF8A"];
      spaces.push({ id, name: name[0].toUpperCase() + name.slice(1), path: value, branch: "main", color: colors[spaces.length % colors.length], glyph: name[0].toUpperCase() });
      state.currentSpace = id;
      chatStore[id] = [];
      state.tabs[id] = [];
      createChat(id);
      state.settings = null;
      showToast("Project added.", "success");
      state.dialog = null;
      render({ scrollBottom: true });
      return;
    }
  }
  state.dialog = null;
  render();
}

/* ------------------------------------------------------------- input events */

document.addEventListener("input", (event) => {
  const input = event.target;
  const name = input.dataset.input;
  if (!name) return;
  if (name === "spotlight") {
    state.spotlightQuery = input.value;
    state.spotlightIndex = 0;
    render({ focus: "spotlight-input" });
  } else if (name === "model-search") {
    state.modelQuery = input.value;
    render({ focus: "model-search" });
  } else if (name === "catalog-search") {
    state.catalogQuery = input.value;
    render({ focus: "catalog-search" });
  } else if (name === "project-search") {
    state.projectQuery = input.value;
    render({ focus: "project-search" });
  } else if (name === "deny-note") {
    state.approval.note = input.value;
  } else if (name === "studio-note") {
    if (state.studio.annotation) state.studio.annotation.note = input.value;
  } else if (name === "git-message") {
    state.gitMessage = input.value;
  } else if (name === "dialog") {
    if (state.dialog) state.dialog.value = input.value;
  }
});

document.addEventListener("change", (event) => {
  const select = event.target;
  if (select.dataset.input === "git-message") state.gitMessage = select.value;
});

document.addEventListener("input", (event) => {
  const input = event.target;
  if (input.id === "composer-input") {
    state.composer = input.value;
    input.style.height = "auto";
    input.style.height = `${Math.min(input.scrollHeight, 200)}px`;
  }
  if (input.id === "unlock-input") {
    // Enter is handled by keydown.
  }
});

document.addEventListener("focusin", (event) => {
  if (event.target.id === "composer-input" && !state.composerFocus) {
    state.composerFocus = true;
    document.querySelector(".composer")?.classList.add("focus");
  }
});

document.addEventListener("focusout", (event) => {
  if (event.target.id === "composer-input") {
    state.composerFocus = false;
    document.querySelector(".composer")?.classList.remove("focus");
  }
});

document.addEventListener("keydown", (event) => {
  const mod = event.metaKey || event.ctrlKey;

  if (event.target.id === "composer-input") {
    if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
      event.preventDefault();
      sendMessage();
      return;
    }
  }

  if (event.target.id === "unlock-input" && event.key === "Enter") {
    event.preventDefault();
    state.locked = false;
    render({ scrollBottom: true });
    return;
  }

  if (event.target.id === "spotlight-input") {
    const results = spotlightResults();
    if (event.key === "ArrowDown") {
      event.preventDefault();
      state.spotlightIndex = (state.spotlightIndex + 1) % Math.max(1, results.length);
      render({ focus: "spotlight-input" });
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      state.spotlightIndex = (state.spotlightIndex - 1 + results.length) % Math.max(1, results.length);
      render({ focus: "spotlight-input" });
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      const result = results[state.spotlightIndex];
      if (result) {
        closeSpotlight();
        if (result.chatId) openChat(result.chatId);
        else runAction(result.action);
      }
      return;
    }
  }

  if (event.key === "Escape") {
    event.preventDefault();
    closeTopOverlay();
    return;
  }

  if (mod && event.key.toLowerCase() === "k") {
    event.preventDefault();
    openSpotlight();
    return;
  }
  if (mod && event.key.toLowerCase() === "n" && !event.shiftKey) {
    event.preventDefault();
    state.projectPicker = true;
    render({ focus: "project-search" });
    return;
  }
  if (mod && event.key.toLowerCase() === "t") {
    event.preventDefault();
    state.projectPicker = true;
    render({ focus: "project-search" });
    return;
  }
  if (mod && event.key.toLowerCase() === "w") {
    event.preventDefault();
    if (state.activeChat) closeTab(state.activeChat);
    return;
  }
  if (mod && event.key === ",") {
    event.preventDefault();
    openSettings("general");
    return;
  }
});

document.addEventListener("contextmenu", (event) => {
  const row = event.target.closest(".chat-row");
  if (!row) return;
  event.preventDefault();
  state.chatMenu = { chatId: row.dataset.chat, x: event.clientX, y: event.clientY };
  render();
});

/* --------------------------------------------------------------- drag */

let dragging = null;

document.addEventListener("pointerdown", (event) => {
  const head = event.target.closest("[data-drag]");
  if (!head) return;
  if (event.target.closest("button")) return;
  const win = head.dataset.drag;
  const el = head.closest(".floating");
  if (!el) return;
  const rect = el.getBoundingClientRect();
  dragging = {
    win,
    el,
    startX: event.clientX,
    startY: event.clientY,
    origX: rect.left,
    origY: rect.top,
  };
  head.setPointerCapture?.(event.pointerId);
  event.preventDefault();
});

document.addEventListener("pointermove", (event) => {
  if (!dragging) return;
  const x = dragging.origX + event.clientX - dragging.startX;
  const y = dragging.origY + event.clientY - dragging.startY;
  dragging.el.style.left = `${x}px`;
  dragging.el.style.top = `${y}px`;
});

document.addEventListener("pointerup", () => {
  if (!dragging) return;
  const { win, el } = dragging;
  if (state.windows[win]) {
    state.windows[win].x = el.offsetLeft;
    state.windows[win].y = el.offsetTop;
  }
  dragging = null;
});

/* -------------------------------------------------------------- sounds */

let audioContext;
function playSound(kind) {
  if (!state.appearance.sounds) return;
  try {
    audioContext ||= new (window.AudioContext || window.webkitAudioContext)();
    const ctx = audioContext;
    const now = ctx.currentTime;
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.connect(gain);
    gain.connect(ctx.destination);
    const map = {
      send: { f: 620, to: 720, dur: 0.09, vol: 0.035 },
      receive: { f: 520, to: 660, dur: 0.14, vol: 0.03 },
      approval: { f: 880, to: 880, dur: 0.18, vol: 0.04 },
      error: { f: 190, to: 160, dur: 0.16, vol: 0.04 },
    };
    const sound = map[kind] || map.send;
    osc.type = "sine";
    osc.frequency.setValueAtTime(sound.f, now);
    osc.frequency.exponentialRampToValueAtTime(sound.to, now + sound.dur);
    gain.gain.setValueAtTime(0.0001, now);
    gain.gain.exponentialRampToValueAtTime(sound.vol, now + 0.012);
    gain.gain.exponentialRampToValueAtTime(0.0001, now + sound.dur);
    osc.start(now);
    osc.stop(now + sound.dur + 0.02);
  } catch {
    /* audio is optional */
  }
}

/* ------------------------------------------------------------------ boot */

const params = new URLSearchParams(window.location.search);
if (params.get("notifications") === "off") state.notificationsOpen = false;
if (params.get("notifications") === "on") state.notificationsOpen = true;
if (params.get("screen") === "onboarding") state.onboarding = true;
if (params.get("screen") === "chat") state.mobileTab = "chat";
if (params.get("screen") === "inbox") state.mobileTab = "inbox";
if (params.get("screen") === "spaces") state.mobileTab = "spaces";
if (params.get("screen") === "settings") {
  state.mobileTab = "settings";
  state.settings = "general";
  state.settingsSection = "general";
}
if (params.get("screen") === "unlock") state.locked = true;
if (params.get("screen") === "empty") {
  const id = "empty-demo";
  chatsOf(state.currentSpace).unshift({ id, title: "New chat", time: "now", group: "Today", status: "idle", pinned: false, read: true, messages: [] });
  state.tabs[state.currentSpace] = [id];
  state.activeChat = id;
}
if (params.get("screen") === "readonly") {
  const id = "readonly-demo";
  chatsOf(state.currentSpace).unshift({
    id,
    title: "Imported session",
    time: "Mon",
    group: "Today",
    status: "idle",
    pinned: false,
    read: true,
    readOnly: true,
    messages: [{ role: "user", time: "Mon", text: "Imported from OpenCode. Adopt this session to continue." }],
  });
  state.tabs[state.currentSpace] = [id];
  state.activeChat = id;
}
if (params.get("studio") === "1") openStudio();
if (params.get("model") === "1") openModelPicker();
if (params.get("catalog") === "1") state.modelCatalog = true;
if (params.get("recrafter") === "1") state.recrafter = true;
if (params.get("sort") === "project") state.sortMode = "project";
if (params.get("sort") === "date") state.sortMode = "date";
if (params.get("composer") === "1") state.composerMenu = { x: 0, y: 0 };
if (params.get("info") === "1") openInfo();
if (params.get("fullaccess") === "1") state.fullAccessConfirm = true;
if (params.get("projectpicker") === "1") state.projectPicker = true;
if (params.get("settings")) {
  state.settings = params.get("settings");
  state.settingsSection = params.get("settings");
}
if (params.get("git") === "1") state.git = true;
if (params.get("spotlight") === "1") state.spotlight = true;
if (params.get("notifpanel") === "1") state.notifPanel = true;

window.addEventListener("resize", () => {
  if (window.innerWidth <= 819 && state.mobileTab === "chat" && !state.activeChat) state.mobileTab = "chats";
  render();
});

render({ scrollToLastUser: true });
