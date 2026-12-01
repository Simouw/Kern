import { For, Show, createEffect, createSignal } from "solid-js";
import { api, type StickyNote } from "../api";
import { createPresence } from "./effects";
import { Icon } from "./icons";
import { notify } from "../toast";
import { activeProject, t } from "./store";

const STICKY_COLORS = [
  { id: "amber", label: "Amber", dot: "#dca02c" },
  { id: "ember", label: "Ember", dot: "#e4683b" },
  { id: "cobalt", label: "Cobalt", dot: "#5496f5" },
  { id: "jade", label: "Jade", dot: "#3dba82" },
  { id: "violet", label: "Violet", dot: "#9b7df7" },
];

/**
 * Plane-inspired lightweight scratchpad ("Stickies") bound to the active Space.
 * Vibecoders capture quick bugs, next prompts, or architecture reminders,
 * pin top notes, or send a sticky straight to Chat in one click.
 */
export default function StickiesDrawer(props: {
  open: boolean;
  onClose: () => void;
  onSendPrompt: (text: string) => void;
}) {
  const [notes, setNotes] = createSignal<StickyNote[]>([]);
  const [loading, setLoading] = createSignal(false);
  const [title, setTitle] = createSignal("");
  const [body, setBody] = createSignal("");
  const [color, setColor] = createSignal("amber");
  const [saving, setSaving] = createSignal(false);

  async function refresh() {
    const project = activeProject();
    if (!project) {
      setNotes([]);
      return;
    }
    setLoading(true);
    try {
      const list = await api.stickies(project.id);
      setNotes(list);
    } catch {
      /* ignore transient fetch failures */
    } finally {
      setLoading(false);
    }
  }

  createEffect(() => {
    if (props.open) void refresh();
  });

  createEffect(() => {
    activeProject()?.id;
    if (props.open) void refresh();
  });

  async function createNote(event: Event) {
    event.preventDefault();
    const project = activeProject();
    if (!project || saving()) return;
    if (!title().trim() && !body().trim()) return;
    setSaving(true);
    try {
      const created = await api.createSticky({
        projectId: project.id,
        title: title().trim(),
        body: body().trim(),
        color: color(),
      });
      setNotes((prev) => [created, ...prev]);
      setTitle("");
      setBody("");
    } catch (error) {
      notify(error instanceof Error ? error.message : String(error), { tone: "error" });
    } finally {
      setSaving(false);
    }
  }

  async function togglePin(note: StickyNote) {
    try {
      const updated = await api.updateSticky(note.id, { pinned: !note.pinned });
      setNotes((prev) =>
        prev
          .map((item) => (item.id === updated.id ? updated : item))
          .sort((a, b) => Number(b.pinned) - Number(a.pinned) || b.timeUpdated - a.timeUpdated),
      );
    } catch (error) {
      notify(error instanceof Error ? error.message : String(error), { tone: "error" });
    }
  }

  async function removeNote(id: string) {
    try {
      await api.deleteSticky(id);
      setNotes((prev) => prev.filter((item) => item.id !== id));
    } catch (error) {
      notify(error instanceof Error ? error.message : String(error), { tone: "error" });
    }
  }

  function sendToChat(note: StickyNote) {
    const prompt = [note.title.trim(), note.body.trim()].filter(Boolean).join("\n\n");
    if (!prompt) return;
    props.onSendPrompt(prompt);
    props.onClose();
  }

  const presence = createPresence(() => props.open, 180);

  return (
    <Show when={presence.mounted()}>
      <aside class="stickies-drawer glass-surface-pop" data-state={presence.phase()} aria-label={t("kern.scratchpadTitle")}>
        <div class="stickies-head">
          <div class="stickies-title">
            <Icon name="sparkles" size={14} />
            <div>
              <b>{t("kern.scratchpadTitle")}</b>
              <span>{activeProject()?.name || t("kern.activeSpace")}</span>
            </div>
          </div>
          <button type="button" class="icon-btn" aria-label={t("kern.closeScratchpad")} onClick={() => props.onClose()}>
            <Icon name="close" size={14} />
          </button>
        </div>

        <form class="sticky-composer" onSubmit={createNote}>
          <input
            type="text"
            aria-label={t("kern.notePlaceholder")}
            placeholder={t("kern.notePlaceholder")}
            value={title()}
            onInput={(e) => setTitle(e.currentTarget.value)}
          />
          <textarea
            rows={2}
            aria-label={t("kern.detailsPlaceholder")}
            placeholder={t("kern.detailsPlaceholder")}
            value={body()}
            onInput={(e) => setBody(e.currentTarget.value)}
          />
          <div class="sticky-composer-bar">
            <div class="sticky-colors" role="radiogroup" aria-label={t("kern.stickyColor")}>
              <For each={STICKY_COLORS}>
                {(c) => (
                  <button
                    type="button"
                    role="radio"
                    aria-checked={color() === c.id}
                    aria-label={c.label}
                    class="sticky-color-dot"
                    classList={{ active: color() === c.id }}
                    style={{ "--dot": c.dot }}
                    title={c.label}
                    onClick={() => setColor(c.id)}
                  />
                )}
              </For>
            </div>
            <button
              type="submit"
              class="btn primary small shell-glow"
              disabled={saving() || (!title().trim() && !body().trim())}
            >
              {t("kern.addNoteBtn")}
            </button>
          </div>
        </form>

        <div class="stickies-list">
          <Show when={loading()}>
            <p class="stickies-empty">{t("kern.loadingNotes")}</p>
          </Show>
          <Show when={!loading() && notes().length === 0}>
            <div class="stickies-empty">
              <p>{t("kern.stickiesEmpty")}</p>
            </div>
          </Show>
          <For each={notes()}>
            {(note) => (
              <div class={`sticky-card tone-${note.color}`} classList={{ pinned: note.pinned }}>
                <div class="sticky-card-head">
                  <b>{note.title || t("kern.note")}</b>
                  <div class="sticky-card-actions">
                    <button
                      type="button"
                      class="sticky-act"
                      classList={{ active: note.pinned }}
                      aria-label={note.pinned ? t("kern.unpin") : t("kern.pinTop")}
                      title={note.pinned ? t("kern.unpin") : t("kern.pinTop")}
                      onClick={() => void togglePin(note)}
                    >
                      <Icon name="pin" size={12} />
                    </button>
                    <button
                      type="button"
                      class="sticky-act"
                      aria-label={t("kern.deleteNote")}
                      title={t("kern.deleteNote")}
                      onClick={() => void removeNote(note.id)}
                    >
                      <Icon name="trash" size={12} />
                    </button>
                  </div>
                </div>
                <Show when={note.body}>
                  <p class="sticky-card-body">{note.body}</p>
                </Show>
                <div class="sticky-card-foot">
                  <button type="button" class="btn ghost tiny" onClick={() => sendToChat(note)}>
                    <Icon name="send" size={11} /> {t("kern.sendToChatBtn")}
                  </button>
                </div>
              </div>
            )}
          </For>
        </div>
      </aside>
    </Show>
  );
}
