import { createSignal, onMount, Show } from "solid-js";
import {
  api,
  loadToken,
  saveToken,
  eventSource,
  Unauthorized,
  type AgentInfo,
  type ModelInfo,
  type PermissionRequest,
  type Project,
  type Session,
  type TimelineItem,
} from "./api";
import { translator, type Lang } from "./i18n";
import Sidebar from "./components/Sidebar";
import Home from "./components/Home";
import SessionView from "./components/SessionView";
import Settings from "./components/Settings";
import TokenGate from "./components/TokenGate";

type View = "home" | "session" | "settings";

const initialParams = new URLSearchParams(window.location.search);
const requestedSession = initialParams.get("session");
const requestedStudio = initialParams.get("studio") === "1";

export default function App() {
  const [lang, setLang] = createSignal<Lang>((localStorage.getItem("rcode.lang") as Lang) || "fr");
  const t = (key: Parameters<ReturnType<typeof translator>>[0]) => translator(lang())(key);

  const [hasToken, setHasToken] = createSignal(Boolean(loadToken()));
  const [ready, setReady] = createSignal(false);
  const [bootError, setBootError] = createSignal("");

  const [view, setView] = createSignal<View>("home");
  const [projects, setProjects] = createSignal<Project[]>([]);
  const [sessions, setSessions] = createSignal<Session[]>([]);
  const [models, setModels] = createSignal<ModelInfo[]>([]);
  const [agents, setAgents] = createSignal<AgentInfo[]>([]);
  const [current, setCurrent] = createSignal<Session | null>(null);
  const [timeline, setTimeline] = createSignal<TimelineItem[]>([]);
  const [busy, setBusy] = createSignal(false);
  const [queued, setQueued] = createSignal(false);
  const [permission, setPermission] = createSignal<PermissionRequest | null>(null);
  const [error, setError] = createSignal("");

  let source: EventSource | undefined;
  let after = 0;
  let refreshTimer: number | undefined;

  onMount(() => {
    if (hasToken()) void boot();
  });

  async function boot() {
    setBootError("");
    try {
      const [projectList, sessionList, modelList, agentList] = await Promise.all([
        api.projects(),
        api.sessions(),
        api.models(),
        api.agents(),
      ]);
      setProjects(projectList);
      setSessions(sessionList);
      setModels(modelList);
      setAgents(agentList);
      setReady(true);
      setHasToken(true);
      if (requestedSession && !current()) {
        const session = sessionList.find((item) => item.id === requestedSession);
        const target = session ?? (await api.session(requestedSession).catch(() => null));
        if (target) await openSession(target);
      }
    } catch (cause) {
      setReady(false);
      if (cause instanceof Unauthorized) {
        setHasToken(false);
        saveToken("");
      } else {
        setBootError(String(cause));
      }
    }
  }

  function unlock(value: string) {
    saveToken(value.trim());
    setHasToken(true);
    void boot();
  }

  async function refreshSessions() {
    try {
      setSessions(await api.sessions());
    } catch (cause) {
      setError(String(cause));
    }
  }

  async function refreshTimeline(id: string) {
    try {
      setTimeline(await api.timeline(id));
    } catch (cause) {
      setError(String(cause));
    }
  }

  function scheduleTimelineRefresh(id: string) {
    window.clearTimeout(refreshTimer);
    refreshTimer = window.setTimeout(() => void refreshTimeline(id), 140);
  }

  function connect(id: string) {
    source?.close();
    after = 0;
    source = eventSource(id, after, (event) => {
      if (typeof event.seq === "number") after = event.seq;
      switch (event.type) {
        case "permission.asked":
          setPermission({
            id: event.properties.id,
            sessionID: event.properties.sessionID,
            permission: event.properties.permission,
            pattern: event.properties.pattern,
            title: event.properties.title,
          });
          setBusy(true);
          break;
        case "session.status":
          if (event.properties.status === "busy") setBusy(true);
          break;
        case "session.idle":
          setBusy(false);
          setQueued(false);
          setPermission(null);
          scheduleTimelineRefresh(id);
          void refreshSessions();
          void api
            .session(id)
            .then((session) => setCurrent(session))
            .catch(() => undefined);
          break;
        case "session.error":
          setError(event.properties.message ?? "session error");
          setBusy(false);
          break;
        case "session.updated":
          setCurrent((value) => (value && value.id === id ? event.properties.session : value));
          break;
        case "message.created":
        case "part.created":
        case "part.updated":
        case "message.updated":
          scheduleTimelineRefresh(id);
          break;
        default:
          break;
      }
    });
  }

  async function openSession(session: Session) {
    setError("");
    setBusy(false);
    setQueued(false);
    setPermission(null);
    setCurrent(session);
    setView("session");
    setTimeline([]);
    await refreshTimeline(session.id);
    connect(session.id);
  }

  async function newSession(project?: Project) {
    try {
      const model =
        models().find(
          (item) => item.providerID === "opencode-go" && item.modelID === "deepseek-v4.1-flash",
        ) ??
        models().find((item) => item.providerID === "opencode-go") ??
        models()[0];
      const created = await api.createSession({
        projectId: project?.id ?? projects()[0]?.id,
        model: model ? `${model.providerID}/${model.modelID}` : undefined,
        agent: agents().find((agent) => agent.mode === "primary")?.name ?? "build",
      });
      await refreshSessions();
      await openSession(created);
    } catch (cause) {
      setError(String(cause));
    }
  }

  async function openProject(directory: string) {
    try {
      const project = await api.createProject(directory);
      setProjects((list) => [project, ...list.filter((item) => item.id !== project.id)]);
      await newSession(project);
    } catch (cause) {
      setError(String(cause));
    }
  }

  async function send(text: string, model: string | undefined, agent: string | undefined) {
    const session = current();
    if (!session || !text.trim()) return;
    setError("");
    setBusy(true);
    try {
      const result = await api.send(session.id, {
        parts: [{ type: "text", text }],
        model,
        agent,
      });
      setQueued(Boolean(result.queued));
      scheduleTimelineRefresh(session.id);
    } catch (cause) {
      setBusy(false);
      setError(String(cause));
    }
  }

  async function removeSession() {
    const session = current();
    if (!session) return;
    try {
      await api.deleteSession(session.id);
      source?.close();
      setCurrent(null);
      setView("home");
      await refreshSessions();
    } catch (cause) {
      setError(String(cause));
    }
  }

  async function stop() {
    const session = current();
    if (!session) return;
    try {
      await api.interrupt(session.id);
    } catch (cause) {
      setError(String(cause));
    }
  }

  async function reply(allow: boolean) {
    const request = permission();
    const session = current();
    if (!request || !session) return;
    setPermission(null);
    try {
      await api.reply(session.id, request.id, allow ? "allow" : "deny");
    } catch (cause) {
      setError(String(cause));
    }
  }

  async function adopt() {
    const session = current();
    if (!session) return;
    try {
      const updated = await api.adopt(session.id);
      setCurrent(updated);
      await refreshSessions();
    } catch (cause) {
      setError(String(cause));
    }
  }

  function changeLanguage(next: Lang) {
    setLang(next);
    localStorage.setItem("rcode.lang", next);
    document.documentElement.lang = next;
  }

  return (
    <Show
      when={hasToken()}
      fallback={<TokenGate t={t} error={bootError()} onUnlock={unlock} />}
    >
      <Show
        when={ready()}
        fallback={
          <div class="boot">
            <div class="mark" aria-hidden="true">
              <span /><span /><span /><span /><span /><span />
            </div>
            <p class="micro">{bootError() || "CONNEXION AU SERVEUR LOCAL"}</p>
            <Show when={bootError()}>
              <button class="btn ghost" onClick={() => void boot()}>
                Réessayer
              </button>
            </Show>
          </div>
        }
      >
        <div class="app">
          <Sidebar
            t={t}
            projects={projects()}
            sessions={sessions()}
            currentId={current()?.id}
            view={view()}
            onHome={() => {
              setView("home");
              source?.close();
            }}
            onNew={() => void newSession()}
            onSettings={() => setView("settings")}
            onSelect={(session) => void openSession(session)}
          />
          <main class="main">
            <Show when={error()}>
              <div class="error-banner" role="alert">
                <span class="micro">{t("error.title")}</span>
                <p>{error()}</p>
                <button class="btn ghost small" onClick={() => setError("")}>
                  {t("error.dismiss")}
                </button>
              </div>
            </Show>
            <Show when={view() === "home"}>
              <Home
                t={t}
                sessions={sessions()}
                projects={projects()}
                onOpen={(session) => void openSession(session)}
                onNew={() => void newSession()}
                onOpenProject={(directory) => void openProject(directory)}
              />
            </Show>
            <Show when={view() === "session"}>
              <Show when={current()} fallback={<div class="empty-pane">—</div>}>
                {(session) => (
                  <SessionView
                    t={t}
                    session={session()}
                    timeline={timeline()}
                    busy={busy()}
                    queued={queued()}
                    permission={permission()}
                    models={models()}
                    agents={agents()}
                    onSend={send}
                    onStop={() => void stop()}
                    onReply={(allow) => void reply(allow)}
                    onAdopt={() => void adopt()}
                    onDelete={() => void removeSession()}
                    initialStudio={requestedStudio}
                  />
                )}
              </Show>
            </Show>
            <Show when={view() === "settings"}>
              <Settings t={t} lang={lang()} onLanguage={changeLanguage} onToken={unlock} />
            </Show>
          </main>
        </div>
      </Show>
    </Show>
  );
}
