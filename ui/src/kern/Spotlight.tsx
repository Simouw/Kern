import { For, Show, createEffect, createMemo, createSignal, onCleanup } from "solid-js";
import { api, type SearchHit, type Session } from "../api";
import { Icon } from "./icons";
import {
  current,
  openGit,
  openSession,
  openSettings,
  openStudio,
  projects,
  sessions,
  setFullAccessConfirm,
  setOnboarding,
  setProjectPickerOpen,
  setSortMode,
  setSpaceId,
  spotlightOpen,
  setSpotlightOpen,
  spotlightQuery,
  setSpotlightQuery,
} from "./store";

type Row = {
  id: string;
  kind: "chat" | "action" | "project";
  label: string;
  meta: string;
  icon: string;
  run: () => void;
};

export default function Spotlight() {
  const [active, setActive] = createSignal(0);
  const [remote, setRemote] = createSignal<SearchHit[]>([]);
  let input: HTMLInputElement | undefined;

  createEffect(() => {
    if (spotlightOpen()) {
      setActive(0);
      queueMicrotask(() => input?.focus());
    }
  });

  createEffect(() => {
    const query = spotlightQuery().trim();
    if (!spotlightOpen() || query.length < 2) {
      setRemote([]);
      return;
    }
    const timer = window.setTimeout(() => {
      void api
        .search(query, 12)
        .then((hits) => setRemote(hits))
        .catch(() => setRemote([]));
    }, 180);
    onCleanup(() => window.clearTimeout(timer));
  });

  const rows = createMemo<Row[]>(() => {
    const query = spotlightQuery().trim().toLowerCase();
    const match = (value: string) => !query || value.toLowerCase().includes(query);
    const chats: Row[] = sessions()
      .filter((session) => match(`${session.title ?? ""} ${session.directory} ${session.model?.modelId ?? ""}`))
      .sort((a, b) => b.timeUpdated - a.timeUpdated)
      .slice(0, query ? 12 : 6)
      .map((session) => ({
        id: `chat-${session.id}`,
        kind: "chat",
        label: session.title || "Untitled chat",
        meta: `${session.directory.split(/[\\/]/).filter(Boolean).pop() ?? "Project"} · ${session.model?.modelId ?? "default"}`,
        icon: "message-square",
        run: () => void openSession(session),
      }));
    const localIds = new Set(chats.map((row) => row.id.replace("chat-", "")));
    const remoteChats: Row[] = query
      ? remote()
          .filter((hit) => !localIds.has(hit.session.id))
          .map((hit) => ({
            id: `remote-${hit.session.id}`,
            kind: "chat" as const,
            label: hit.session.title || "Untitled chat",
            meta: hit.snippet.replace(/\s+/g, " ").slice(0, 120),
            icon: "search",
            run: () => void openSession(hit.session),
          }))
      : [];
    const projectRows: Row[] = projects()
      .filter((project) => match(`${project.name ?? ""} ${project.worktree}`))
      .slice(0, query ? 8 : 4)
      .map((project) => ({
        id: `project-${project.id}`,
        kind: "project",
        label: project.name ?? project.worktree.split(/[\\/]/).filter(Boolean).pop() ?? "Project",
        meta: project.worktree,
        icon: "folder",
        run: () => {
          setSpaceId(project.id);
          const first = sessions()
            .filter((session) => session.projectId === project.id)
            .sort((a, b) => b.timeUpdated - a.timeUpdated)[0];
          if (first) void openSession(first);
        },
      }));
    const actions = ([
      { id: "a-new", kind: "action", label: "New chat", meta: "⌘N", icon: "plus", run: () => setProjectPickerOpen(true) },
      { id: "a-settings", kind: "action", label: "Open Settings", meta: "⌘,", icon: "settings", run: () => openSettings("general") },
      { id: "a-providers", kind: "action", label: "Manage providers", meta: "Providers", icon: "layers", run: () => openSettings("providers") },
      { id: "a-git", kind: "action", label: "Open Git", meta: "Current workspace", icon: "git-branch", run: () => current() && openGit(current()!.directory) },
      { id: "a-studio", kind: "action", label: "Open Studio", meta: "Live preview", icon: "columns", run: () => openStudio() },
      { id: "a-sort", kind: "action", label: "Sort by project", meta: "Sidebar", icon: "folder", run: () => setSortMode("project") },
      { id: "a-sort-date", kind: "action", label: "Sort by date", meta: "Sidebar", icon: "clock", run: () => setSortMode("date") },
      { id: "a-full", kind: "action", label: "Full Access", meta: "Permissions", icon: "shield", run: () => setFullAccessConfirm(true) },
      { id: "a-onboard", kind: "action", label: "Show onboarding", meta: "Guided setup", icon: "sparkles", run: () => setOnboarding(true) },
    ] as Row[]).filter((row) => match(`${row.label} ${row.meta}`));
    return [...remoteChats, ...chats, ...projectRows, ...actions];
  });

  const groups = createMemo(() => {
    const list: { title: string; rows: Row[] }[] = [];
    for (const row of rows()) {
      const title = row.kind === "chat" ? "Chats" : row.kind === "project" ? "Projects" : "Actions";
      const group = list.find((item) => item.title === title);
      if (group) group.rows.push(row);
      else list.push({ title, rows: [row] });
    }
    return list;
  });

  function choose(row: Row | undefined) {
    if (!row) return;
    setSpotlightOpen(false);
    setSpotlightQuery("");
    queueMicrotask(row.run);
  }

  function move(delta: number) {
    const length = rows().length;
    if (!length) return;
    setActive((value) => (value + delta + length) % length);
  }

  return (
    <Show when={spotlightOpen()}>
      <div class="scrim" onClick={() => setSpotlightOpen(false)} />
      <div class="spotlight" role="dialog" aria-modal="true" aria-label="Search">
        <div class="spotlight-search">
          <Icon name="search" size={17} />
          <input
            ref={input}
            value={spotlightQuery()}
            placeholder="Search chats, projects, actions…"
            onInput={(event) => {
              setSpotlightQuery(event.currentTarget.value);
              setActive(0);
            }}
            onKeyDown={(event) => {
              if (event.key === "ArrowDown") {
                event.preventDefault();
                move(1);
              } else if (event.key === "ArrowUp") {
                event.preventDefault();
                move(-1);
              } else if (event.key === "Enter") {
                event.preventDefault();
                choose(rows()[active()]);
              } else if (event.key === "Escape") {
                event.preventDefault();
                setSpotlightOpen(false);
              }
            }}
            spellcheck={false}
            autocomplete="off"
          />
          <kbd class="kbd">esc</kbd>
        </div>
        <div class="spotlight-results">
          <Show when={groups().length > 0} fallback={<p class="spotlight-empty">No results.</p>}>
            <For each={groups()}>
              {(group) => (
                <div class="spotlight-group">
                  <div class="spotlight-section">{group.title}</div>
                  <For each={group.rows}>
                    {(row) => {
                      const index = () => rows().findIndex((item) => item.id === row.id);
                      return (
                        <button
                          class="spotlight-row"
                          classList={{ active: index() === active() }}
                          onMouseEnter={() => setActive(index())}
                          onClick={() => choose(row)}
                        >
                          <Icon name={row.icon} size={15} />
                          <span class="spotlight-row-copy">
                            <span class="spotlight-row-title">{row.label}</span>
                            <span class="spotlight-row-meta">{row.meta}</span>
                          </span>
                          <Show when={row.kind === "chat"}>
                            <kbd class="kbd">↵</kbd>
                          </Show>
                        </button>
                      );
                    }}
                  </For>
                </div>
              )}
            </For>
          </Show>
        </div>
        <div class="spotlight-foot">
          <span>↑↓ navigate</span>
          <span>↵ open</span>
          <span>esc close</span>
          <span style={{ "margin-left": "auto" }}>Kern</span>
        </div>
      </div>
    </Show>
  );
}
