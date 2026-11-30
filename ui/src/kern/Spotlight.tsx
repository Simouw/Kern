import { For, Show, createEffect, createMemo, createSignal, onCleanup } from "solid-js";
import { api, type SearchHit, type WorkspaceFileEntry } from "../api";
import { createPresence } from "./effects";
import { Icon } from "./icons";
import { useModalDialog } from "./topLayer";
import { startTour } from "./tour/TourController";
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
  setProjectPickerOpen,
  setSortMode,
  setSpaceId,
  setStickiesOpen,
  spotlightOpen,
  setSpotlightOpen,
  spotlightQuery,
  setSpotlightQuery,
  t,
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
        label: session.title || t("kern.untitledChat"),
        meta: `${session.directory.split(/[\\/]/).filter(Boolean).pop() ?? t("kern.project")} · ${session.model?.modelId ?? t("kern.defaultLabel")}`,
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
            label: hit.session.title || t("kern.untitledChat"),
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
        label: project.name ?? project.worktree.split(/[\\/]/).filter(Boolean).pop() ?? t("kern.project"),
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
          shortcut: t("kern.peek"),
          run: () => openFilePeek(file.path),
        }))
      : [];
    const actions = ([
      { id: "a-new", kind: "action", label: t("kern.newChat"), meta: t("kern.newChatMeta"), icon: "plus", shortcut: "⌘N", run: () => setProjectPickerOpen(true) },
      { id: "a-stickies", kind: "action", label: t("kern.scratchpad"), meta: t("kern.scratchpadMeta"), icon: "sparkles", run: () => setStickiesOpen((v) => !v) },
      { id: "a-dismiss", kind: "action", label: t("kern.dismissAlerts"), meta: t("kern.dismissAlertsMeta"), icon: "check", run: () => void dismissAllNotifications() },
      { id: "a-settings", kind: "action", label: t("kern.settings"), meta: t("kern.openSettingsMeta"), icon: "settings", shortcut: "⌘,", run: () => openSettings("appearance") },
      { id: "a-spaces", kind: "action", label: t("kern.editSpace"), meta: t("kern.editSpaceMeta"), icon: "folder", run: () => openSettings("spaces") },
      { id: "a-providers", kind: "action", label: t("kern.manageProviders"), meta: t("kern.manageProvidersMeta"), icon: "layers", run: () => openSettings("providers") },
      { id: "a-git", kind: "action", label: t("kern.openGit"), meta: t("kern.openGitMeta"), icon: "git-branch", run: () => current() && openGit(current()!.directory) },
      { id: "a-re", kind: "action", label: t("kern.openRe"), meta: t("kern.openReMeta"), icon: "scan-search", run: () => openRe(current()?.directory) },
      { id: "a-studio", kind: "action", label: t("kern.openStudio"), meta: t("kern.openStudioMeta"), icon: "columns", shortcut: "⇧⌘D", run: () => openStudio() },
      { id: "a-sort", kind: "action", label: t("kern.sortProject"), meta: t("kern.sortSidebar"), icon: "folder", run: () => setSortMode("project") },
      { id: "a-sort-date", kind: "action", label: t("kern.sortDate"), meta: t("kern.sortSidebar"), icon: "clock", run: () => setSortMode("date") },
      { id: "a-full", kind: "action", label: t("kern.fullAccess"), meta: t("kern.fullAccessMeta"), icon: "shield", run: () => setFullAccessConfirm(true) },
      { id: "a-onboard", kind: "action", label: t("kern.showOnboarding"), meta: t("kern.showOnboardingMeta"), icon: "sparkles", run: () => void startTour("core") },
    ] as Row[]).filter((row) => match(`${row.label} ${row.meta}`));
    return [...fileRows, ...remoteChats, ...chats, ...projectRows, ...actions];
  });

  const groups = createMemo(() => {
    const list: { title: string; rows: Row[] }[] = [];
    for (const row of rows()) {
      const title =
        row.kind === "file"
          ? t("kern.workspaceFiles")
          : row.kind === "chat"
            ? t("kern.chats")
            : row.kind === "project"
              ? t("kern.projects")
              : t("kern.actions");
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
  const modal = useModalDialog(spotlightOpen, () => setSpotlightOpen(false));

  return (
    <Show when={presence.mounted()}>
      <dialog
        ref={modal.ref}
        class="kern-modal spotlight"
        data-state={presence.phase()}
        aria-label={t("kern.searchSessions")}
        onCancel={modal.onCancel}
        onClose={modal.onClose}
        onPointerDown={modal.onPointerDown}
        onPointerUp={modal.onPointerUp}
      >
        <search class="spotlight-search">
          <Icon name="search" size={17} />
          <label for="spotlight-search-input" class="visually-hidden">
            {t("kern.searchSessions")}
          </label>
          <input
            id="spotlight-search-input"
            ref={input}
            value={spotlightQuery()}
            placeholder={t("kern.searchPlaceholder")}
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
              }
            }}
            spellcheck={false}
            autocomplete="off"
          />
          <kbd class="kbd">esc</kbd>
        </search>
        <div class="spotlight-results">
          <Show when={groups().length > 0} fallback={<p class="spotlight-empty">{t("kern.noResults")}</p>}>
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
          <span>↑↓ {t("kern.navigate")}</span>
          <span>↵ {t("kern.open")}</span>
          <span>{t("kern.escClose")}</span>
          <span style={{ "margin-left": "auto" }}>Kern</span>
        </div>
      </dialog>
    </Show>
  );
}
