import { For, Show, createEffect, createMemo, createSignal } from "solid-js";
import { api, type DirBrowseResult } from "../api";
import { createPresence } from "./effects";
import { Icon } from "./icons";
import { activeProject, projects, t } from "./store";
import { useModalDialog } from "./topLayer";

type Resolver = (value: string | null) => void;

const [open, setOpen] = createSignal(false);
const [initialDir, setInitialDir] = createSignal<string | undefined>(undefined);
let pendingResolve: Resolver | null = null;

/** Opens the in-app directory browser dialog and resolves with the chosen path or null. */
export function pickFolder(startPath?: string): Promise<string | null> {
  if (pendingResolve) {
    pendingResolve(null);
    pendingResolve = null;
  }
  setInitialDir(startPath);
  setOpen(true);
  return new Promise((resolve) => {
    pendingResolve = resolve;
  });
}

function finishPick(value: string | null) {
  const resolve = pendingResolve;
  pendingResolve = null;
  setOpen(false);
  resolve?.(value);
}

function rootIcon(kind: string): string {
  if (kind === "code") return "code-2";
  if (kind === "drive") return "database";
  return "folder";
}

export function FolderPickerModal() {
  const presence = createPresence(open, 180);
  const modal = useModalDialog(open, () => finishPick(null));

  const [listing, setListing] = createSignal<DirBrowseResult | null>(null);
  const [loading, setLoading] = createSignal(false);
  const [error, setError] = createSignal("");
  const [filter, setFilter] = createSignal("");
  const [showHidden, setShowHidden] = createSignal(false);
  const [selectedPath, setSelectedPath] = createSignal<string | null>(null);
  const [editingPath, setEditingPath] = createSignal(false);
  const [pathDraft, setPathDraft] = createSignal("");
  const [creatingDir, setCreatingDir] = createSignal(false);
  const [newDirName, setNewDirName] = createSignal("");
  const [busyCreate, setBusyCreate] = createSignal(false);

  const hasTauriDialog = () =>
    Boolean(
      (window as unknown as { __TAURI__?: { dialog?: { open?: unknown } } }).__TAURI__?.dialog?.open,
    );

  async function loadDir(target?: string, hidden = showHidden()) {
    setLoading(true);
    setError("");
    try {
      const res = await api.browseDirs(target, hidden);
      setListing(res);
      setSelectedPath(null);
      setFilter("");
      setPathDraft(res.current);
      setEditingPath(false);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setLoading(false);
    }
  }

  createEffect(() => {
    if (!open()) return;
    setCreatingDir(false);
    setNewDirName("");
    const start = initialDir() ?? activeProject()?.worktree ?? "";
    void loadDir(start, showHidden());
  });

  const filteredEntries = createMemo(() => {
    const entries = listing()?.entries ?? [];
    const q = filter().trim().toLowerCase();
    if (!q) return entries;
    return entries.filter((entry) => entry.name.toLowerCase().includes(q));
  });

  const chosenPath = () => selectedPath() ?? listing()?.current ?? "";

  async function useNativeSystemPicker() {
    const tauri = (
      window as unknown as {
        __TAURI__?: { dialog?: { open?: (options: unknown) => Promise<unknown> } };
      }
    ).__TAURI__;
    if (!tauri?.dialog?.open) return;
    try {
      const selected = await tauri.dialog.open({
        directory: true,
        multiple: false,
        defaultPath: listing()?.current,
        title: t("kern.addProjectTitle"),
      });
      if (typeof selected === "string" && selected) {
        finishPick(selected);
      }
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    }
  }

  async function submitNewFolder(event: Event) {
    event.preventDefault();
    const cur = listing()?.current;
    const name = newDirName().trim();
    if (!cur || !name) return;
    setBusyCreate(true);
    setError("");
    try {
      const created = await api.createDir(cur, name);
      setCreatingDir(false);
      setNewDirName("");
      await loadDir(created.path, showHidden());
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusyCreate(false);
    }
  }

  function handleKeyDown(event: KeyboardEvent) {
    const target = event.target as HTMLElement | null;
    const inInput = target?.tagName === "INPUT" || target?.tagName === "TEXTAREA";
    if (event.key === "Backspace" && !inInput && listing()?.parent) {
      event.preventDefault();
      void loadDir(listing()!.parent!);
    }
  }

  return (
    <Show when={presence.mounted()}>
      <dialog
        ref={modal.ref}
        class="kern-modal folder-picker-dialog"
        data-state={presence.phase()}
        aria-labelledby="folder-picker-title"
        onCancel={modal.onCancel}
        onClose={modal.onClose}
        onPointerDown={modal.onPointerDown}
        onPointerUp={modal.onPointerUp}
        onKeyDown={handleKeyDown}
      >
        <header class="folder-picker-head">
          <div class="folder-picker-title-group">
            <span class="dialog-icon">
              <Icon name="folder" size={17} />
            </span>
            <div>
              <h2 id="folder-picker-title">{t("kern.addProjectTitle")}</h2>
              <p class="folder-picker-sub">{t("kern.folderBrowseSubtitle")}</p>
            </div>
          </div>
          <div class="folder-picker-head-actions">
            <Show when={hasTauriDialog()}>
              <button type="button" class="btn ghost small" onClick={() => void useNativeSystemPicker()}>
                {t("kern.systemPicker")}
              </button>
            </Show>
            <button
              type="button"
              class="icon-btn"
              onClick={() => finishPick(null)}
              aria-label={t("kern.close")}
            >
              <Icon name="x" size={15} />
            </button>
          </div>
        </header>

        {/* Path / Breadcrumb Bar */}
        <div class="folder-picker-nav">
          <button
            type="button"
            class="icon-btn"
            disabled={!listing()?.parent || loading()}
            title={t("kern.parentFolder")}
            aria-label={t("kern.parentFolder")}
            onClick={() => listing()?.parent && void loadDir(listing()!.parent!)}
          >
            <Icon name="arrow-up" size={14} />
          </button>

          <Show
            when={!editingPath()}
            fallback={
              <form
                class="folder-path-form"
                onSubmit={(e) => {
                  e.preventDefault();
                  void loadDir(pathDraft());
                }}
              >
                <input
                  class="input folder-path-input"
                  value={pathDraft()}
                  aria-label={t("kern.folderPath")}
                  placeholder="~/code/project"
                  onInput={(e) => setPathDraft(e.currentTarget.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Escape") {
                      e.stopPropagation();
                      setEditingPath(false);
                    }
                  }}
                />
                <button type="submit" class="btn primary tiny" disabled={loading()}>
                  {t("kern.go")}
                </button>
                <button
                  type="button"
                  class="btn ghost tiny"
                  onClick={() => setEditingPath(false)}
                >
                  {t("common.cancel")}
                </button>
              </form>
            }
          >
            <div class="folder-crumbs" role="navigation" aria-label={t("kern.folderPath")}>
              <For each={listing()?.crumbs ?? []}>
                {(crumb, idx) => (
                  <>
                    <Show when={idx() > 0}>
                      <span class="folder-crumb-sep" aria-hidden="true">/</span>
                    </Show>
                    <button
                      type="button"
                      class="folder-crumb-btn"
                      onClick={() => void loadDir(crumb.path)}
                    >
                      {crumb.name}
                    </button>
                  </>
                )}
              </For>
            </div>
            <button
              type="button"
              class="icon-btn"
              title={t("kern.editPath")}
              aria-label={t("kern.editPath")}
              onClick={() => {
                setPathDraft(listing()?.current ?? "");
                setEditingPath(true);
              }}
            >
              <Icon name="pencil" size={13} />
            </button>
          </Show>
        </div>

        {/* Filter / Hidden / New Folder Bar */}
        <div class="folder-picker-tools">
          <div class="folder-filter-box">
            <Icon name="search" size={13} />
            <input
              placeholder={t("kern.filterFolders")}
              aria-label={t("kern.filterFolders")}
              value={filter()}
              onInput={(e) => setFilter(e.currentTarget.value)}
            />
          </div>
          <button
            type="button"
            class="btn ghost small"
            classList={{ active: showHidden() }}
            title={t("kern.toggleHiddenFolders")}
            aria-pressed={showHidden()}
            onClick={() => {
              const next = !showHidden();
              setShowHidden(next);
              void loadDir(listing()?.current, next);
            }}
          >
            <Icon name={showHidden() ? "eye" : "eye-off"} size={13} />
            <span>{t("kern.hiddenFolders")}</span>
          </button>
          <button
            type="button"
            class="btn ghost small"
            disabled={!listing()?.current}
            onClick={() => setCreatingDir((v) => !v)}
          >
            <Icon name="plus" size={13} />
            <span>{t("kern.newFolder")}</span>
          </button>
        </div>

        <Show when={creatingDir()}>
          <form class="folder-mkdir-row" onSubmit={(e) => void submitNewFolder(e)}>
            <Icon name="folder" size={14} />
            <input
              class="input"
              placeholder={t("kern.newFolderPlaceholder")}
              value={newDirName()}
              onInput={(e) => setNewDirName(e.currentTarget.value)}
            />
            <button type="submit" class="btn primary tiny" disabled={busyCreate() || !newDirName().trim()}>
              {t("kern.create")}
            </button>
            <button
              type="button"
              class="btn ghost tiny"
              onClick={() => {
                setCreatingDir(false);
                setNewDirName("");
              }}
            >
              {t("common.cancel")}
            </button>
          </form>
        </Show>

        <Show when={error()}>
          <p class="folder-picker-error" role="alert">{error()}</p>
        </Show>

        {/* Split Sidebar + Subdirectory Browser */}
        <div class="folder-picker-body">
          <aside class="folder-picker-places" aria-label={t("kern.quickPlaces")}>
            <p class="folder-places-label">{t("kern.quickPlaces")}</p>
            <For each={listing()?.roots ?? []}>
              {(root) => (
                <button
                  type="button"
                  class="folder-place-btn"
                  classList={{ active: listing()?.current === root.path }}
                  onClick={() => void loadDir(root.path)}
                >
                  <Icon name={rootIcon(root.kind)} size={13} />
                  <span>{root.name}</span>
                </button>
              )}
            </For>
            <Show when={projects().length > 0}>
              <p class="folder-places-label" style={{ "margin-top": "10px" }}>{t("kern.spaces")}</p>
              <For each={projects()}>
                {(proj) => (
                  <button
                    type="button"
                    class="folder-place-btn"
                    classList={{ active: listing()?.current === proj.worktree }}
                    title={proj.worktree}
                    onClick={() => void loadDir(proj.worktree)}
                  >
                    <Icon name="check" size={12} />
                    <span>{proj.name ?? proj.worktree.split(/[\\/]/).pop()}</span>
                  </button>
                )}
              </For>
            </Show>
          </aside>

          <div class="folder-picker-list" role="listbox" aria-label={t("kern.subfolders")}>
            <Show
              when={!loading() || (listing()?.entries.length ?? 0) > 0}
              fallback={<p class="folder-picker-empty">{t("common.loading")}</p>}
            >
              <For
                each={filteredEntries()}
                fallback={
                  <p class="folder-picker-empty">
                    {filter().trim() ? t("kern.noMatchingFolders") : t("kern.emptyFolderHint")}
                  </p>
                }
              >
                {(entry) => {
                  const selected = () => selectedPath() === entry.path;
                  return (
                    <div
                      class="folder-entry-row"
                      classList={{ selected: selected(), hiddenEntry: entry.hidden }}
                      role="option"
                      aria-selected={selected()}
                      tabIndex={0}
                      onClick={() => setSelectedPath(selected() ? null : entry.path)}
                      onDblClick={() => void loadDir(entry.path)}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") {
                          e.preventDefault();
                          void loadDir(entry.path);
                        }
                      }}
                    >
                      <span class="folder-entry-icon">
                        <Icon name="folder" size={15} />
                      </span>
                      <span class="folder-entry-name">{entry.name}</span>
                      <Show when={entry.isGit}>
                        <span class="folder-git-tag" title="Git">
                          <Icon name="git-branch" size={12} />
                        </span>
                      </Show>
                      <button
                        type="button"
                        class="icon-btn folder-open-sub"
                        title={t("kern.openFolder")}
                        aria-label={t("kern.openFolder")}
                        onClick={(e) => {
                          e.stopPropagation();
                          void loadDir(entry.path);
                        }}
                      >
                        <Icon name="chevron-right" size={14} />
                      </button>
                    </div>
                  );
                }}
              </For>
            </Show>
          </div>
        </div>

        <footer class="folder-picker-foot">
          <div class="folder-selected-preview" title={chosenPath()}>
            <span class="micro faint">{t("kern.selectedFolder")}:</span>
            <code class="mono">{chosenPath() || "—"}</code>
          </div>
          <div class="folder-foot-actions">
            <button type="button" class="btn ghost" onClick={() => finishPick(null)}>
              {t("kern.cancel")}
            </button>
            <button
              type="button"
              class="btn primary shell-glow"
              disabled={!chosenPath()}
              onClick={() => finishPick(chosenPath())}
            >
              {t("kern.addProjectConfirm")}
            </button>
          </div>
        </footer>
      </dialog>
    </Show>
  );
}
