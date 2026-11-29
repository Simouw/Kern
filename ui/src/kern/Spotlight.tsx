import { For, Show, createEffect, createMemo, createSignal, onCleanup } from "solid-js";
import { api, type SearchHit, type WorkspaceFileEntry } from "../api";
import { createPresence } from "./effects";
import { Icon } from "./icons";
import {
  activeProject,
  current,
  dismissAllNotifications,
  openFilePeek,
  openGit,
  openRe,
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
  setStickiesOpen,
  spotlightOpen,
  setSpotlightOpen,
  spotlightQuery,
  setSpotlightQuery,
} from "./store";

type Row = {
  id: string;
  kind: "chat" | "file" | "project" | "action";
  label: string;
  meta: string;
  icon: string;
  shortcut?: string;
  run: () => void;
};

export default function Spotlight() {
  const [active, setActive] = createSignal(0);
  const [remote, setRemote] = createSignal<SearchHit[]>([]);
  const [files, setFiles] = createSignal<WorkspaceFileEntry[]>([]);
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

  createEffect(() => {
    const query = spotlightQuery().trim();
    const session = current();
    const project = activeProject();
    if (!spotlightOpen() || (!session && !project) || query.length < 1) {
      setFiles([]);
      return;
    }
    const timer = window.setTimeout(() => {
      void api
        .workspaceFiles({
          sessionId: session?.id,
          directory: session?.directory ?? project?.worktree,
          q: query,
          limit: 8,
        })
        .then((res) => setFiles(res.files ?? []))
        .catch(() => setFiles([]));
    }, 110);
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
    const fileRows: Row[] = query
      ? files().map((file) => ({
          id: `file-${file.path}`,
          kind: "file" as const,
          label: file.name,
          meta: file.path,
          icon: "code",
          shortcut: "Peek",
          run: () => openFilePeek(file.path),
        }))
      : [];
    const actions = ([
      { id: "a-new", kind: "action", label: "New chat", meta: "Start a task in this Space", icon: "plus", shortcut: "⌘N", run: () => setProjectPickerOpen(true) },
      { id: "a-stickies", kind: "action", label: "Open Space scratchpad", meta: "Quick notes & prompts", icon: "sparkles", run: () => setStickiesOpen((v) => !v) },
      { id: "a-dismiss", kind: "action", label: "Dismiss all non-blocking alerts", meta: "Quick triage inbox", icon: "check", run: () => void dismissAllNotifications() },
      { id: "a-settings", kind: "action", label: "Open Settings", meta: "Appearance, Spaces, providers", icon: "settings", shortcut: "⌘,", run: () => openSettings("appearance") },
      { id: "a-spaces", kind: "action", label: "Edit Space instructions & defaults", meta: "Per-project prompt & model", icon: "folder", run: () => openSettings("spaces") },
      { id: "a-providers", kind: "action", label: "Manage providers", meta: "Providers & keys", icon: "layers", run: () => openSettings("providers") },
      { id: "a-git", kind: "action", label: "Open Git", meta: "Current workspace", icon: "git-branch", run: () => current() && openGit(current()!.directory) },
      { id: "a-re", kind: "action", label: "Open Reverse Engineering", meta: "Craft + REA binary, ASAR & Clean-Room Web analyzer", icon: "scan-search", run: () => openRe(current()?.directory) },
      { id: "a-studio", kind: "action", label: "Open Studio", meta: "Live preview", icon: "columns", shortcut: "⇧⌘D", run: () => openStudio() },
      { id: "a-sort", kind: "action", label: "Sort by project", meta: "Sidebar", icon: "folder", run: () => setSortMode("project") },
      { id: "a-sort-date", kind: "action", label: "Sort by date", meta: "Sidebar", icon: "clock", run: () => setSortMode("date") },
      { id: "a-full", kind: "action", label: "Full Access", meta: "Permissions", icon: "shield", run: () => setFullAccessConfirm(true) },
      { id: "a-onboard", kind: "action", label: "Show onboarding", meta: "Guided setup", icon: "sparkles", run: () => setOnboarding(true) },
    ] as Row[]).filter((row) => match(`${row.label} ${row.meta}`));
    return [...fileRows, ...remoteChats, ...chats, ...projectRows, ...actions];
  });

  const groups = createMemo(() => {
    const list: { title: string; rows: Row[] }[] = [];
    for (const row of rows()) {
      const title =
        row.kind === "file"
          ? "Workspace files"
          : row.kind === "chat"
            ? "Chats"
            : row.kind === "project"
              ? "Projects"
              : "Actions";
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

  const presence = createPresence(spotlightOpen, 170);

  return (
    <Show when={presence.mounted()}>
      <div class="scrim" data-state={presence.phase()} onClick={() => setSpotlightOpen(false)} />
      <div class="spotlight" data-state={presence.phase()} role="dialog" aria-modal="true" aria-label="Search">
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
                          <Show when={row.shortcut || row.kind === "chat"}>
                            <kbd class="kbd">{row.shortcut ?? "↵"}</kbd>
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
