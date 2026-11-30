import { For, Show, createEffect, createMemo, createSignal, onCleanup, onMount } from "solid-js";
import { BrandIcon, BRAND_COLORS, Icon } from "./icons";
import { ContextRing } from "./ContextRing";
import { createPresence, useCursorGlow } from "./effects";
import { SUPPORTS_POPOVER, useNativePopover } from "./topLayer";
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
  openFilePeek,
  openModelPicker,
  openRe,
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
  t,
  timeline,
} from "./store";
import { notify } from "../toast";

type AttachedFile = { id: string; name: string; bytes: number; content: string };
type AttachedImage = { id: string; name: string; mime: string; data: string; bytes: number };

const MAX_FILE_BYTES = 96 * 1024;
const MAX_TOTAL_BYTES = 256 * 1024;
const MAX_IMAGE_BYTES = 4 * 1024 * 1024;
const MAX_IMAGE_TOTAL_BYTES = 8 * 1024 * 1024;

function agentDisplayLabel(name: string): string {
  switch (name) {
    case "build":
      return t("kern.agentBuild");
    case "plan":
      return t("kern.agentPlan");
    case "re":
      return t("kern.agentInspect");
    default:
      return name;
  }
}

export default function Composer() {
  const [text, setText] = createSignal("");
  const [plusOpen, setPlusOpen] = createSignal(false);
  const plusPresence = createPresence(plusOpen, 150);
  const [attachedFiles, setAttachedFiles] = createSignal<AttachedFile[]>([]);
  const [attachedImages, setAttachedImages] = createSignal<AttachedImage[]>([]);
  const [armedDelete, setArmedDelete] = createSignal(false);
  let area: HTMLTextAreaElement | undefined;
  let sendBtn: HTMLButtonElement | undefined;
  let fileInput: HTMLInputElement | undefined;
  let imageInput: HTMLInputElement | undefined;
  let lastId = "";
  let wasEditing = false;

  useCursorGlow(() => sendBtn);

  onMount(() => {
    const onInsert = (event: Event) => {
      const detail = (event as CustomEvent<string>).detail;
      if (typeof detail !== "string" || !detail.trim()) return;
      const cur = text().trim();
      const next = cur ? `${cur}\n${detail.trim()}` : detail.trim();
      setText(next);
      setArmedDelete(false);
      queueMicrotask(() => {
        if (area) {
          area.style.height = "auto";
          area.style.height = `${Math.min(area.scrollHeight, 200)}px`;
          area.focus();
        }
      });
    };
    window.addEventListener("kern:insert-prompt", onInsert);
    onCleanup(() => window.removeEventListener("kern:insert-prompt", onInsert));
  });

  const contextUsage = createMemo(() => {
    const session = current();
    const items = timeline();
    let lastStep: { input: number; output: number } | undefined;
    for (let i = items.length - 1; i >= 0 && !lastStep; i--) {
      const parts = items[i].parts;
      for (let j = parts.length - 1; j >= 0; j--) {
        if (parts[j].tokens) {
          lastStep = parts[j].tokens;
          break;
        }
      }
    }
    const input = lastStep?.input ?? session?.tokens?.input ?? 0;
    const output = lastStep?.output ?? session?.tokens?.output ?? 0;
    const reasoning = session?.tokens?.reasoning ?? 0;
    const cacheRead = session?.tokens?.cacheRead ?? 0;
    const limit = currentModel()?.context || 128_000;
    return {
      input,
      output,
      reasoning,
      cacheRead,
      limit,
      cost: session?.cost ?? 0,
    };
  });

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
        notify(t("kern.attachmentLimit"), { tone: "error", timeout: 3000 });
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
        notify(t("kern.imageLimit"), { tone: "error", timeout: 2800 });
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

  const primaryAgents = () => agents().filter((agent) => agent.mode === "primary");
  const plusPop = useNativePopover(plusOpen, () => setPlusOpen(false));

  function cycleAgent() {
    const list = primaryAgents();
    if (list.length <= 1) {
      setPlusOpen((v) => !v);
      return;
    }
    const idx = list.findIndex((a) => a.name === composerAgent());
    const next = list[(idx + 1) % list.length];
    if (next) setComposerAgent(next.name);
  }

  return (
    <Show when={session()}>
      <div class="composer-wrap">
        <Show when={editingMessage()}>
          <div class="edit-banner">
            <Icon name="pencil" size={12} />
            <span>{t("kern.editingMessage")}</span>
            <button
              type="button"
              class="link-btn"
              onClick={() => {
                cancelEditMessage();
                update("");
              }}
            >
              {t("kern.composerCancel")}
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
                <span>{t("kern.recrafter")}</span>
                <span class="chip-sub">{t("kern.projectInventory")}</span>
                <button class="icon-btn" onClick={() => setRecrafter(false)} aria-label={t("kern.turnOffRecrafter")}>
                  <Icon name="x" size={10} />
                </button>
              </span>
            </Show>
            <For each={attachedFiles()}>
              {(file, idx) => (
                <span
                  class="attachment-chip composer-tag"
                  classList={{
                    "glass-armed":
                      armedDelete() &&
                      attachedImages().length === 0 &&
                      studioAttachments().length === 0 &&
                      idx() === attachedFiles().length - 1,
                  }}
                  title={`${file.name} · ${Math.ceil(file.bytes / 1024)} KB`}
                >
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
              {(image, idx) => (
                <span
                  class="attachment-chip composer-tag"
                  classList={{
                    "glass-armed":
                      armedDelete() &&
                      studioAttachments().length === 0 &&
                      idx() === attachedImages().length - 1,
                  }}
                  title={`${image.name} · ${Math.ceil(image.bytes / 1024)} KB`}
                >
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
              {(attachment, idx) => (
                <span
                  class="attachment-chip composer-tag"
                  classList={{
                    "glass-armed": armedDelete() && idx() === studioAttachments().length - 1,
                  }}
                  title={attachment.title}
                >
                  <Icon name="target" size={11} />
                  <span>{attachment.title}</span>
                  <Show when={attachment.selection?.sourceHint}>
                    {(hint) => (
                      <button
                        type="button"
                        class="studio-source-pill"
                        title={`Peek ${hint().path}:${hint().line} (${hint().reason})`}
                        onClick={() => openFilePeek(hint().path, hint().line)}
                      >
                        {hint().path.split("/").pop()}:{hint().line}
                      </button>
                    )}
                  </Show>
                  <button
                    class="icon-btn"
                    onClick={() => {
                      void removeStudioAttachment(attachment.id);
                    }}
                    aria-label={t("kern.removeAttachment")}
                  >
                    <Icon name="x" size={10} />
                  </button>
                </span>
              )}
            </For>
          </div>
        </Show>

        <Show when={queue().length > 0}>
          <div class="queue" aria-label={t("kern.queueLabel")}>
            <For each={queue().slice(0, 4)}>
              {(entry) => (
                <span class="queue-chip">
                  <Icon name="clock" size={12} />
                  <span>{entry.texts.join(" ")}</span>
                  <button
                    class="icon-btn"
                    title={t("kern.moveUp")}
                    aria-label={t("kern.moveUp")}
                    disabled={queue().findIndex((item) => item.id === entry.id) === 0}
                    onClick={() => void moveQueue(entry, queue().findIndex((item) => item.id === entry.id) - 1)}
                  >
                    <Icon name="chevron-up" size={11} />
                  </button>
                  <button
                    class="icon-btn"
                    title={t("kern.moveDown")}
                    aria-label={t("kern.moveDown")}
                    disabled={queue().findIndex((item) => item.id === entry.id) === queue().length - 1}
                    onClick={() => void moveQueue(entry, queue().findIndex((item) => item.id === entry.id) + 1)}
                  >
                    <Icon name="chevron-down" size={11} />
                  </button>
                  <button
                    class="icon-btn"
                    title={t("kern.edit")}
                    aria-label={t("kern.edit")}
                    onClick={() => void editQueue(entry)}
                  >
                    <Icon name="pencil" size={11} />
                  </button>
                  <button
                    class="icon-btn"
                    title={t("kern.sendNow")}
                    aria-label={t("kern.sendNow")}
                    onClick={() => void resumeQueue(entry)}
                  >
                    <Icon name="arrow-up" size={11} />
                  </button>
                  <button
                    class="icon-btn"
                    title={t("kern.remove")}
                    aria-label={t("kern.remove")}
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

        <Show when={plusPresence.mounted()}>
          <Show when={!SUPPORTS_POPOVER}>
            <div class="menu-scrim" data-state={plusPresence.phase()} onClick={() => setPlusOpen(false)} />
          </Show>
          <div
            ref={plusPop.ref}
            popover="manual"
            class="menu-popover composer-menu"
            data-state={plusPresence.phase()}
            role="menu"
            aria-label={t("kern.composerAddShort")}
            onToggle={plusPop.onToggle}
          >
            <button
              class="menu-row"
              role="menuitem"
              onClick={() => {
                setPlusOpen(false);
                fileInput?.click();
              }}
            >
              <Icon name="paperclip" size={15} />
              <span class="menu-row-copy"><b>{t("kern.attachTextFile")}</b><span>{t("kern.attachTextHint")}</span></span>
            </button>
            <button
              class="menu-row"
              role="menuitem"
              onClick={() => {
                setPlusOpen(false);
                imageInput?.click();
              }}
            >
              <Icon name="image" size={15} />
              <span class="menu-row-copy"><b>{t("kern.attachImage")}</b><span>{t("kern.attachImageHint")}</span></span>
            </button>
            <div class="menu-sep" />
            <div class="menu-head">{t("kern.agent")}</div>
            <For each={agents().filter((agent) => agent.mode === "primary")}>
              {(agent) => (
                <button
                  class="menu-row"
                  role="menuitemradio"
                  aria-checked={composerAgent() === agent.name}
                  classList={{ active: composerAgent() === agent.name }}
                  onClick={() => pickAgent(agent.name)}
                >
                  <Icon name="sparkles" size={15} />
                  <span class="menu-row-copy"><b>{agentDisplayLabel(agent.name)}</b><span>{agent.description}</span></span>
                  <Show when={composerAgent() === agent.name}>
                    <Icon name="check" size={14} />
                  </Show>
                </button>
              )}
            </For>
            <Show when={agents().filter((agent) => agent.mode === "primary").length === 0}>
              <button class="menu-row" role="menuitem" onClick={() => pickAgent("build")}>
                <Icon name="sparkles" size={15} />
                <span class="menu-row-copy"><b>{agentDisplayLabel("build")}</b></span>
              </button>
            </Show>
            <div class="menu-sep" />
            <button class="menu-row" role="menuitemcheckbox" aria-checked={recrafter()} onClick={() => { setRecrafter(!recrafter()); setPlusOpen(false); }}>
              <Icon name="scan-search" size={15} />
              <span class="menu-row-copy"><b>{t("kern.recrafter")}</b><span>{t("kern.inspectCraft")}</span></span>
              <span class="menu-switch" classList={{ on: recrafter() }} />
            </button>
            <button class="menu-row" role="menuitem" onClick={() => { setPlusOpen(false); openRe(current()?.directory); }}>
              <Icon name="scan-search" size={15} />
              <span class="menu-row-copy"><b>{t("kern.reWorkbench")}</b><span>{t("kern.openReAnalyzer")}</span></span>
            </button>
            <button class="menu-row" role="menuitem" onClick={selectStudio}>
              <Icon name="target" size={15} />
              <span class="menu-row-copy"><b>{t("kern.selectInStudio")}</b></span>
            </button>
            <button class="menu-row" role="menuitem" onClick={() => { setPlusOpen(false); openSettings("permissions"); }}>
              <Icon name="shield" size={15} />
              <span class="menu-row-copy"><b>{t("kern.permissions")}</b></span>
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
        <div class="composer" data-tour="composer">
          <label for="composer-input" class="visually-hidden">
            {t("kern.composerLabel")}
          </label>
          <div class="composer-grow-wrap" data-replicated-value={text() || " "}>
            <textarea
              ref={area}
              id="composer-input"
              rows={1}
              placeholder={
                readOnly()
                  ? t("kern.readonlyPlaceholder")
                  : editingMessage()
                    ? t("kern.editPlaceholder")
                    : recrafter()
                      ? t("kern.recrafterPlaceholder")
                      : t("kern.placeholder")
              }
              value={text()}
              disabled={readOnly()}
              onInput={(event) => {
                setArmedDelete(false);
                update(event.currentTarget.value);
              }}
              onKeyDown={(event) => {
                if (event.isComposing || event.keyCode === 229) return;
                if (event.key === "Backspace" && !text()) {
                  const studios = studioAttachments();
                  const imgs = attachedImages();
                  const files = attachedFiles();
                  if (studios.length > 0 || imgs.length > 0 || files.length > 0) {
                    if (!armedDelete()) {
                      setArmedDelete(true);
                      return;
                    }
                    setArmedDelete(false);
                    if (studios.length > 0) {
                      void removeStudioAttachment(studios[studios.length - 1].id);
                    } else if (imgs.length > 0) {
                      setAttachedImages((list) => list.slice(0, -1));
                    } else if (files.length > 0) {
                      setAttachedFiles((list) => list.slice(0, -1));
                    }
                    return;
                  }
                } else {
                  setArmedDelete(false);
                }
                if (event.key === "Enter" && !event.shiftKey) {
                  event.preventDefault();
                  submit();
                }
              }}
            />
          </div>
          <div class="composer-bar">
            <div class="composer-model-group" data-tour="model-agent">
              <button type="button" data-tour="model-picker" class="model-inline" onClick={(e) => openModelPicker(e.currentTarget)} title={t("kern.changeModel")}>
                <span class="model-inline-logo">
                  <BrandIcon name={brand()} size={13} color={color()} />
                </span>
                <span>{model()?.name ?? t("kern.chooseModel")}</span>
                <Icon name="chevron-down" size={11} />
              </button>
              <button
                type="button"
                data-tour="agent-pill"
                class="composer-agent-pill"
                onClick={cycleAgent}
                title={t("kern.agent")}
                aria-label={`${t("kern.agent")}: ${agentDisplayLabel(composerAgent())}`}
              >
                <span>{agentDisplayLabel(composerAgent())}</span>
              </button>
            </div>
            <button
              type="button"
              class="icon-btn composer-plus-anchor"
              on:click={() => setPlusOpen((value) => !value)}
              aria-label={t("kern.composerAdd")}
              aria-haspopup="menu"
              aria-expanded={plusOpen()}
            >
              <Icon name="plus" size={16} />
            </button>
            <span class="composer-spacer" />
            <ContextRing
              inputTokens={contextUsage().input}
              outputTokens={contextUsage().output}
              reasoningTokens={contextUsage().reasoning}
              cacheReadTokens={contextUsage().cacheRead}
              contextLimit={contextUsage().limit}
              cost={contextUsage().cost}
            />
            <Show when={readOnly()}>
              <button type="button" class="btn small" onClick={() => void adoptSession(session()!)}>
                {t("kern.composerAdopt")}
              </button>
            </Show>
            <Show when={busy()}>
              <button type="button" class="stop-btn" onClick={() => void stop()} title={t("kern.stopRun")}>
                <Icon name="square" size={12} /> {t("kern.composerStop")}
              </button>
            </Show>
            <span class="composer-hint">
              {busy() && text().trim() ? t("kern.queueHint") : t("kern.sendHint")}
            </span>
            <button
              ref={sendBtn}
              type="button"
              class="send-btn"
              onClick={submit}
              aria-label={busy() && text().trim() ? t("kern.queueMessage") : t("kern.send")}
              disabled={readOnly() || (!text().trim() && attachedFiles().length === 0 && attachedImages().length === 0)}
            >
              <Icon name={busy() && text().trim() ? "plus" : "arrow-up"} size={16} class="icon-nudge-up" />
            </button>
          </div>
        </div>
      </div>
    </Show>
  );
}
