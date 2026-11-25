import { For, Show, createEffect, createSignal } from "solid-js";
import { BrandIcon, BRAND_COLORS, Icon } from "./icons";
import {
  adoptSession,
  agents,
  busy,
  composerAgent,
  composerModel,
  current,
  currentModel,
  cancelEditMessage,
  deleteQueue,
  editMessage,
  editQueue,
  editingMessage,
  modelBrand,
  moveQueue,
  openModelPicker,
  openSettings,
  openStudio,
  queue,
  recrafter,
  refreshStudioAttachments,
  removeStudioAttachment,
  resumeQueue,
  send,
  setComposerAgent,
  setRecrafter,
  setStudioSelectRequested,
  stop,
  studioAttachments,
} from "./store";
import { notify } from "../toast";

type AttachedFile = { id: string; name: string; bytes: number; content: string };
type AttachedImage = { id: string; name: string; mime: string; data: string; bytes: number };

const MAX_FILE_BYTES = 96 * 1024;
const MAX_TOTAL_BYTES = 256 * 1024;
const MAX_IMAGE_BYTES = 4 * 1024 * 1024;
const MAX_IMAGE_TOTAL_BYTES = 8 * 1024 * 1024;

export default function Composer() {
  const [text, setText] = createSignal("");
  const [plusOpen, setPlusOpen] = createSignal(false);
  const [attachedFiles, setAttachedFiles] = createSignal<AttachedFile[]>([]);
  const [attachedImages, setAttachedImages] = createSignal<AttachedImage[]>([]);
  let area: HTMLTextAreaElement | undefined;
  let fileInput: HTMLInputElement | undefined;
  let imageInput: HTMLInputElement | undefined;
  let lastId = "";
  let wasEditing = false;

  createEffect(() => {
    const edit = editingMessage();
    const session = current();
    if (!session) {
      setText("");
      wasEditing = false;
      return;
    }
    if (edit?.sessionId === session.id) {
      wasEditing = true;
      lastId = session.id;
      setAttachedFiles([]);
      setAttachedImages([]);
      setText(edit.text);
      queueMicrotask(() => area?.focus());
      return;
    }
    if (wasEditing) {
      wasEditing = false;
      try {
        setText(localStorage.getItem(`kern.draft.${session.id}`) ?? "");
      } catch {
        setText("");
      }
      return;
    }
    if (session.id === lastId) return;
    lastId = session.id;
    try {
      setText(localStorage.getItem(`kern.draft.${session.id}`) ?? "");
    } catch {
      setText("");
    }
  });

  const session = () => current();
  const readOnly = () => Boolean(session()?.readOnly);
  const model = () => currentModel();
  const brand = () => modelBrand(model());
  const color = () => BRAND_COLORS[brand()] ?? "currentColor";
  const canQueue = () => busy();

  function update(value: string) {
    setText(value);
    const id = session()?.id;
    if (id) {
      try {
        if (value) localStorage.setItem(`kern.draft.${id}`, value);
        else localStorage.removeItem(`kern.draft.${id}`);
      } catch {
        /* draft is best effort */
      }
    }
  }

  function formatAttachments(files: AttachedFile[]) {
    return files
      .map((file) => {
        const name = file.name.replace(/[<>&"]/g, (char) => ({ "<": "&lt;", ">": "&gt;", "&": "&amp;", '"': "&quot;" })[char] ?? char);
        return `<attached_file name="${name}" bytes="${file.bytes}">\n${file.content}\n</attached_file>`;
      })
      .join("\n\n");
  }

  async function addFiles(list: FileList | null) {
    if (!list?.length) return;
    let total = attachedFiles().reduce((sum, file) => sum + file.bytes, 0);
    const next = [...attachedFiles()];
    for (const file of Array.from(list)) {
      if (file.size > MAX_FILE_BYTES) {
        notify(`${file.name} is larger than 96 KB. Attach a smaller excerpt.`, { tone: "error", timeout: 3000 });
        continue;
      }
      if (total + file.size > MAX_TOTAL_BYTES) {
        notify("Attachment limit reached (256 KB total).", { tone: "error", timeout: 3000 });
        break;
      }
      try {
        const content = await file.text();
        if (content.includes("\u0000")) {
          notify(`${file.name} looks binary. Attach a text file instead.`, { tone: "error", timeout: 3000 });
          continue;
        }
        next.push({ id: `${Date.now()}-${file.name}-${next.length}`, name: file.name, bytes: file.size, content });
        total += file.size;
      } catch (cause) {
        notify(`Could not read ${file.name}: ${cause}`, { tone: "error", timeout: 3000 });
      }
    }
    if (next.length !== attachedFiles().length) {
      const added = next.length - attachedFiles().length;
      setAttachedFiles(next);
      notify(`${added} file(s) attached`, { tone: "success", timeout: 1500 });
    }
  }

  function readAsDataUrl(file: File): Promise<string> {
    return new Promise((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result ?? ""));
      reader.onerror = () => reject(reader.error ?? new Error("read failed"));
      reader.readAsDataURL(file);
    });
  }

  async function addImages(list: FileList | null) {
    if (!list?.length) return;
    let total = attachedImages().reduce((sum, image) => sum + image.bytes, 0);
    const next = [...attachedImages()];
    for (const file of Array.from(list)) {
      if (!file.type.startsWith("image/")) {
        notify(`${file.name} is not an image.`, { tone: "error", timeout: 2400 });
        continue;
      }
      if (file.size > MAX_IMAGE_BYTES) {
        notify(`${file.name} is larger than 4 MB.`, { tone: "error", timeout: 2800 });
        continue;
      }
      if (total + file.size > MAX_IMAGE_TOTAL_BYTES) {
        notify("Image attachment limit reached (8 MB total).", { tone: "error", timeout: 2800 });
        break;
      }
      try {
        const url = await readAsDataUrl(file);
        const comma = url.indexOf(",");
        const meta = url.slice(0, comma);
        const mime = meta.split(":")[1]?.split(";")[0] ?? file.type;
        next.push({
          id: `${Date.now()}-${file.name}-${next.length}`,
          name: file.name,
          mime,
          data: url.slice(comma + 1),
          bytes: file.size,
        });
        total += file.size;
      } catch (cause) {
        notify(`Could not read ${file.name}: ${cause}`, { tone: "error", timeout: 2800 });
      }
    }
    if (next.length !== attachedImages().length) {
      const added = next.length - attachedImages().length;
      setAttachedImages(next);
      notify(`${added} image(s) attached`, { tone: "success", timeout: 1500 });
    }
  }

  function submit() {
    const value = text().trim();
    const files = attachedFiles();
    const images = attachedImages();
    if ((!value && files.length === 0 && images.length === 0) || readOnly()) return;
    const edit = editingMessage();
    if (edit && edit.sessionId === session()?.id) {
      if (!value) return;
      void editMessage(value);
      update("");
      if (area) {
        area.style.height = "auto";
        area.focus();
      }
      return;
    }
    const block = formatAttachments(files);
    const prompt = block ? `${value}\n\n${block}` : value;
    void send(
      prompt,
      composerModel() || undefined,
      composerAgent() || undefined,
      studioAttachments().map((attachment) => attachment.id),
      images.map((image) => ({ mime: image.mime, data: image.data, name: image.name })),
    );
    setAttachedFiles([]);
    setAttachedImages([]);
    update("");
    if (area) {
      area.style.height = "auto";
      area.focus();
    }
  }

  function pickAgent(name: string) {
    setComposerAgent(name);
    setPlusOpen(false);
  }

  function selectStudio() {
    openStudio();
    setStudioSelectRequested(true);
    setPlusOpen(false);
  }

  return (
    <Show when={session()}>
      <div class="composer-wrap">
        <Show when={editingMessage()}>
          <div class="edit-banner">
            <Icon name="pencil" size={12} />
            <span>Editing message</span>
            <button
              class="link-btn"
              onClick={() => {
                cancelEditMessage();
                update("");
              }}
            >
              Cancel
            </button>
          </div>
        </Show>
        <Show
          when={
            recrafter() ||
            studioAttachments().length > 0 ||
            attachedFiles().length > 0 ||
            attachedImages().length > 0
          }
        >
          <div class="attachments">
            <Show when={recrafter()}>
              <span class="attachment-chip mode-chip">
                <Icon name="scan-search" size={12} />
                <span>Recrafter</span>
                <span class="chip-sub">project inventory</span>
                <button class="icon-btn" onClick={() => setRecrafter(false)} aria-label="Turn off Recrafter">
                  <Icon name="x" size={10} />
                </button>
              </span>
            </Show>
            <For each={attachedFiles()}>
              {(file) => (
                <span class="attachment-chip" title={`${file.name} · ${Math.ceil(file.bytes / 1024)} KB`}>
                  <Icon name="file" size={11} />
                  <span>{file.name}</span>
                  <span class="chip-sub">{Math.ceil(file.bytes / 1024)} KB</span>
                  <button
                    class="icon-btn"
                    onClick={() => setAttachedFiles((list) => list.filter((item) => item.id !== file.id))}
                    aria-label={`Remove ${file.name}`}
                  >
                    <Icon name="x" size={10} />
                  </button>
                </span>
              )}
            </For>
            <For each={attachedImages()}>
              {(image) => (
                <span class="attachment-chip" title={`${image.name} · ${Math.ceil(image.bytes / 1024)} KB`}>
                  <img class="attachment-thumb" src={`data:${image.mime};base64,${image.data}`} alt="" />
                  <span>{image.name}</span>
                  <button
                    class="icon-btn"
                    onClick={() => setAttachedImages((list) => list.filter((item) => item.id !== image.id))}
                    aria-label={`Remove ${image.name}`}
                  >
                    <Icon name="x" size={10} />
                  </button>
                </span>
              )}
            </For>
            <For each={studioAttachments()}>
              {(attachment) => (
                <span class="attachment-chip" title={attachment.title}>
                  <Icon name="target" size={11} />
                  <span>{attachment.title}</span>
                  <button
                    class="icon-btn"
                    onClick={() => {
                      void removeStudioAttachment(attachment.id);
                    }}
                    aria-label="Remove attachment"
                  >
                    <Icon name="x" size={10} />
                  </button>
                </span>
              )}
            </For>
          </div>
        </Show>

        <Show when={queue().length > 0}>
          <div class="queue" aria-label="Queued messages">
            <For each={queue().slice(0, 4)}>
              {(entry) => (
                <span class="queue-chip">
                  <Icon name="clock" size={12} />
                  <span>{entry.texts.join(" ")}</span>
                  <button
                    class="icon-btn"
                    title="Move up"
                    aria-label="Move queued message up"
                    disabled={queue().findIndex((item) => item.id === entry.id) === 0}
                    onClick={() => void moveQueue(entry, queue().findIndex((item) => item.id === entry.id) - 1)}
                  >
                    <Icon name="chevron-up" size={11} />
                  </button>
                  <button
                    class="icon-btn"
                    title="Move down"
                    aria-label="Move queued message down"
                    disabled={queue().findIndex((item) => item.id === entry.id) === queue().length - 1}
                    onClick={() => void moveQueue(entry, queue().findIndex((item) => item.id === entry.id) + 1)}
                  >
                    <Icon name="chevron-down" size={11} />
                  </button>
                  <button
                    class="icon-btn"
                    title="Edit"
                    aria-label="Edit queued message"
                    onClick={() => void editQueue(entry)}
                  >
                    <Icon name="pencil" size={11} />
                  </button>
                  <button
                    class="icon-btn"
                    title="Send now"
                    aria-label="Send queued message"
                    onClick={() => void resumeQueue(entry)}
                  >
                    <Icon name="arrow-up" size={11} />
                  </button>
                  <button
                    class="icon-btn"
                    title="Remove"
                    aria-label="Remove queued message"
                    onClick={() => void deleteQueue(entry)}
                  >
                    <Icon name="x" size={11} />
                  </button>
                </span>
              )}
            </For>
            <Show when={queue().length > 4}>
              <span class="queue-more">+{queue().length - 4}</span>
            </Show>
          </div>
        </Show>

        <Show when={plusOpen()}>
          <div class="menu-scrim" onClick={() => setPlusOpen(false)} />
          <div class="menu-popover composer-menu" role="menu" aria-label="Add">
            <button
              class="menu-row"
              onClick={() => {
                setPlusOpen(false);
                fileInput?.click();
              }}
            >
              <Icon name="paperclip" size={15} />
              <span class="menu-row-copy"><b>Attach text file…</b><span>Up to 96 KB · 256 KB total</span></span>
            </button>
            <button
              class="menu-row"
              onClick={() => {
                setPlusOpen(false);
                imageInput?.click();
              }}
            >
              <Icon name="image" size={15} />
              <span class="menu-row-copy"><b>Attach image…</b><span>PNG, JPEG, WebP or GIF · 4 MB</span></span>
            </button>
            <div class="menu-sep" />
            <div class="menu-head">Agent</div>
            <For each={agents().filter((agent) => agent.mode === "primary")}>
              {(agent) => (
                <button
                  class="menu-row"
                  classList={{ active: composerAgent() === agent.name }}
                  onClick={() => pickAgent(agent.name)}
                >
                  <Icon name="sparkles" size={15} />
                  <span class="menu-row-copy"><b>{agent.name}</b><span>{agent.description}</span></span>
                  <Show when={composerAgent() === agent.name}>
                    <Icon name="check" size={14} />
                  </Show>
                </button>
              )}
            </For>
            <Show when={agents().filter((agent) => agent.mode === "primary").length === 0}>
              <button class="menu-row" onClick={() => pickAgent("build")}>
                <Icon name="sparkles" size={15} />
                <span class="menu-row-copy"><b>build</b></span>
              </button>
            </Show>
            <div class="menu-sep" />
            <button class="menu-row" onClick={() => { setRecrafter(!recrafter()); setPlusOpen(false); }}>
              <Icon name="scan-search" size={15} />
              <span class="menu-row-copy"><b>Recrafter</b><span>Project / site inventory</span></span>
              <span class="menu-switch" classList={{ on: recrafter() }} />
            </button>
            <button class="menu-row" onClick={selectStudio}>
              <Icon name="target" size={15} />
              <span class="menu-row-copy"><b>Select in Studio</b></span>
            </button>
            <button class="menu-row" onClick={() => { setPlusOpen(false); openSettings("permissions"); }}>
              <Icon name="shield" size={15} />
              <span class="menu-row-copy"><b>Permissions</b></span>
            </button>
          </div>
        </Show>

        <input
          ref={fileInput}
          type="file"
          multiple
          style={{ display: "none" }}
          onChange={(event) => {
            void addFiles(event.currentTarget.files);
            event.currentTarget.value = "";
          }}
        />
        <input
          ref={imageInput}
          type="file"
          accept="image/png,image/jpeg,image/webp,image/gif"
          multiple
          style={{ display: "none" }}
          onChange={(event) => {
            void addImages(event.currentTarget.files);
            event.currentTarget.value = "";
          }}
        />
        <div class="composer">
          <textarea
            ref={area}
            id="composer-input"
            rows={1}
            placeholder={
              readOnly()
                ? "This session is read-only. Adopt to continue."
                : editingMessage()
                  ? "Edit your message…"
                  : recrafter()
                    ? "Ask Recrafter to inventory this project or site…"
                    : "Ask Kern to build, fix, review…"
            }
            value={text()}
            disabled={readOnly()}
            onInput={(event) => {
              update(event.currentTarget.value);
              event.currentTarget.style.height = "auto";
              event.currentTarget.style.height = `${Math.min(event.currentTarget.scrollHeight, 200)}px`;
            }}
            onKeyDown={(event) => {
              if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
                event.preventDefault();
                submit();
              }
            }}
          />
          <div class="composer-bar">
            <button class="model-inline" onClick={() => openModelPicker()} title="Change model">
              <span class="model-inline-logo">
                <BrandIcon name={brand()} size={13} color={color()} />
              </span>
              <span>{model()?.name ?? "Choose model"}</span>
              <Icon name="chevron-down" size={11} />
            </button>
            <button
              class="icon-btn"
              on:click={() => setPlusOpen((value) => !value)}
              aria-label="Composer add"
              aria-haspopup="menu"
              aria-expanded={plusOpen()}
            >
              <Icon name="plus" size={16} />
            </button>
            <span class="composer-spacer" />
            <Show when={readOnly()}>
              <button class="btn small" onClick={() => void adoptSession(session()!)}>
                Adopt
              </button>
            </Show>
            <Show when={busy()}>
              <button class="stop-btn" onClick={() => void stop()}>
                <Icon name="square" size={12} /> Stop
              </button>
            </Show>
            <span class="composer-hint">↵ send · ⇧↵ line</span>
            <button
              class="send-btn"
              onClick={submit}
              aria-label="Send"
              disabled={readOnly() || (!text().trim() && attachedFiles().length === 0 && attachedImages().length === 0)}
            >
              <Icon name="arrow-up" size={16} />
            </button>
          </div>
        </div>
      </div>
    </Show>
  );
}
