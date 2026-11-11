import { createSignal, For, Show } from "solid-js";
import type { Project, Session } from "../api";
import type { T } from "../i18n";

type Props = {
  t: T;
  sessions: Session[];
  projects: Project[];
  onOpen: (session: Session) => void;
  onNew: () => void;
  onOpenProject: (directory: string) => void;
};

export default function Home(props: Props) {
  const [directory, setDirectory] = createSignal("");

  return (
    <div class="home">
      <header class="home-head">
        <p class="micro">R-CODE · {new Date().getFullYear()}</p>
        <h1 class="display">{props.t("home.title")}</h1>
        <p class="lede">{props.t("home.sub")}</p>
      </header>

      <section class="home-actions">
        <button class="btn primary" onClick={props.onNew}>
          {props.t("nav.newChat")}
        </button>
        <form
          class="open-folder"
          onSubmit={(event) => {
            event.preventDefault();
            if (directory().trim()) props.onOpenProject(directory().trim());
          }}
        >
          <label class="micro" for="folder">
            {props.t("home.openProject")}
          </label>
          <div class="row">
            <input
              id="folder"
              class="input"
              placeholder="/home/you/code/project"
              value={directory()}
              onInput={(event) => setDirectory(event.currentTarget.value)}
              spellcheck={false}
            />
            <button class="btn ghost" type="submit">
              {props.t("home.open")}
            </button>
          </div>
        </form>
      </section>

      <section class="home-recent">
        <div class="section-head">
          <p class="micro">{props.t("home.recent")}</p>
          <span class="micro faint">{props.sessions.length.toString().padStart(2, "0")}</span>
        </div>
        <Show
          when={props.sessions.length > 0}
          fallback={<p class="empty-note">{props.t("home.empty")}</p>}
        >
          <div class="recent-grid">
            <For each={props.sessions.slice(0, 8)}>
              {(session) => (
                <button class="recent-card" onClick={() => props.onOpen(session)}>
                  <span class="micro faint">
                    {session.model
                      ? `${session.model.providerId}/${session.model.modelId}`
                      : "—"}
                  </span>
                  <span class="recent-title">{session.title || props.t("session.untitled")}</span>
                  <span class="recent-path">{session.directory}</span>
                  <span class="micro faint">
                    {(session.tokens.input + session.tokens.output).toLocaleString()} tokens
                  </span>
                </button>
              )}
            </For>
          </div>
        </Show>
      </section>

      <Show when={props.projects.length > 0}>
        <section class="home-projects">
          <p class="micro">{props.t("nav.projects")}</p>
          <div class="project-chips">
            <For each={props.projects.slice(0, 8)}>
              {(project) => (
                <button class="chip" title={project.worktree} onClick={() => props.onOpenProject(project.worktree)}>
                  {project.name ?? project.worktree.split("/").pop()}
                </button>
              )}
            </For>
          </div>
        </section>
      </Show>
    </div>
  );
}
