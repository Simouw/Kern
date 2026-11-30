import { For, Show, createSignal } from "solid-js";
import type { Project, Session } from "../api";
import { dateGroup, relativeTime } from "../lib";
import { createPresence } from "./effects";
import { Icon } from "./icons";
import { StateGlyph, StatusAvatar } from "./StatusAvatar";
import {
  activeProject,
  current,
  favorites,
  lang,
  openSession,
  openSettings,
  projectColor,
  projectSessions,
  projects,
  sessions,
  setProjectPickerOpen,
  setSortMode,
  setSpaceId,
  sortMode,
  spaceId,
  t,
} from "./store";

export function projectName(project: Project) {
  return project.name ?? project.worktree.split(/[\\/]/).filter(Boolean).pop() ?? t("kern.project");
}

export function projectGlyph(project: Project) {
  return projectName(project).slice(0, 1).toUpperCase();
}

export function ChatRow(props: { session: Session; showPin?: boolean }) {
  const favorite = () => favorites().includes(props.session.id);
  return (
    <button
      class="chat-row"
      classList={{ active: current()?.id === props.session.id, pinned: favorite() }}
      data-chat={props.session.id}
      data-ctx-thread={props.session.id}
      title={props.session.title ?? props.session.directory}
      onClick={() => void openSession(props.session)}
    >
      <StatusAvatar session={props.session} size={30} />
      <span class="chat-row-title">{props.session.title || t("kern.untitledChat")}</span>
      <StateGlyph session={props.session} />
      <Show when={props.session.parentId}>
        <span class="chat-row-sub" title={t("kern.subagentSession")}>sub</span>
      </Show>
      <Show when={props.showPin && favorite()}>
        <span class="chat-row-pin" title={t("kern.pinned")}>
          <Icon name="pin" size={11} />
        </span>
      </Show>
      <span class="chat-row-time">{relativeTime(props.session.timeUpdated, lang())}</span>
    </button>
  );
}

function DateGroups() {
  const project = () => activeProject();
  const projectChats = () => (project() ? projectSessions(project()!.id) : []);
  const pinned = () => projectChats().filter((session) => favorites().includes(session.id));
  const rest = () => projectChats().filter((session) => !favorites().includes(session.id));
  const groups = () => {
    const map = new Map<string, Session[]>();
    for (const session of rest()) {
      const key = dateGroup(session.timeUpdated, lang());
      map.set(key, [...(map.get(key) ?? []), session]);
    }
    return [...map.entries()].map(([title, chats]) => ({ title, chats }));
  };
  return (
    <>
      <Show when={pinned().length > 0}>
        <section class="sidebar-section">
          <div class="sidebar-label"><span>{t("kern.pinned")}</span></div>
          <For each={pinned()}>{(session) => <ChatRow session={session} />}</For>
        </section>
      </Show>
      <For each={groups()}>
        {(group) => (
          <section class="sidebar-section">
            <div class="sidebar-label"><span>{group.title}</span></div>
            <For each={group.chats}>{(session) => <ChatRow session={session} />}</For>
          </section>
        )}
      </For>
    </>
  );
}

export function ProjectGroups() {
  const groups = () =>
    projects()
      .map((project) => ({
        project,
        chats: projectSessions(project.id).sort(
          (a, b) => Number(favorites().includes(b.id)) - Number(favorites().includes(a.id)),
        ),
      }))
      .filter((entry) => entry.chats.length > 0);

  return (
    <For each={groups()}>
      {(group) => (
        <section class="sidebar-section project-group">
          <div class="sidebar-project-head" classList={{ active: group.project.id === spaceId() }}>
            <span class="space-glyph" style={{ color: projectColor(group.project.id) }}>
              {projectGlyph(group.project)}
            </span>
            <span class="sidebar-project-name">{projectName(group.project)}</span>
            <span class="sidebar-project-count">{group.chats.length}</span>
          </div>
          <For each={group.chats}>{(session) => <ChatRow session={session} showPin />}</For>
        </section>
      )}
    </For>
  );
}

export function ChatGroups() {
  return (
    <Show when={sortMode() === "date"} fallback={<ProjectGroups />}>
      <DateGroups />
    </Show>
  );
}

export function SortSwitch() {
  return (
    <div class="sort-switch" role="tablist" aria-label={t("kern.sortChats")}>
      <button
        classList={{ active: sortMode() === "date" }}
        role="tab"
        aria-selected={sortMode() === "date"}
        onClick={() => setSortMode("date")}
      >
        <Icon name="clock" size={12} />
        <span>{t("kern.date")}</span>
      </button>
      <button
        classList={{ active: sortMode() === "project" }}
        role="tab"
        aria-selected={sortMode() === "project"}
        onClick={() => setSortMode("project")}
      >
        <Icon name="folder" size={12} />
        <span>{t("kern.project")}</span>
      </button>
    </div>
  );
}

export default function Sidebar() {
  const [spaceMenu, setSpaceMenu] = createSignal(false);

  const selectProject = (project: Project) => {
    setSpaceId(project.id);
    setSpaceMenu(false);
    const first = projectSessions(project.id)[0];
    if (first) void openSession(first);
  };

  const spacePresence = createPresence(spaceMenu, 150);

  return (
    <aside class="sidebar" aria-label={t("kern.sidebar")}>
      <button
        class="space-switcher"
        onClick={() => setSpaceMenu((value) => !value)}
        aria-haspopup="menu"
        aria-expanded={spaceMenu()}
      >
        <span class="space-glyph" style={{ color: activeProject() ? projectColor(activeProject()!.id) : undefined }}>
          {activeProject() ? projectGlyph(activeProject()!) : "K"}
        </span>
        <span class="space-switcher-copy">
          <span class="space-switcher-name">
            {activeProject() ? projectName(activeProject()!) : t("kern.selectProject")}
          </span>
          <span class="space-switcher-meta">{activeProject()?.worktree ?? t("kern.localWorkspace")}</span>
        </span>
        <Icon name="chevron-down" size={14} />
      </button>

      <button
        class="sidebar-search"
        onClick={() => window.dispatchEvent(new Event("kern:spotlight"))}
        aria-label={t("kern.searchSessions")}
      >
        <Icon name="search" size={15} />
        <span>{t("kern.searchSessions")}</span>
        <kbd class="kbd">⌘K</kbd>
      </button>

      <div class="sidebar-sort">
        <span class="sidebar-sort-label">{t("kern.sort")}</span>
        <SortSwitch />
      </div>

      <div class="sidebar-scroll">
        <Show when={projects().length} fallback={<div class="sidebar-empty">{t("kern.noProjects")}</div>}>
          <Show
            when={sortMode() === "date" ? projectSessions(spaceId()).length : sessions().length}
            fallback={<div class="sidebar-empty">{t("kern.noChats")}</div>}
          >
            <ChatGroups />
          </Show>
        </Show>
      </div>

      <div class="sidebar-footer">
        <span class="connection">
          <span class="connection-check"><Icon name="circle-check" size={12} /></span>
          {t("kern.localConnected")}
        </span>
      </div>

      <Show when={spacePresence.mounted()}>
        <div class="menu-scrim" data-state={spacePresence.phase()} onClick={() => setSpaceMenu(false)} />
        <div class="menu-popover space-menu" data-state={spacePresence.phase()} role="menu" aria-label={t("kern.spaces")}>
          <div class="menu-head">{t("kern.spaces")}</div>
          <For each={projects()}>
            {(project) => (
              <button
                class="menu-row"
                classList={{ active: project.id === spaceId() }}
                onClick={() => selectProject(project)}
              >
                <span class="space-glyph" style={{ width: "24px", height: "24px", "font-size": "10px", color: projectColor(project.id) }}>
                  {projectGlyph(project)}
                </span>
                <span class="menu-row-copy">
                  <b>{projectName(project)}</b>
                  <span>{project.worktree}</span>
                </span>
                <Show when={project.id === spaceId()}>
                  <Icon name="check" size={14} />
                </Show>
              </button>
            )}
          </For>
          <div class="menu-sep" />
          <button class="menu-row" onClick={() => { setSpaceMenu(false); setProjectPickerOpen(true); }}>
            <Icon name="plus" size={15} />
            <span class="menu-row-copy"><b>{t("kern.addProject")}</b></span>
          </button>
          <button class="menu-row" onClick={() => { setSpaceMenu(false); openSettings("spaces"); }}>
            <Icon name="settings" size={15} />
            <span class="menu-row-copy"><b>{t("kern.manageSpaces")}</b></span>
          </button>
        </div>
      </Show>
    </aside>
  );
}
