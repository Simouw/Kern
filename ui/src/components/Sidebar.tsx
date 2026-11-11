import { For, Show } from "solid-js";
import type { Project, Session } from "../api";
import type { T } from "../i18n";

type Props = {
  t: T;
  projects: Project[];
  sessions: Session[];
  currentId?: string;
  view: "home" | "session" | "settings";
  onHome: () => void;
  onNew: () => void;
  onSettings: () => void;
  onSelect: (session: Session) => void;
};

function name(path: string) {
  const parts = path.split("/").filter(Boolean);
  return parts[parts.length - 1] ?? path;
}

export default function Sidebar(props: Props) {
  return (
    <aside class="sidebar">
      <button class="brand" onClick={props.onHome} title="R-Code">
        <span class="mark small" aria-hidden="true">
          <span /><span /><span /><span /><span /><span />
        </span>
        <span class="brand-word">R-Code</span>
      </button>

      <p class="micro side-tagline">{props.t("app.tagline")}</p>

      <button class="primary-action" onClick={props.onNew}>
        <span aria-hidden="true">＋</span>
        {props.t("nav.newChat")}
      </button>

      <div class="side-scroll">
        <Show when={props.projects.length > 0}>
          <div class="side-section">
            <p class="micro">{props.t("nav.projects")}</p>
            <For each={props.projects.slice(0, 6)}>
              {(project) => (
                <div class="project-row" title={project.worktree}>
                  <span class="dot" />
                  <span class="project-name">{project.name ?? name(project.worktree)}</span>
                  <span class="micro faint">{project.vcs ?? "dir"}</span>
                </div>
              )}
            </For>
          </div>
        </Show>

        <div class="side-section">
          <p class="micro">{props.t("nav.sessions")}</p>
          <Show
            when={props.sessions.length > 0}
            fallback={<p class="side-empty">{props.t("home.empty")}</p>}
          >
            <For each={props.sessions.slice(0, 24)}>
              {(session) => (
                <button
                  class="session-row"
                  classList={{ active: session.id === props.currentId }}
                  onClick={() => props.onSelect(session)}
                >
                  <span class="session-title">
                    {session.title || props.t("session.untitled")}
                  </span>
                  <span class="micro faint">
                    {new Date(session.timeUpdated).toLocaleDateString(undefined, {
                      day: "2-digit",
                      month: "short",
                    })}
                  </span>
                </button>
              )}
            </For>
          </Show>
        </div>
      </div>

      <button
        class="side-footer"
        classList={{ active: props.view === "settings" }}
        onClick={props.onSettings}
      >
        <span aria-hidden="true">⌘</span>
        {props.t("nav.settings")}
      </button>
    </aside>
  );
}
