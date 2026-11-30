import { For, Show, createEffect, createSignal } from "solid-js";
import { api, type WorkspaceFileContent } from "../api";
import { createPresence } from "./effects";
import { Icon } from "./icons";
import { t } from "./store";
import { useModalDialog } from "./topLayer";

export type FilePeekTarget = {
  path: string;
  line?: number;
  sessionId?: string;
  directory?: string;
};

/**
 * Lightweight Onlook-inspired quick file preview overlay triggered from
 * touched-file chips, Studio source hints, or ⌘K Spotlight without leaving chat.
 */
export default function FilePeek(props: {
  target: FilePeekTarget | null;
  onClose: () => void;
  onMention?: (refText: string) => void;
  onOpenGit?: () => void;
}) {
  const [data, setData] = createSignal<WorkspaceFileContent | null>(null);
  const [loading, setLoading] = createSignal(false);
  const [err, setErr] = createSignal("");
  const [copied, setCopied] = createSignal(false);

  createEffect(() => {
    const t = props.target;
    if (!t) {
      setData(null);
      setErr("");
      return;
    }
    setLoading(true);
    setErr("");
    void api
      .workspaceFile({
        path: t.path,
        line: t.line,
        sessionId: t.sessionId,
        directory: t.directory,
        maxLines: 220,
      })
      .then((res) => setData(res))
      .catch((error) => setErr(error instanceof Error ? error.message : String(error)))
      .finally(() => setLoading(false));
  });

  const lines = () => (data()?.content ? data()!.content.split("\n") : []);

  async function copyRef() {
    const t = props.target;
    if (!t) return;
    const ref = t.line ? `${data()?.path ?? t.path}:${t.line}` : data()?.path ?? t.path;
    await navigator.clipboard?.writeText(ref).catch(() => {});
    setCopied(true);
    window.setTimeout(() => setCopied(false), 1400);
  }

  const presence = createPresence(() => props.target, 180);
  const modal = useModalDialog(() => Boolean(props.target), props.onClose);

  return (
    <Show when={presence.mounted() && presence.value()}>
      {(target) => (
        <dialog
          ref={modal.ref}
          class="kern-modal file-peek glass-surface-pop"
          data-state={presence.phase()}
          aria-label={t("kern.quickPreview")}
          onCancel={modal.onCancel}
          onClose={modal.onClose}
          onPointerDown={modal.onPointerDown}
          onPointerUp={modal.onPointerUp}
        >
          <div class="file-peek-head">
            <div class="file-peek-title">
              <Icon name="code" size={14} />
              <span class="mono">{data()?.path ?? target().path}</span>
              <Show when={target().line}>
                <span class="file-peek-line-tag">L{target().line}</span>
              </Show>
            </div>
            <div class="file-peek-actions">
              <button type="button" class="btn ghost small" onClick={() => void copyRef()}>
                <Icon name={copied() ? "check" : "copy"} size={12} />
                {copied() ? t("common.copied") : t("kern.copyPath")}
              </button>
              <span class="visually-hidden" role="status">{copied() ? t("common.copied") : ""}</span>
              <Show when={props.onMention}>
                <button
                  type="button"
                  class="btn small"
                  onClick={() => {
                    const p = data()?.path ?? target().path;
                    props.onMention?.(target().line ? `@${p}:${target().line}` : `@${p}`);
                    props.onClose();
                  }}
                >
                  <Icon name="plus" size={12} /> Mention
                </button>
              </Show>
              <Show when={props.onOpenGit}>
                <button
                  type="button"
                  class="btn ghost small"
                  onClick={() => {
                    props.onOpenGit?.();
                    props.onClose();
                  }}
                >
                  {t("kern.git")}
                </button>
              </Show>
              <button type="button" class="icon-btn" aria-label={t("kern.closePreview")} onClick={() => props.onClose()}>
                <Icon name="close" size={14} />
              </button>
            </div>
          </div>

          <div class="file-peek-body">
            <Show when={loading()}>
              <p class="file-peek-empty">{t("kern.readingFile")}</p>
            </Show>
            <Show when={err()}>
              <p class="file-peek-empty danger">{err()}</p>
            </Show>
            <Show when={!loading() && !err() && data()}>
              {(file) => (
                <Show
                  when={!file().binary}
                  fallback={<p class="file-peek-empty">Binary file ({file().size} bytes)</p>}
                >
                  <div class="file-peek-code">
                    <For each={lines()}>
                      {(lineText, idx) => {
                        const lineNo = file().startLine + idx();
                        const active = () => target().line === lineNo;
                        return (
                          <div class="file-peek-row" classList={{ focus: active() }}>
                            <span class="file-peek-ln">{lineNo}</span>
                            <code class="file-peek-text">{lineText || " "}</code>
                          </div>
                        );
                      }}
                    </For>
                  </div>
                </Show>
              )}
            </Show>
          </div>

          <Show when={data()}>
            {(file) => (
              <div class="file-peek-foot">
                <span>
                  L{file().startLine}–{file().endLine} / {file().totalLines}
                </span>
                <kbd class="kbd">Esc</kbd>
              </div>
            )}
          </Show>
        </dialog>
      )}
    </Show>
  );
}
