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

export type Project = {
  id: string;
  worktree: string;
  name?: string | null;
  vcs?: string | null;
  timeUpdated: number;
  timeActive: number;
};

export type Part = {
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
  path?: string;
};

export type Message = {
  id: string;
  sessionId: string;
  role: "user" | "assistant" | "system";
  seq: number;
  timeCreated: number;
  model?: string | null;
  agent?: string | null;
};

export type TimelineItem = { message: Message; parts: Part[] };

export type ModelInfo = {
  providerID: string;
  modelID: string;
  name: string;
  reasoning: boolean;
  toolCall: boolean;
  context: number;
  output: number;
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

const TOKEN_KEY = "rcode.token";

export function loadToken(): string {
  const url = new URL(window.location.href);
  const fromUrl = url.searchParams.get("token");
  if (fromUrl) {
    localStorage.setItem(TOKEN_KEY, fromUrl);
    url.searchParams.delete("token");
    window.history.replaceState({}, "", url.toString());
    return fromUrl;
  }
  return localStorage.getItem(TOKEN_KEY) ?? "";
}

export function saveToken(token: string) {
  if (token) localStorage.setItem(TOKEN_KEY, token);
  else localStorage.removeItem(TOKEN_KEY);
}

export function token(): string {
  return localStorage.getItem(TOKEN_KEY) ?? "";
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

export const api = {
  health: () => request<{ status: string; version: string }>("/health"),
  projects: () => request<Project[]>("/api/project"),
  createProject: (directory: string) =>
    request<Project>("/api/project", { method: "POST", body: JSON.stringify({ directory }) }),
  sessions: (projectId?: string) =>
    request<Session[]>(
      `/api/session${projectId ? `?projectID=${encodeURIComponent(projectId)}` : ""}`,
    ),
  session: (id: string) => request<Session>(`/api/session/${id}`),
  createSession: (body: { projectId?: string; directory?: string; title?: string; model?: string; agent?: string }) =>
    request<Session>("/api/session", { method: "POST", body: JSON.stringify(body) }),
  deleteSession: (id: string) => request<{ deleted: boolean }>(`/api/session/${id}`, { method: "DELETE" }),
  adopt: (id: string) => request<Session>(`/api/session/${id}/adopt`, { method: "POST" }),
  timeline: (id: string) => request<TimelineItem[]>(`/api/session/${id}/message`),
  send: (id: string, body: { parts: { type: string; text: string }[]; model?: string; agent?: string }) =>
    request<{ accepted: boolean }>(`/api/session/${id}/message`, {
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
  models: () => request<ModelInfo[]>("/api/model"),
  providers: () => request<Record<string, { id: string; name: string; models: Record<string, unknown> }>>("/api/provider"),
  config: () => request<Record<string, unknown>>("/api/config"),
  usage: () =>
    request<{
      connected: boolean;
      org?: { id?: string; name?: string };
      go?: { rolling: Meter; weekly: Meter; monthly: Meter };
      budgets?: unknown[];
    }>("/api/usage"),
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
