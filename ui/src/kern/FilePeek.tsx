import { For, Show, createEffect, createSignal, onCleanup } from "solid-js";
import { api, type WorkspaceFileContent } from "../api";
import { createPresence } from "./effects";
import { Icon } from "./icons";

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

  createEffect(() => {
    if (!props.target) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        props.onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    onCleanup(() => window.removeEventListener("keydown", onKey));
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

  return (
    <Show when={presence.mounted() && presence.value()}>
      {(target) => (
        <div class="scrim" data-state={presence.phase()} onClick={() => props.onClose()}>
          <div
            class="file-peek glass-surface-pop"
            data-state={presence.phase()}
            role="dialog"
            aria-label="Quick file preview"
            onClick={(event) => event.stopPropagation()}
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
                  {copied() ? "Copied" : "Copy path"}
                </button>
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
                    Git
                  </button>
                </Show>
                <button type="button" class="icon-btn" aria-label="Close file preview" onClick={() => props.onClose()}>
                  <Icon name="close" size={14} />
                </button>
              </div>
            </div>

            <div class="file-peek-body">
              <Show when={loading()}>
                <p class="file-peek-empty">Reading workspace file…</p>
              </Show>
              <Show when={err()}>
                <p class="file-peek-empty danger">{err()}</p>
              </Show>
              <Show when={!loading() && !err() && data()}>
                {(file) => (
                  <Show
                    when={!file().binary}
                    fallback={<p class="file-peek-empty">Binary file ({file().size} bytes) — preview skipped.</p>}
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
                    Lines {file().startLine}–{file().endLine} of {file().totalLines}
                    {file().truncated ? " · truncated preview" : ""}
                  </span>
                  <kbd class="kbd">Esc</kbd>
                </div>
              )}
            </Show>
          </div>
        </div>
      )}
    </Show>
  );
}
