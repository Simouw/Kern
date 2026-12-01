import { For, Show, createEffect, createSignal, onCleanup, onMount } from "solid-js";
import type { Project, Session } from "../api";
import { api } from "../api";
import { notify } from "../toast";
import { createPresence } from "./effects";
import { Icon } from "./icons";
import { SUPPORTS_POPOVER, useNativePopover } from "./topLayer";
import {
  archiveSession,
  current,
  deleteSession,
  favorites,
  inbox,
  openSession,
  openSettings,
  projects,
  renameSession,
  sendPromptToComposer,
  sessions,
  setProjectPickerOpen,
  setSpaceId,
  toggleFavorite,
  t,
} from "./store";

type MenuAction =
  | {
      kind: "item";
      label: string;
      icon: Parameters<typeof Icon>[0]["name"];
      shortcut?: string;
      danger?: boolean;
      disabled?: boolean;
      onSelect: () => void | Promise<void>;
    }
  | { kind: "sep" };

type ContextState = {
  x: number;
  y: number;
  header?: string;
  items: MenuAction[];
} | null;

const IS_MAC =
  typeof navigator !== "undefined" &&
  /mac|iphone|ipad|ipod/i.test(navigator.platform || navigator.userAgent);
const MOD_LABEL = IS_MAC ? "⌘" : "Ctrl+";

const NON_TEXT_INPUT_TYPES = new Set([
  "button",
  "checkbox",
  "color",
  "file",
  "hidden",
  "image",
  "radio",
  "range",
  "reset",
  "submit",
]);

async function copyText(value: string) {
  if (!value) return;
  try {
    await navigator.clipboard.writeText(value);
    notify(t("kern.copyToClipboard"), { tone: "success", timeout: 1400 });
  } catch {
    try {
      document.execCommand("copy");
      notify(t("kern.copyToClipboard"), { tone: "success", timeout: 1400 });
    } catch {
      notify(t("kern.clipboardUnavailable"), { tone: "error", timeout: 2000 });
    }
  }
}

function isEditableInput(el: Element | null): el is HTMLInputElement | HTMLTextAreaElement {
  if (!el) return false;
  if (el instanceof HTMLTextAreaElement) return !el.disabled;
  if (el instanceof HTMLInputElement) {
    const t = (el.type || "text").toLowerCase();
    return !NON_TEXT_INPUT_TYPES.has(t) && !el.disabled;
  }
  return false;
}

function dispatchInputEvent(el: HTMLElement) {
  el.dispatchEvent(new Event("input", { bubbles: true }));
  el.dispatchEvent(new Event("change", { bubbles: true }));
}

function resolveSession(id: string): Session | undefined {
  return (
    sessions().find((item) => item.id === id) ??
    inbox().find((entry) => entry.session.id === id)?.session
  );
}

function resolveProject(id: string): Project | undefined {
  return projects().find((item) => item.id === id);
}

export default function ContextMenu() {
  const [state, setState] = createSignal<ContextState>(null);
  const [menuSize, setMenuSize] = createSignal({ w: 224, h: 240 });
  const presence = createPresence(state, 140);
  let menuRef: HTMLDivElement | undefined;

  createEffect(() => {
    const s = state();
    if (!s) return;
    queueMicrotask(() => {
      if (!menuRef) return;
      const rect = menuRef.getBoundingClientRect();
      if (rect.width > 0 && rect.height > 0) {
        setMenuSize({ w: rect.width, h: rect.height });
      }
    });
  });

  function close() {
    setState(null);
  }

  function buildThreadMenu(session: Session): MenuAction[] {
    const pinned = favorites().includes(session.id);
    const isCurrent = current()?.id === session.id;
    const items: MenuAction[] = [];
    if (!isCurrent) {
      items.push({
        kind: "item",
        label: t("kern.openThread"),
        icon: "message-square",
        onSelect: () => void openSession(session),
      });
    }
    items.push(
      {
        kind: "item",
        label: pinned ? t("kern.unpinThreadAction") : t("kern.pinThread"),
        icon: "pin",
        onSelect: () => toggleFavorite(session),
      },
      {
        kind: "item",
        label: t("kern.rename"),
        icon: "pencil",
        onSelect: () => void renameSession(session),
      },
      {
        kind: "item",
        label: t("kern.copyTitle"),
        icon: "copy",
        onSelect: () => void copyText(session.title || t("kern.untitledThread")),
      },
      {
        kind: "item",
        label: t("kern.copyWorkspacePath"),
        icon: "folder",
        onSelect: () => void copyText(session.directory),
      },
      {
        kind: "item",
        label: t("kern.markRead"),
        icon: "eye",
        onSelect: () => {
          void api.markRead(session.id).catch(() => undefined);
        },
      },
      { kind: "sep" },
      {
        kind: "item",
        label: t("kern.archive"),
        icon: "archive",
        onSelect: () => void archiveSession(session),
      },
      {
        kind: "item",
        label: t("kern.deleteThread"),
        icon: "trash-2",
        danger: true,
        onSelect: () => void deleteSession(session),
      },
    );
    return items;
  }

  function buildSpaceMenu(project: Project): MenuAction[] {
    const name = project.name ?? project.worktree.split(/[\\/]/).filter(Boolean).pop() ?? t("kern.space");
    return [
      {
        kind: "item",
        label: t("kern.openNamed", { name }),
        icon: "folder",
        onSelect: () => {
          setSpaceId(project.id);
        },
      },
      {
        kind: "item",
        label: t("kern.newThreadHere"),
        icon: "plus",
        onSelect: () => {
          setSpaceId(project.id);
          setProjectPickerOpen(true);
        },
      },
      {
        kind: "item",
        label: t("kern.spaceSettings"),
        icon: "settings",
        onSelect: () => openSettings("spaces"),
      },
      { kind: "sep" },
      {
        kind: "item",
        label: t("kern.copyFolderPath"),
        icon: "copy",
        onSelect: () => void copyText(project.worktree),
      },
    ];
  }

  function buildEditableMenu(el: HTMLInputElement | HTMLTextAreaElement): MenuAction[] {
    const isPassword = el instanceof HTMLInputElement && el.type.toLowerCase() === "password";
    const isReadOnly = el.readOnly;
    const start = el.selectionStart ?? el.value.length;
    const end = el.selectionEnd ?? el.value.length;
    const selectedText = end > start ? el.value.slice(start, end) : "";
    const hasSelection = selectedText.length > 0;
    const canCopy = !isPassword && hasSelection;

    const items: MenuAction[] = [];
    if (!isReadOnly) {
      items.push({
        kind: "item",
        label: t("kern.cut"),
        icon: "copy",
        shortcut: `${MOD_LABEL}X`,
        disabled: !canCopy,
        onSelect: async () => {
          if (!canCopy) return;
          await copyText(selectedText);
          el.focus();
          el.setRangeText("", start, end, "end");
          if (el instanceof HTMLTextAreaElement) {
            el.style.height = "auto";
            el.style.height = `${Math.min(el.scrollHeight, 200)}px`;
          }
          dispatchInputEvent(el);
        },
      });
    }
    items.push({
      kind: "item",
      label: t("kern.copy"),
      icon: "copy",
      shortcut: `${MOD_LABEL}C`,
      disabled: !canCopy,
      onSelect: () => void copyText(selectedText),
    });
    if (!isReadOnly) {
      items.push({
        kind: "item",
        label: t("kern.paste"),
        icon: "clipboard",
        shortcut: `${MOD_LABEL}V`,
        onSelect: async () => {
          try {
            const text = await navigator.clipboard.readText();
            if (!text) return;
            el.focus();
            el.setRangeText(text, start, end, "end");
            if (el instanceof HTMLTextAreaElement) {
              el.style.height = "auto";
              el.style.height = `${Math.min(el.scrollHeight, 200)}px`;
            }
            dispatchInputEvent(el);
          } catch {
            el.focus();
            const ok = document.execCommand?.("paste");
            if (!ok) {
              notify(t("kern.useShortcutPaste", { shortcut: MOD_LABEL }), { tone: "info", timeout: 1800 });
            }
          }
        },
      });
    }
    items.push({ kind: "sep" });
    items.push({
      kind: "item",
      label: t("kern.selectAll"),
      icon: "scan-search",
      shortcut: `${MOD_LABEL}A`,
      disabled: el.value.length === 0,
      onSelect: () => {
        el.focus();
        el.select();
      },
    });
    return items;
  }

  function buildTextMenu(selected: string, blockEl: HTMLElement | null): MenuAction[] {
    const cleanSelected = selected.trim();
    const blockText = blockEl?.innerText?.trim() ?? "";
    const textToCopy = cleanSelected || blockText;
    const isCode = Boolean(blockEl?.closest(".code-block, pre"));
    const items: MenuAction[] = [];

    if (textToCopy) {
      items.push({
        kind: "item",
        label: cleanSelected ? t("kern.copy") : isCode ? t("kern.copyCode") : t("kern.copyText"),
        icon: "copy",
        shortcut: cleanSelected ? `${MOD_LABEL}C` : undefined,
        onSelect: () => void copyText(textToCopy),
      });
      items.push({
        kind: "item",
        label: t("kern.quoteComposer"),
        icon: "message-circle",
        onSelect: () => {
          const snippet = isCode && !textToCopy.startsWith("```")
            ? `\`\`\`\n${textToCopy}\n\`\`\``
            : textToCopy
                .split("\n")
                .map((line) => `> ${line}`)
                .join("\n");
          sendPromptToComposer(`${snippet}\n\n`);
        },
      });
    }

    if (blockEl) {
      items.push({ kind: "sep" });
      items.push({
        kind: "item",
        label: t("kern.selectText"),
        icon: "scan-search",
        onSelect: () => {
          const sel = window.getSelection();
          if (!sel) return;
          const range = document.createRange();
          range.selectNodeContents(blockEl);
          sel.removeAllRanges();
          sel.addRange(range);
        },
      });
    }
    return items;
  }

  onMount(() => {
    const onContextMenu = (event: MouseEvent) => {
      // Never show browser default Inspect Element / DevTools context menus inside Kern.
      event.preventDefault();
      event.stopPropagation();

      const target = event.target as HTMLElement | null;
      if (!target) {
        close();
        return;
      }

      const x = event.clientX;
      const y = event.clientY;

      // 1. Editable input / textarea (Composer, search, API keys, commit message, etc.)
      const editable = target.closest("input, textarea");
      if (isEditableInput(editable)) {
        setState({
          x,
          y,
          items: buildEditableMenu(editable),
        });
        return;
      }

      // 2. Thread / chat row or tab
      const threadTarget = target.closest<HTMLElement>("[data-ctx-thread]");
      if (threadTarget?.dataset.ctxThread) {
        const session = resolveSession(threadTarget.dataset.ctxThread);
        if (session) {
          setState({
            x,
            y,
            header: session.title || t("kern.untitledThread"),
            items: buildThreadMenu(session),
          });
          return;
        }
      }

      // 3. Space / project row
      const spaceTarget = target.closest<HTMLElement>("[data-ctx-space]");
      if (spaceTarget?.dataset.ctxSpace) {
        const project = resolveProject(spaceTarget.dataset.ctxSpace);
        if (project) {
          setState({
            x,
            y,
            items: buildSpaceMenu(project),
          });
          return;
        }
      }

      // 4. Active text selection or selectable message/code block
      const selected = window.getSelection()?.toString() ?? "";
      const blockEl = target.closest<HTMLElement>(
        ".code-block pre, .rc-prose, .rc-user-bubble, .git-patch, .problem-copy, .shell-dock-inbox-sub, .terminal-copy",
      );
      if (selected.trim().length > 0 || blockEl) {
        const items = buildTextMenu(selected, blockEl);
        if (items.length > 0) {
          setState({ x, y, items });
          return;
        }
      }

      close();
    };

    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && state()) {
        close();
      }
    };
    const onScrollOrResize = () => {
      if (state()) close();
    };

    window.addEventListener("contextmenu", onContextMenu, true);
    window.addEventListener("keydown", onKey);
    window.addEventListener("resize", onScrollOrResize);
    window.addEventListener("scroll", onScrollOrResize, true);
    onCleanup(() => {
      window.removeEventListener("contextmenu", onContextMenu, true);
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("resize", onScrollOrResize);
      window.removeEventListener("scroll", onScrollOrResize, true);
    });
  });

  const coords = () => {
    const s = state();
    if (!s) return { left: "0px", top: "0px" };
    const size = menuSize();
    const left = Math.max(8, Math.min(s.x, window.innerWidth - size.w - 10));
    const top = Math.max(8, Math.min(s.y, window.innerHeight - size.h - 10));
    return { left: `${Math.round(left)}px`, top: `${Math.round(top)}px` };
  };

  const pop = useNativePopover(() => Boolean(state()), close);

  function onMenuKeyDown(event: KeyboardEvent) {
    if (!["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key) || !menuRef) return;
    const buttons = [...menuRef.querySelectorAll<HTMLButtonElement>('button[role="menuitem"]:not(:disabled)')];
    if (buttons.length === 0) return;
    event.preventDefault();
    const cur = buttons.indexOf(document.activeElement as HTMLButtonElement);
    let next = 0;
    if (event.key === "ArrowDown") next = cur === -1 ? 0 : (cur + 1) % buttons.length;
    else if (event.key === "ArrowUp") next = cur <= 0 ? buttons.length - 1 : cur - 1;
    else if (event.key === "Home") next = 0;
    else if (event.key === "End") next = buttons.length - 1;
    buttons[next]?.focus();
  }

  createEffect(() => {
    if (state() && menuRef) {
      queueMicrotask(() => {
        const first = menuRef?.querySelector<HTMLButtonElement>('button[role="menuitem"]:not(:disabled)');
        first?.focus();
      });
    }
  });

  return (
    <Show when={presence.mounted() && presence.value()}>
      <>
        <Show when={!SUPPORTS_POPOVER}>
          <div
            class="menu-scrim context-scrim"
            data-state={presence.phase()}
            onClick={close}
            onContextMenu={(e) => {
              e.preventDefault();
              close();
            }}
          />
        </Show>
        <div
          ref={(el) => {
            menuRef = el;
            pop.ref(el);
          }}
          popover="manual"
          class="menu-popover kern-ctx-menu"
          data-state={presence.phase()}
          role="menu"
          style={coords()}
          onToggle={pop.onToggle}
          onKeyDown={onMenuKeyDown}
        >
          <Show when={presence.value()?.header}>
            {(title) => <div class="kern-ctx-head">{title()}</div>}
          </Show>
          <For each={presence.value()?.items ?? []}>
            {(item) =>
              item.kind === "sep" ? (
                <div class="menu-sep" />
              ) : (
                <button
                  type="button"
                  role="menuitem"
                  class="menu-row"
                  classList={{ danger: Boolean(item.danger) }}
                  disabled={item.disabled}
                  onClick={() => {
                    close();
                    void item.onSelect();
                  }}
                >
                  <Icon name={item.icon} size={14} />
                  <span class="menu-row-copy">
                    <b>{item.label}</b>
                  </span>
                  <Show when={item.shortcut}>
                    <span class="kern-ctx-shortcut">{item.shortcut}</span>
                  </Show>
                </button>
              )
            }
          </For>
        </div>
      </>
    </Show>
  );
}
