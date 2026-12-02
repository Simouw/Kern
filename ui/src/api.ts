export type ModelRef = { providerId?: string; providerID?: string; modelId?: string; modelID?: string; variant?: string };

export type Session = {
  id: string;
  projectId: string;
  parentId?: string | null;
  slug: string;
  directory: string;
  title?: string | null;
  agent?: string | null;
  model?: { providerId: string; modelId: string; variant?: string } | null;
  cost: number;
  tokens: { input: number; output: number; reasoning: number; cacheRead: number; cacheWrite: number };
  readOnly: boolean;
  timeCreated: number;
  timeUpdated: number;
  timeArchived?: number | null;
};

export type SessionState = {
  sessionId: string;
  state: string;
  attention: "needs_you" | "working" | "done" | "none" | string;
  since: number;
  currentAction?: string | null;
  lastOutcome?: string | null;
  unread: boolean;
  reviewedAt?: number | null;
  dismissedAt?: number | null;
  updated: number;
};

export type SearchHit = { session: Session; snippet: string };

export type InboxEntry = {
  session: Session;
  project?: {
    id: string;
    name?: string | null;
    worktree: string;
    icon?: string | null;
    iconColor?: string | null;
  } | null;
  state: SessionState;
  pending?: { id: string; sessionID: string; permission: string; pattern: string; title: string } | null;
  queued: number;
  now: number;
};

export type QueueEntry = {
  id: string;
  texts: string[];
  model?: ModelRef | null;
  agent?: string | null;
  steer: boolean;
  status?: string;
  timeCreated: number;
};

export type Project = {
  id: string;
  worktree: string;
  name?: string | null;
  vcs?: string | null;
  iconColor?: string | null;
  icon?: string | null;
  instructions?: string | null;
  defaultModel?: ModelRef | null;
  defaultAgent?: string | null;
  timeUpdated: number;
  timeActive: number;
};

export type Part = {
  id?: string;
  type: string;
  text?: string;
  callId?: string;
  tool?: string;
  status?: string;
  input?: unknown;
  output?: string | null;
  title?: string | null;
  error?: string | null;
  reason?: string;
  cost?: number;
  tokens?: { input: number; output: number };
  hash?: string;
  files?: string[];
  path?: string;
  timeStart?: number;
  timeEnd?: number;
  timeCreated?: number;
  timeUpdated?: number;
};

export type Message = {
  id: string;
  sessionId: string;
  role: "user" | "assistant" | "system";
  seq: number;
  timeCreated: number;
  timeUpdated?: number;
  model?: string | null;
  agent?: string | null;
};

export type TimelineItem = { message: Message; parts: Part[] };

export type ModelInfo = {
  providerID: string;
  modelID: string;
  name: string;
  family?: string | null;
  reasoning: boolean;
  toolCall: boolean;
  attachment?: boolean;
  context: number;
  output: number;
  cost?: { input?: number; output?: number; cacheRead?: number; cacheWrite?: number } | null;
  status?: string | null;
};

export type ProviderInfo = {
  id: string;
  name: string;
  env?: string[];
  api?: string | null;
  integrationId?: string | null;
  modelCount: number;
  configured?: boolean;
  envReady?: boolean;
};

export type AgentInfo = { name: string; description: string; mode: "primary" | "subagent"; steps: number };

export type PermissionRequest = {
  id: string;
  sessionID: string;
  permission: string;
  pattern: string;
  title: string;
};

export class Unauthorized extends Error {}

const TOKEN_KEY = "kern.token";

export function loadToken(): string {
  const url = new URL(window.location.href);
  const fromUrl = url.searchParams.get("token");
  if (fromUrl) {
    localStorage.setItem(TOKEN_KEY, fromUrl);
    url.searchParams.delete("token");
    window.history.replaceState({}, "", url.toString());
    return fromUrl;
  }
  return localStorage.getItem(TOKEN_KEY) ?? localStorage.getItem("rcode.token") ?? "";
}

export function saveToken(token: string) {
  if (token) localStorage.setItem(TOKEN_KEY, token);
  else localStorage.removeItem(TOKEN_KEY);
}

export function token(): string {
  return localStorage.getItem(TOKEN_KEY) ?? localStorage.getItem("rcode.token") ?? "";
}

async function request<T>(path: string, init: RequestInit = {}): Promise<T> {
  const headers = new Headers(init.headers);
  headers.set("accept", "application/json");
  if (init.body) headers.set("content-type", "application/json");
  const current = token();
  if (current) headers.set("authorization", `Bearer ${current}`);
  const response = await fetch(path, { ...init, headers });
  if (response.status === 401) throw new Unauthorized("unauthorized");
  if (!response.ok) {
    const body = await response.json().catch(() => ({ error: response.statusText }));
    throw new Error(body.error ?? `HTTP ${response.status}`);
  }
  return (await response.json()) as T;
}

export type DirBrowseEntry = {
  name: string;
  path: string;
  isGit: boolean;
  hidden: boolean;
};

export type DirBrowseResult = {
  current: string;
  parent?: string | null;
  separator: string;
  crumbs: { name: string; path: string }[];
  roots: { name: string; path: string; kind: "home" | "folder" | "code" | "drive" }[];
  entries: DirBrowseEntry[];
  truncated: boolean;
};

export type UsageTokens = {
  input: number;
  output: number;
  reasoning: number;
  cacheRead: number;
  cacheWrite: number;
};

export type ProviderModelUsage = {
  id: string;
  name: string;
  requests: number;
  cost: number;
  tokens: UsageTokens;
  totalTokens: number;
  lastUsed: number;
};

export type ProviderQuota =
  | {
      kind: "opencode";
      org?: { id?: string | null; name?: string | null };
      go?: { rolling: Meter; weekly: Meter; monthly: Meter } | null;
      budgets?: unknown[];
    }
  | {
      kind: "openrouter";
      usage?: number | null;
      limit?: number | null;
      limitRemaining?: number | null;
      limitReset?: string | null;
      isFreeTier?: boolean | null;
      totalCredits?: number | null;
      totalUsage?: number | null;
    }
  | {
      kind: "deepseek";
      isAvailable: boolean;
      balances: {
        currency: string;
        totalBalance: string;
        grantedBalance: string;
        toppedUpBalance: string;
      }[];
    };

export type ProviderUsageEntry = {
  id: string;
  name: string;
  integrationId: string;
  configured: boolean;
  connectionMethod: "cli" | "device" | "key" | "env" | "none" | string;
  connectionDetail?: string | null;
  modelCount: number;
  requests: number;
  sessions: number;
  cost: number;
  tokens: UsageTokens;
  totalTokens: number;
  lastUsed?: number | null;
  models: ProviderModelUsage[];
  quota?: ProviderQuota | null;
};

export type UsageReport = {
  connected: boolean;
  opencodeConnected?: boolean;
  org?: { id?: string; name?: string };
  go?: { rolling: Meter; weekly: Meter; monthly: Meter };
  budgets?: unknown[];
  days?: number | null;
  summary?: {
    connectedProviders: number;
    usedProviders: number;
    totalRequests: number;
    totalSessions: number;
    totalCost: number;
    totalTokens: UsageTokens;
    totalTokenCount: number;
  };
  providers?: ProviderUsageEntry[];
};

export const api = {
  health: () => request<{ status: string; version: string }>("/health"),
  projects: () => request<Project[]>("/api/project"),
  createProject: (directory: string) =>
    request<Project>("/api/project", { method: "POST", body: JSON.stringify({ directory }) }),
  browseDirs: (path?: string, hidden = false) => {
    const params = new URLSearchParams();
    if (path && path.trim()) params.set("path", path.trim());
    if (hidden) params.set("hidden", "true");
    const suffix = params.toString();
    return request<DirBrowseResult>(`/api/fs/dirs${suffix ? `?${suffix}` : ""}`);
  },
  createDir: (parent: string, name: string) =>
    request<{ name: string; path: string }>("/api/fs/mkdir", {
      method: "POST",
      body: JSON.stringify({ parent, name }),
    }),
  updateProject: (
    id: string,
    body: {
      name?: string;
      iconColor?: string;
      icon?: string;
      instructions?: string;
      defaultModel?: string;
      defaultAgent?: string;
    },
  ) =>
    request<Project>(`/api/project/${id}`, {
      method: "PATCH",
      body: JSON.stringify(body),
    }),
  sessions: (projectId?: string, options?: { archived?: boolean; limit?: number }) => {
    const params = new URLSearchParams();
    if (projectId) params.set("projectID", projectId);
    if (options?.archived) params.set("archived", "true");
    params.set("limit", String(options?.limit ?? 500));
    const suffix = params.toString();
    return request<Session[]>(`/api/session${suffix ? `?${suffix}` : ""}`);
  },
  session: (id: string) => request<Session>(`/api/session/${id}`),
  eventCursor: (id: string) =>
    request<{ seq: number }>(`/api/session/${id}/event-cursor`),
  sessionState: (id: string) =>
    request<{
      busy: boolean;
      permission: PermissionRequest | null;
      queued: number;
      state?: SessionState;
    }>(`/api/session/${id}/state`),
  search: (query: string, limit = 20) =>
    request<SearchHit[]>(`/api/search?q=${encodeURIComponent(query)}&limit=${limit}`),
  inbox: (options?: { archived?: boolean; limit?: number }) => {
    const params = new URLSearchParams();
    if (options?.archived) params.set("archived", "true");
    if (options?.limit) params.set("limit", String(options.limit));
    return request<InboxEntry[]>(`/api/inbox${params.toString() ? `?${params}` : ""}`);
  },
  markRead: (id: string) =>
    request<SessionState>(`/api/session/${id}/read`, { method: "POST", body: JSON.stringify({}) }),
  markReviewed: (id: string, turnId?: string) =>
    request<SessionState>(`/api/session/${id}/reviewed`, {
      method: "POST",
      body: JSON.stringify({ turnId }),
    }),
  queue: (id: string) => request<QueueEntry[]>(`/api/session/${id}/queue`),
  deleteQueue: (id: string, queueId: string) =>
    request<{ deleted: boolean }>(`/api/session/${id}/queue/${queueId}`, { method: "DELETE" }),
  updateQueue: (id: string, queueId: string, text: string) =>
    request<{ updated: boolean }>(`/api/session/${id}/queue/${queueId}`, {
      method: "PATCH",
      body: JSON.stringify({ text }),
    }),
  moveQueue: (id: string, queueId: string, index: number) =>
    request<{ moved: boolean; index: number }>(`/api/session/${id}/queue/${queueId}/move`, {
      method: "POST",
      body: JSON.stringify({ index }),
    }),
  resumeQueue: (id: string, queueId: string) =>
    request<{ accepted: boolean }>(`/api/session/${id}/queue/${queueId}/resume`, {
      method: "POST",
      body: JSON.stringify({}),
    }),
  updateSession: (id: string, body: { title?: string; archived?: boolean }) =>
    request<Session>(`/api/session/${id}`, { method: "PATCH", body: JSON.stringify(body) }),
  createSession: (body: { projectId?: string; directory?: string; title?: string; model?: string; agent?: string }) =>
    request<Session>("/api/session", { method: "POST", body: JSON.stringify(body) }),
  deleteSession: (id: string) => request<{ deleted: boolean }>(`/api/session/${id}`, { method: "DELETE" }),
  adopt: (id: string) => request<Session>(`/api/session/${id}/adopt`, { method: "POST" }),
  editMessage: (id: string, messageId: string, text: string) =>
    request<{ accepted: boolean; messageId: string }>(`/api/session/${id}/message/${messageId}`, {
      method: "PATCH",
      body: JSON.stringify({ text }),
    }),
  retryMessage: (id: string, messageId: string) =>
    request<{ accepted: boolean; messageId: string }>(`/api/session/${id}/message/${messageId}/retry`, {
      method: "POST",
      body: JSON.stringify({}),
    }),
  snapshotDiff: (id: string, messageId: string) =>
    request<{ added: number; modified: number; deleted: number; files: { path: string; status: string }[] }>(
      `/api/session/${id}/snapshot/diff`,
      { method: "POST", body: JSON.stringify({ messageId }) },
    ),
  revertSnapshot: (id: string, messageId: string) =>
    request<{ ok: boolean; restored: number; removed: number }>(`/api/session/${id}/revert`, {
      method: "POST",
      body: JSON.stringify({ messageId }),
    }),
  branchMessage: (id: string, messageId: string) =>
    request<Session>(`/api/session/${id}/message/${messageId}/branch`, {
      method: "POST",
      body: JSON.stringify({}),
    }),
  forkSession: (id: string, title?: string) =>
    request<Session>(`/api/session/${id}/fork`, {
      method: "POST",
      body: JSON.stringify({ title }),
    }),
  timeline: (id: string) => request<TimelineItem[]>(`/api/session/${id}/message`),
  send: (
    id: string,
    body: {
      parts: { type: string; text?: string; mime?: string; data?: string; name?: string }[];
      model?: string;
      agent?: string;
      attachmentIds?: string[];
    },
  ) =>
    request<{ accepted: boolean; queued: boolean }>(`/api/session/${id}/message`, {
      method: "POST",
      body: JSON.stringify(body),
    }),
  interrupt: (id: string) =>
    request<{ interrupted: boolean }>(`/api/session/${id}/interrupt`, { method: "POST" }),
  reply: (sessionId: string, permissionId: string, reply: "allow" | "deny") =>
    request<{ ok: boolean }>(`/api/session/${sessionId}/permission/${permissionId}`, {
      method: "POST",
      body: JSON.stringify({ reply }),
    }),
  agents: () => request<AgentInfo[]>("/api/agent"),
  models: (query?: { q?: string; provider?: string; limit?: number; toolCall?: boolean }) => {
    const params = new URLSearchParams();
    if (query?.q) params.set("q", query.q);
    if (query?.provider) params.set("provider", query.provider);
    if (query?.limit) params.set("limit", String(query.limit));
    if (query?.toolCall) params.set("toolCall", "true");
    const suffix = params.toString();
    return request<ModelInfo[]>(`/api/model${suffix ? `?${suffix}` : ""}`);
  },
  refreshModels: () =>
    request<{ providers: number }>("/api/model/refresh", { method: "POST" }),
  providers: () => request<Record<string, ProviderInfo>>("/api/provider"),
  config: () => request<{ neverAskPermissions?: boolean } & Record<string, unknown>>("/api/config"),
  setNeverAskPermissions: (enabled: boolean) =>
    request<{ ok: boolean; neverAskPermissions: boolean }>("/api/config", {
      method: "PATCH",
      body: JSON.stringify({ neverAskPermissions: enabled }),
    }),
  usage: (days?: number) => {
    const query = days && days > 0 ? `?days=${days}` : "";
    return request<UsageReport>(`/api/usage${query}`);
  },
  dismissSession: (id: string) =>
    request<SessionState>(`/api/session/${id}/dismiss`, { method: "POST" }),
  openUrl: (url: string) =>
    request<{ opened: boolean; url: string }>("/api/system/open-url", {
      method: "POST",
      body: JSON.stringify({ url }),
    }),
  dismissAllInbox: () =>
    request<{ dismissed: number }>("/api/inbox/dismiss-all", { method: "POST" }),
  workspaceFiles: (query: {
    sessionId?: string;
    directory?: string;
    q?: string;
    limit?: number;
  }) => {
    const params = new URLSearchParams();
    if (query.sessionId) params.set("sessionId", query.sessionId);
    if (query.directory) params.set("directory", query.directory);
    if (query.q) params.set("q", query.q);
    if (query.limit) params.set("limit", String(query.limit));
    return request<{ files: WorkspaceFileEntry[] }>(`/api/workspace/files?${params.toString()}`);
  },
  workspaceFile: (query: {
    sessionId?: string;
    directory?: string;
    path: string;
    line?: number;
    maxLines?: number;
  }) => {
    const params = new URLSearchParams({ path: query.path });
    if (query.sessionId) params.set("sessionId", query.sessionId);
    if (query.directory) params.set("directory", query.directory);
    if (query.line) params.set("line", String(query.line));
    if (query.maxLines) params.set("maxLines", String(query.maxLines));
    return request<WorkspaceFileContent>(`/api/workspace/file?${params.toString()}`);
  },
  stickies: (projectId?: string) => {
    const suffix = projectId ? `?projectId=${encodeURIComponent(projectId)}` : "";
    return request<StickyNote[]>(`/api/sticky${suffix}`);
  },
  createSticky: (body: {
    projectId: string;
    title: string;
    body: string;
    color?: string;
    pinned?: boolean;
  }) =>
    request<StickyNote>("/api/sticky", {
      method: "POST",
      body: JSON.stringify(body),
    }),
  updateSticky: (
    id: string,
    body: { title?: string; body?: string; color?: string; pinned?: boolean },
  ) =>
    request<StickyNote>(`/api/sticky/${id}`, {
      method: "PATCH",
      body: JSON.stringify(body),
    }),
  deleteSticky: (id: string) =>
    request<{ deleted: boolean }>(`/api/sticky/${id}`, { method: "DELETE" }),
};

export type WorkspaceFileEntry = {
  path: string;
  name: string;
  ext: string;
  size: number;
};

export type WorkspaceFileContent = {
  path: string;
  startLine: number;
  endLine: number;
  totalLines: number;
  truncated: boolean;
  binary: boolean;
  size: number;
  content: string;
};

export type StickyNote = {
  id: string;
  projectId: string;
  title: string;
  body: string;
  color: string;
  pinned: boolean;
  timeCreated: number;
  timeUpdated: number;
};

export type SourceMatch = {
  path: string;
  line: number;
  score: number;
  reason: string;
};

export type Meter = { status: string; percent: number; resetsAt: string };

export function eventSource(sessionId: string, after: number, onEvent: (event: any) => void) {
  const params = new URLSearchParams({ token: token(), sessionID: sessionId, after: String(after) });
  const source = new EventSource(`/api/event?${params.toString()}`);
  source.onmessage = (message) => {
    try {
      onEvent(JSON.parse(message.data));
    } catch {
      /* ignore malformed frames */
    }
  };
  return source;
}

export type Selection = {
  url?: string;
  viewport?: { width: number; height: number };
  element?: { tag?: string; id?: string | null; classes?: string[]; text?: string; box?: unknown };
  selector?: string | null;
  rect?: unknown;
  summary?: string;
  time?: number;
  sourceHint?: SourceMatch | null;
};

export type StudioAttachment = {
  id: string;
  kind: "comment" | "selection" | string;
  title: string;
  body: string;
  target?: string | null;
  url?: string | null;
  docId?: string | null;
  nodeIds: string[];
  selection?: Selection | null;
  timeCreated: number;
};

export type RecrafterReport = {
  root: string;
  name?: string | null;
  frameworks: string[];
  packageManager: string;
  scripts: Record<string, string>;
  dependencies: string[];
  entryPoints: string[];
  routes: string[];
  components: string[];
  assets: number;
  sourceFiles: number;
  hasElectron: boolean;
  hasTauri: boolean;
  notes: string[];
  timeCreated: number;
};

export type StudioCompatibility = {
  compatible: boolean;
  hasStaticPreview: boolean;
  frameworks: string[];
  devCommand?: string | null;
  defaultPort?: number | null;
  previewRoot: string;
  reason: string;
};

export type StudioInfo = {
  sessionId: string;
  source: string;
  workspace: string;
  previewUrl: string;
  token: string;
  upstream?: string | null;
  attachments: StudioAttachment[];
  selection?: Selection | null;
  timeCreated: number;
};

export const studioApi = {
  start: (
    sessionId: string,
    body: { command?: string; port?: number; upstream?: string } = {},
  ) =>
    request<StudioInfo>(`/api/studio/${sessionId}/start`, {
      method: "POST",
      body: JSON.stringify(body),
    }),
  get: (sessionId: string) => request<StudioInfo>(`/api/studio/${sessionId}`),
  previewStatus: (sessionId: string) =>
    request<{ ok: boolean; status: number; message: string }>(
      `/api/studio/${sessionId}/preview-status`,
    ),
  stop: (sessionId: string) =>
    request<{ stopped: boolean }>(`/api/studio/${sessionId}/stop`, { method: "POST" }),
  selection: (sessionId: string, selection: Selection) =>
    request<Selection>(`/api/studio/${sessionId}/selection`, {
      method: "POST",
      body: JSON.stringify(selection),
    }),
  attachments: (sessionId: string) =>
    request<StudioAttachment[]>(`/api/studio/${sessionId}/attachments`),
  attach: (
    sessionId: string,
    body: {
      kind?: string;
      title?: string;
      body: string;
      url?: string;
      docId?: string;
      nodeIds?: string[];
      selection?: Selection;
    },
  ) =>
    request<StudioAttachment>(`/api/studio/${sessionId}/attachments`, {
      method: "POST",
      body: JSON.stringify(body),
    }),
  updateAttachment: (sessionId: string, attachmentId: string, body: string) =>
    request<StudioAttachment>(`/api/studio/${sessionId}/attachment/${attachmentId}`, {
      method: "PATCH",
      body: JSON.stringify({ body }),
    }),
  removeAttachment: (sessionId: string, attachmentId: string) =>
    request<{ deleted: boolean }>(
      `/api/studio/${sessionId}/attachment/${attachmentId}`,
      { method: "DELETE" },
    ),
  recrafter: (sessionId: string) =>
    request<RecrafterReport>(`/api/studio/${sessionId}/recrafter`),
  compatibility: (sessionId: string) =>
    request<StudioCompatibility>(`/api/studio/${sessionId}/compatibility`),
};

export type AuthCredential = {
  id: string;
  integrationID: string;
  label: string;
  method?: string | null;
  active: boolean;
  org?: string | null;
};

export type AuthState = { connected: boolean; credentials: AuthCredential[] };

export type DeviceStart = {
  id: string;
  userCode: string;
  verificationUri: string;
  expiresIn: number;
  interval: number;
  server: string;
};

export type DevicePoll = {
  status: "pending" | "connected";
  interval?: number;
  label?: string;
  org?: string | null;
};

export const providerApi = {
  add: (body: {
    id: string;
    name?: string;
    baseUrl: string;
    protocol?: string;
    apiKeyEnv?: string;
    apiKey?: string;
    models: string[];
  }) =>
    request<{ ok: boolean; provider: string }>("/api/provider/custom", {
      method: "POST",
      body: JSON.stringify(body),
    }),
  remove: (id: string) =>
    request<{ removed: boolean }>(`/api/provider/${id}`, { method: "DELETE" }),
};

export const authApi = {
  list: () => request<AuthState>("/api/auth"),
  start: () => request<DeviceStart>("/api/auth/opencode/device/start", {
    method: "POST",
    body: JSON.stringify({}),
  }),
  poll: (id: string) =>
    request<DevicePoll>(`/api/auth/opencode/device/poll/${id}`, { method: "POST" }),
  storeKey: (key: string, label: string, integrationId?: string) =>
    request<{ stored: boolean }>("/api/auth/key", {
      method: "POST",
      body: JSON.stringify({ key, label, integrationId }),
    }),
  logout: (integration: string) =>
    request<{ removed: number }>(`/api/auth/${integration}/logout`, { method: "POST" }),
  antigravityStatus: () =>
    request<{ installed: boolean; binary?: string | null; modelCount: number }>(
      "/api/auth/antigravity/status",
    ),
  antigravityLogin: () =>
    request<{ ok: boolean; modelCount: number }>("/api/auth/antigravity/login", {
      method: "POST",
    }),
};

export type GitFile = {
  path: string;
  index: string;
  worktree: string;
  staged: boolean;
  unstaged: boolean;
  untracked: boolean;
  conflict: boolean;
};

export type GitCounts = {
  staged: number;
  unstaged: number;
  untracked: number;
  conflicts: number;
  changed: number;
};

export type GitStatus = {
  path: string;
  name: string;
  branch?: string | null;
  detached: boolean;
  oid?: string | null;
  upstream?: string | null;
  ahead: number;
  behind: number;
  operation?: { kind: string; conflicted: boolean } | null;
  remoteUrl?: string | null;
  github?: string | null;
  files: GitFile[];
  counts: GitCounts;
  lastCommit?: GitCommit | null;
  dirty: boolean;
  state: string;
};

export type GitCommit = {
  id: string;
  short: string;
  subject: string;
  author: string;
  email: string;
  time: number;
  parents: string[];
  body?: string;
};

export type GitBranch = {
  name: string;
  current: boolean;
  remote: boolean;
  upstream?: string | null;
  target?: string | null;
  ahead: number;
  behind: number;
};

export type GitDiff = { path: string; patch: string; staged: boolean; binary: boolean };

export type GithubStatus = {
  available: boolean;
  authenticated: boolean;
  source: string;
  login?: string | null;
  error?: string | null;
};

export type PullRequest = {
  number: number;
  title: string;
  state: string;
  draft: boolean;
  author: string;
  head: string;
  base: string;
  url: string;
  createdAt: string;
  updatedAt: string;
};

export type GithubIssue = {
  number: number;
  title: string;
  state: string;
  author: string;
  labels: string[];
  url: string;
  updatedAt: string;
};

export type GithubRelease = {
  tag: string;
  name: string;
  draft: boolean;
  prerelease: boolean;
  url: string;
  publishedAt?: string | null;
};

const query = (params: Record<string, string | number | boolean | undefined>) => {
  const search = new URLSearchParams();
  for (const [key, value] of Object.entries(params)) {
    if (value !== undefined && value !== "") search.set(key, String(value));
  }
  const value = search.toString();
  return value ? `?${value}` : "";
};

export type GitWorktree = {
  path: string;
  head?: string | null;
  branch?: string | null;
  bare: boolean;
  detached: boolean;
  locked: boolean;
};

export type GitProject = {
  projectId: string;
  name?: string | null;
  path: string;
  branch?: string | null;
  ahead: number;
  behind: number;
  state: string;
  dirty: boolean;
  github?: string | null;
};

export const gitApi = {
  projects: () => request<GitProject[]>("/api/git/projects"),
  worktrees: (path: string) => request<GitWorktree[]>(`/api/git/worktrees${query({ path })}`),
  worktreeAdd: (path: string, branch: string, directory?: string, createBranch = true) =>
    request<{ ok: boolean; directory: string }>("/api/git/worktree", {
      method: "POST",
      body: JSON.stringify({ path, branch, directory, createBranch }),
    }),
  worktreeRemove: (path: string, directory: string, force = false) =>
    request<{ ok: boolean }>("/api/git/worktree/remove", {
      method: "POST",
      body: JSON.stringify({ path, directory, force }),
    }),
  status: (path: string) => request<GitStatus>(`/api/git/status${query({ path })}`),
  discover: (root: string, depth = 4) =>
    request<unknown[]>("/api/git/discover", {
      method: "POST",
      body: JSON.stringify({ root, depth }),
    }),
  log: (path: string, limit = 60) =>
    request<GitCommit[]>(`/api/git/log${query({ path, limit })}`),
  branches: (path: string) => request<GitBranch[]>(`/api/git/branches${query({ path })}`),
  diff: (path: string, staged = false, file?: string) =>
    request<GitDiff>(`/api/git/diff${query({ path, staged, file })}`),
  stage: (path: string, files: string[]) =>
    request<{ ok: boolean }>("/api/git/stage", {
      method: "POST",
      body: JSON.stringify({ path, files }),
    }),
  stageAll: (path: string) =>
    request<{ ok: boolean }>("/api/git/stage-all", {
      method: "POST",
      body: JSON.stringify({ path, files: [] }),
    }),
  unstage: (path: string, files: string[]) =>
    request<{ ok: boolean }>("/api/git/unstage", {
      method: "POST",
      body: JSON.stringify({ path, files }),
    }),
  unstageAll: (path: string) =>
    request<{ ok: boolean }>("/api/git/unstage-all", {
      method: "POST",
      body: JSON.stringify({ path, files: [] }),
    }),
  discard: (path: string, files: string[], untracked: boolean) =>
    request<{ ok: boolean }>("/api/git/discard", {
      method: "POST",
      body: JSON.stringify({ path, files, untracked, confirm: true }),
    }),
  commit: (path: string, message: string, amend = false) =>
    request<{ ok: boolean; branch: string }>("/api/git/commit", {
      method: "POST",
      body: JSON.stringify({ path, message, amend }),
    }),
  aiMessage: (path: string, sessionId?: string, model?: string) =>
    request<{ message: string }>("/api/git/ai-message", {
      method: "POST",
      body: JSON.stringify({ path, sessionId, model }),
    }),
  fetch: (path: string) =>
    request<{ output: string }>("/api/git/fetch", {
      method: "POST",
      body: JSON.stringify({ path, files: [] }),
    }),
  pull: (path: string, mode: "ff-only" | "merge" | "rebase" = "ff-only") =>
    request<{ output: string }>("/api/git/pull", {
      method: "POST",
      body: JSON.stringify({ path, mode }),
    }),
  push: (path: string, branch?: string, forceWithLease = false) =>
    request<{ output: string }>("/api/git/push", {
      method: "POST",
      body: JSON.stringify({ path, branch, forceWithLease, confirm: forceWithLease }),
    }),
  checkout: (path: string, branch: string) =>
    request<{ output: string }>("/api/git/checkout", {
      method: "POST",
      body: JSON.stringify({ path, branch }),
    }),
  branchCreate: (path: string, name: string, start?: string, checkout = true) =>
    request<{ output: string }>("/api/git/branch/create", {
      method: "POST",
      body: JSON.stringify({ path, name, start, checkout }),
    }),
  branchDelete: (path: string, name: string, force = false) =>
    request<{ output: string }>("/api/git/branch/delete", {
      method: "POST",
      body: JSON.stringify({ path, name, force }),
    }),
  merge: (path: string, name: string, noFf = false) =>
    request<{ output: string }>("/api/git/merge", {
      method: "POST",
      body: JSON.stringify({ path, name, noFf }),
    }),
  rebase: (path: string, name: string) =>
    request<{ output: string }>("/api/git/rebase", {
      method: "POST",
      body: JSON.stringify({ path, name }),
    }),
  stash: (path: string, action: string, reference?: string) =>
    request<{ output?: string; stashes?: string[] }>("/api/git/stash", {
      method: "POST",
      body: JSON.stringify({ path, action, reference }),
    }),
  abort: (path: string, kind: string) =>
    request<{ output: string }>("/api/git/abort", {
      method: "POST",
      body: JSON.stringify({ path, kind, files: [] }),
    }),
  tags: (path: string) =>
    request<{ tags: string[] }>("/api/git/tags", {
      method: "POST",
      body: JSON.stringify({ path, action: "list" }),
    }),
  githubStatus: () => request<GithubStatus>("/api/github/status"),
  pulls: (repo: string, state = "open") =>
    request<PullRequest[]>(`/api/github/pulls${query({ repo, state })}`),
  issues: (repo: string, state = "open") =>
    request<GithubIssue[]>(`/api/github/issues${query({ repo, state })}`),
  releases: (repo: string) =>
    request<GithubRelease[]>(`/api/github/releases${query({ repo })}`),
  createPull: (repo: string, title: string, body: string, head: string, base: string) =>
    request<PullRequest>("/api/github/pull", {
      method: "POST",
      body: JSON.stringify({ repo, title, body, head, base }),
    }),
  githubToken: (token: string) =>
    request<{ ok: boolean }>("/api/github/token", {
      method: "POST",
      body: JSON.stringify({ token }),
    }),
  pullAction: (
    repo: string,
    number: number,
    action: "comment" | "review" | "merge",
    body = "",
    event?: string,
    method?: string,
  ) =>
    request<{ ok: boolean }>(`/api/github/pull/${number}/action`, {
      method: "POST",
      body: JSON.stringify({ repo, action, body, event, method }),
    }),
};

export type MissionStatus = "ready" | "running" | "review" | "merged" | "archived" | string;

export type StudioMission = {
  id: string;
  projectId: string;
  sessionId?: string | null;
  title: string;
  status: MissionStatus;
  workspace: string;
  diff?: string | null;
};

export type MissionInfo = {
  mission: StudioMission;
  running: boolean;
};

export type MissionDiff = {
  added: number;
  modified: number;
  deleted: number;
  files: { path: string; status: string; bytes: number }[];
};

export const missionApi = {
  list: (projectId: string) =>
    request<MissionInfo[]>(`/api/mission?projectId=${encodeURIComponent(projectId)}`),
  get: (id: string) => request<MissionInfo>(`/api/mission/${id}`),
  create: (body: { projectId: string; title: string; prompt?: string; sessionId?: string }) =>
    request<{ mission: StudioMission }>("/api/mission", {
      method: "POST",
      body: JSON.stringify(body),
    }),
  run: (id: string, prompt: string, sessionId?: string) =>
    request<{ ok: boolean; status: string }>(`/api/mission/${id}/run`, {
      method: "POST",
      body: JSON.stringify({ prompt, sessionId }),
    }),
  diff: (id: string) => request<MissionDiff>(`/api/mission/${id}/diff`),
  merge: (id: string) =>
    request<{ ok: boolean; written: number; removed: number; backups: number; backup: string }>(
      `/api/mission/${id}/merge`,
      { method: "POST", body: JSON.stringify({ confirm: true }) },
    ),
  archive: (id: string) =>
    request<{ ok: boolean }>(`/api/mission/${id}/archive`, { method: "POST", body: JSON.stringify({}) }),
  delete: (id: string) => request<{ deleted: boolean }>(`/api/mission/${id}`, { method: "DELETE" }),
};

export type McpServerConfig =
  | { type: "local"; command: string[]; enabled?: boolean }
  | { type: "remote"; url: string; oauth?: boolean; enabled?: boolean; headers?: Record<string, string> };

export type McpOAuthStatus = {
  status: "idle" | "pending" | "connected" | "error" | string;
  url?: string | null;
  message?: string | null;
};

export type BuiltinSkillBadge = {
  slug: string;
  displayName: string;
  category: string;
  fileCount: number;
  description: string;
};

export type BuiltinMcpInfo = {
  name: string;
  protocolVersion: string;
  status: string;
  skillCount: number;
  reSkillCount: number;
  uiSkillCount: number;
  hostReaCli?: string | null;
  tools: string[];
  skills: BuiltinSkillBadge[];
};

export const mcpApi = {
  builtin: () => request<BuiltinMcpInfo>("/api/mcp/builtin"),
  servers: async () => {
    const config = await request<{ mcp?: { servers?: Record<string, McpServerConfig> } }>("/api/config");
    return config.mcp?.servers ?? {};
  },
  oauthStart: (server: string) =>
    request<{ started: boolean }>("/api/mcp/oauth/start", {
      method: "POST",
      body: JSON.stringify({ server }),
    }),
  oauthStatus: (server: string) =>
    request<McpOAuthStatus>(`/api/mcp/oauth/status?server=${encodeURIComponent(server)}`),
  oauthDisconnect: (server: string) =>
    request<{ ok: boolean }>("/api/mcp/oauth/disconnect", {
      method: "POST",
      body: JSON.stringify({ server }),
    }),
};

export type LspDiagnostic = {
  path: string;
  range?: {
    start?: { line: number; character: number };
    end?: { line: number; character: number };
  } | null;
  severity?: number | null;
  message?: string | null;
  source?: string | null;
};

export type LspDiagnostics = {
  running: boolean;
  language?: string;
  diagnostics: LspDiagnostic[];
};

export const lspApi = {
  start: (id: string, path?: string) =>
    request<{ language: string; files?: number; started?: boolean; command?: string[] }>(
      `/api/session/${id}/lsp/start`,
      { method: "POST", body: JSON.stringify({ path }) },
    ),
  stop: (id: string) =>
    request<{ stopped: boolean }>(`/api/session/${id}/lsp/stop`, {
      method: "POST",
      body: JSON.stringify({}),
    }),
  diagnostics: (id: string) =>
    request<LspDiagnostics>(`/api/session/${id}/lsp/diagnostics`),
  hover: (id: string, path: string, line: number, character: number) =>
    request<unknown>(`/api/session/${id}/lsp/hover`, {
      method: "POST",
      body: JSON.stringify({ path, line, character }),
    }),
  definition: (id: string, path: string, line: number, character: number) =>
    request<unknown>(`/api/session/${id}/lsp/definition`, {
      method: "POST",
      body: JSON.stringify({ path, line, character }),
    }),
  references: (id: string, path: string, line: number, character: number) =>
    request<unknown>(`/api/session/${id}/lsp/references`, {
      method: "POST",
      body: JSON.stringify({ path, line, character }),
    }),
};

export type PluginInfo = {
  id: string;
  enabled: boolean;
  runtime?: string | null;
  capabilities: string[];
  manifest?: string | null;
};

export const pluginApi = {
  list: () => request<PluginInfo[]>("/api/plugin"),
};

export type ReMode = "clean_room" | "deep";

export type ReTargetStats = {
  functions: number;
  strings: number;
  imports: number;
  exports: number;
  modules: number;
  endpoints: number;
  ipcChannels: number;
  archiveEntries: number;
  tables: number;
  requests: number;
};

export type ReTargetSummary = {
  id: string;
  name: string;
  path: string;
  sha256: string;
  size: number;
  kind: string;
  format: string;
  arch?: string | null;
  bits: number;
  entry?: string | null;
  summary: string;
  languages: string[];
  stats: ReTargetStats;
  mitigations: Record<string, unknown> | null;
  notes: string[];
  openedAt: number;
};

export type ReEngineInfo = {
  id: string;
  name: string;
  category: string;
  available: boolean;
  path?: string | null;
  version?: string | null;
  note: string;
};

export type ReWebStudySummary = {
  id: string;
  url: string;
  title: string;
  framework: string[];
  scriptsCount: number;
  endpointsCount: number;
  screenshotPath?: string | null;
  createdAt: number;
};

export type ReOverview = {
  mode: ReMode;
  workspace: string;
  activeTargetId: string | null;
  targets: ReTargetSummary[];
  engines: ReEngineInfo[];
  evidenceCount: number;
  openUnknowns: number;
  unknownsTotal: number;
  studies: ReWebStudySummary[];
};

export type ReStudyReport = {
  id: string;
  url: string;
  finalUrl: string;
  status: number;
  title: string;
  description?: string | null;
  mode: ReMode;
  frameworks: string[];
  stylesheets: string[];
  scriptUrls: string[];
  endpoints: Record<string, unknown>[];
  routes: Record<string, unknown>[];
  apiOperations: Record<string, unknown>[];
  domHeadings: string[];
  colorsDetected: string[];
  fontsDetected: string[];
  screenshotPath?: string | null;
  screenshotBase64?: string | null;
  expectations: Record<string, unknown>[];
  notes: string[];
  createdAt: number;
};

export type ReUnknown = {
  id: string;
  revision: number;
  question: string;
  severity: "low" | "medium" | "high" | "critical" | string;
  domain: string;
  status: "open" | "investigating" | "blocked" | "contradicted" | "resolved" | string;
  probes: string[];
  evidence_for: string[];
  evidence_against: string[];
  resolution?: string | null;
};

export type ReEvidenceSummary = {
  evidence_id: string;
  operation: string;
  summary: string;
  confidence: string;
  verified: boolean;
  carries_target_content: boolean;
  subject: { kind: string; sha256?: string; name?: string };
  result?: Record<string, unknown>;
};

export const reApi = {
  overview: () => request<ReOverview>("/api/re/overview"),
  setMode: (mode: ReMode) =>
    request<{ mode: ReMode }>("/api/re/mode", {
      method: "POST",
      body: JSON.stringify({ mode }),
    }),
  openTarget: (path: string, sessionId?: string) =>
    request<{ target: ReTargetSummary }>("/api/re/open", {
      method: "POST",
      body: JSON.stringify({ path, sessionId }),
    }),
  selectTarget: (id: string) =>
    request<{ target: ReTargetSummary }>(`/api/re/target/${encodeURIComponent(id)}/select`, {
      method: "POST",
      body: JSON.stringify({}),
    }),
  closeTarget: (id: string) =>
    request<{ closed: boolean }>(`/api/re/target/${encodeURIComponent(id)}`, {
      method: "DELETE",
    }),
  triage: (id: string) => request<Record<string, unknown>>(`/api/re/target/${encodeURIComponent(id)}/triage`),
  functions: (id: string, q = "", offset = 0, limit = 150) =>
    request<{
      total: number;
      functions: {
        entry: string;
        name: string;
        originalName: string;
        renamed: boolean;
        nameSource: string;
        discoveredBy: string;
        size: number;
        blocks: number;
        insns: number;
        calls: number;
        callers: number;
        returns: boolean;
        thunkOf?: string | null;
      }[];
    }>(`/api/re/target/${encodeURIComponent(id)}/functions?q=${encodeURIComponent(q)}&offset=${offset}&limit=${limit}`),
  disasm: (id: string, fn: string) =>
    request<{
      entry: string;
      name: string;
      originalName: string;
      instructions: { address: string; len: number; mnemonic: string; operands: string; text: string; refs: string[] }[];
    }>(`/api/re/target/${encodeURIComponent(id)}/disasm?fn=${encodeURIComponent(fn)}`),
  pseudocode: (id: string, fn: string) =>
    request<{
      entry: string;
      name: string;
      originalName: string;
      comment?: string | null;
      signature: string;
      pseudocode: string;
      calls: string[];
      strings: string[];
      gotos: number;
      asmFallbacks: number;
      structured: boolean;
      summary: string;
      dossier: Record<string, unknown>;
    }>(`/api/re/target/${encodeURIComponent(id)}/pseudocode?fn=${encodeURIComponent(fn)}`),
  xrefs: (id: string, target: string) =>
    request<Record<string, unknown>>(
      `/api/re/target/${encodeURIComponent(id)}/xrefs?target=${encodeURIComponent(target)}`,
    ),
  callPath: (id: string, from: string, to: string) =>
    request<Record<string, unknown>>(
      `/api/re/target/${encodeURIComponent(id)}/call-path?from=${encodeURIComponent(from)}&to=${encodeURIComponent(to)}`,
    ),
  strings: (id: string, q = "", offset = 0, limit = 150) =>
    request<{
      total: number;
      strings: { addr: string; section?: string; encoding?: string; text: string }[];
    }>(`/api/re/target/${encodeURIComponent(id)}/strings?q=${encodeURIComponent(q)}&offset=${offset}&limit=${limit}`),
  binary: (id: string) => request<Record<string, unknown>>(`/api/re/target/${encodeURIComponent(id)}/binary`),
  jsOverview: (id: string) => request<Record<string, unknown>>(`/api/re/target/${encodeURIComponent(id)}/js`),
  jsSource: (id: string, path: string, offset = 0, limit = 300) =>
    request<{
      path: string;
      sourceKind: string;
      startLine: number;
      endLine: number;
      totalLines: number;
      truncated: boolean;
      content: string;
    }>(
      `/api/re/target/${encodeURIComponent(id)}/js/source?path=${encodeURIComponent(path)}&offset=${offset}&limit=${limit}`,
    ),
  jsTrace: (id: string, query: string, seedKind = "any", direction = "both") =>
    request<Record<string, unknown>>(`/api/re/target/${encodeURIComponent(id)}/js/trace`, {
      method: "POST",
      body: JSON.stringify({ seedKind, query, direction }),
    }),
  archiveList: (id: string, q = "", offset = 0, limit = 200) =>
    request<{
      total: number;
      entries: { path: string; kind: string; size: number; compression?: string }[];
    }>(`/api/re/target/${encodeURIComponent(id)}/archive?q=${encodeURIComponent(q)}&offset=${offset}&limit=${limit}`),
  archiveEntry: (id: string, path: string) =>
    request<{ path: string; bytes: number; isText: boolean; content: string }>(
      `/api/re/target/${encodeURIComponent(id)}/archive/entry?path=${encodeURIComponent(path)}`,
    ),
  formatDetail: (id: string) => request<Record<string, unknown>>(`/api/re/target/${encodeURIComponent(id)}/format`),
  sqliteRows: (id: string, table: string, offset = 0, limit = 50) =>
    request<Record<string, unknown>>(
      `/api/re/target/${encodeURIComponent(id)}/sqlite/rows?table=${encodeURIComponent(table)}&offset=${offset}&limit=${limit}`,
    ),
  annotate: (id: string, body: { key: string; name?: string; comment?: string; bookmark?: boolean }) =>
    request<{ annotations: { renames: Record<string, string>; comments: Record<string, string>; bookmarks: string[] } }>(
      `/api/re/target/${encodeURIComponent(id)}/annotate`,
      { method: "POST", body: JSON.stringify(body) },
    ),
  compare: (leftId: string, rightId: string) =>
    request<Record<string, unknown>>("/api/re/compare", {
      method: "POST",
      body: JSON.stringify({ leftId, rightId }),
    }),
  webStudy: (url: string, screenshot = true) =>
    request<{ study: ReStudyReport }>("/api/re/web-study", {
      method: "POST",
      body: JSON.stringify({ url, screenshot }),
    }),
  studies: () => request<{ studies: ReStudyReport[] }>("/api/re/studies"),
  evidence: (q = "") =>
    request<{ evidence: ReEvidenceSummary[] }>(`/api/re/evidence?q=${encodeURIComponent(q)}`),
  unknowns: (status = "all") =>
    request<{ unknowns: ReUnknown[] }>(`/api/re/unknowns?status=${encodeURIComponent(status)}`),
  createUnknown: (body: { question: string; domain: string; severity?: string }) =>
    request<{ unknown: ReUnknown }>("/api/re/unknowns", {
      method: "POST",
      body: JSON.stringify(body),
    }),
  updateUnknown: (
    id: string,
    body: {
      basedOnRevision: number;
      status?: string;
      addEvidenceFor?: string;
      resolution?: string;
    },
  ) =>
    request<{ unknown: ReUnknown }>(`/api/re/unknowns/${encodeURIComponent(id)}`, {
      method: "POST",
      body: JSON.stringify(body),
    }),
  rebuildPlan: (targetId?: string) =>
    request<Record<string, unknown>>(
      `/api/re/rebuild-plan${targetId ? `?targetId=${encodeURIComponent(targetId)}` : ""}`,
    ),
  hostEngine: (id: string, engine: string, args: string[] = []) =>
    request<{ engine: string; exitCode: number | null; truncated: boolean; stdout: string; stderr: string }>(
      `/api/re/target/${encodeURIComponent(id)}/host-engine`,
      { method: "POST", body: JSON.stringify({ engine, args }) },
    ),
};
