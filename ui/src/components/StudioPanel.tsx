import { createEffect, createSignal, For, onCleanup, onMount, Show } from "solid-js";
import {
  studioApi,
  type FileChange,
  type Session,
  type StudioAnnotation,
  type StudioInfo,
} from "../api";
import type { T } from "../i18n";

type Props = {
  t: T;
  session: Session;
};

export default function StudioPanel(props: Props) {
  const [studio, setStudio] = createSignal<StudioInfo | null>(null);
  const [annotations, setAnnotations] = createSignal<StudioAnnotation[]>([]);
  const [selection, setSelection] = createSignal<StudioInfo["selection"]>(null);
  const [note, setNote] = createSignal("");
  const [changes, setChanges] = createSignal<FileChange[] | null>(null);
  const [error, setError] = createSignal("");
  const [starting, setStarting] = createSignal(false);
  const [armed, setArmed] = createSignal(false);
  const [command, setCommand] = createSignal("");
  const [port, setPort] = createSignal("");
  let frame: HTMLIFrameElement | undefined;

  onMount(() => {
    const handler = (event: MessageEvent) => {
      const data = event.data;
      if (!data || data.type !== "rcode-selection") return;
      const current = studio();
      if (!current || data.token !== current.token) return;
      const payload = {
        url: data.url,
        viewport: data.viewport,
        element: data.element,
        time: Date.now(),
      };
      setSelection(payload);
      void studioApi
        .selection(props.session.id, payload)
        .catch((cause) => setError(String(cause)));
    };
    window.addEventListener("message", handler);
    onCleanup(() => window.removeEventListener("message", handler));
  });

  createEffect(() => {
    const id = props.session.id;
    setStudio(null);
    setChanges(null);
    setError("");
    setSelection(null);
    void studioApi
      .get(id)
      .then((info) => {
        setStudio(info);
        setAnnotations(info.annotations);
        setSelection(info.selection ?? null);
      })
      .catch(() => undefined);
  });

  async function start() {
    setStarting(true);
    setError("");
    try {
      const info = await studioApi.start(props.session.id, {
        command: command().trim() || undefined,
        port: port().trim() ? Number(port().trim()) : undefined,
      });
      setStudio(info);
      setAnnotations(info.annotations);
    } catch (cause) {
      setError(String(cause));
    } finally {
      setStarting(false);
    }
  }

  async function stop() {
    await studioApi.stop(props.session.id).catch(() => undefined);
    setStudio(null);
    setChanges(null);
  }

  async function annotate() {
    if (!note().trim()) return;
    try {
      const annotation = await studioApi.annotate(props.session.id, note().trim());
      setAnnotations((list) => [...list, annotation]);
      setNote("");
    } catch (cause) {
      setError(String(cause));
    }
  }

  async function loadDiff() {
    try {
      setChanges(await studioApi.diff(props.session.id));
    } catch (cause) {
      setError(String(cause));
    }
  }

  async function merge() {
    if (!armed()) {
      setArmed(true);
      return;
    }
    setArmed(false);
    try {
      const result = await studioApi.merge(props.session.id, true);
      setChanges(result.changes);
    } catch (cause) {
      setError(String(cause));
    }
  }

  return (
    <aside class="studio">
      <header class="studio-head">
        <div>
          <p class="micro">STUDIO</p>
          <p class="studio-sub">Copie isolée · preview · merge confirmé</p>
        </div>
        <Show
          when={studio()}
          fallback={
            <button class="btn ghost small" disabled={starting()} onClick={() => void start()}>
              {starting() ? "…" : "Ouvrir"}
            </button>
          }
        >
          <button class="btn ghost small" onClick={() => void stop()}>
            Fermer
          </button>
        </Show>
      </header>

      <Show when={error()}>
        <p class="studio-error" role="alert">
          {error()}
        </p>
      </Show>

      <Show
        when={studio()}
        fallback={
          <div class="studio-empty">
            <p class="micro faint">
              Studio copie le projet, sert la preview sur loopback et n'écrit dans la source
              qu'après confirmation.
            </p>
            <details class="studio-advanced">
              <summary class="micro">SERVEUR DE DEV (OPTIONNEL)</summary>
              <p class="micro faint">
                Si le projet a un serveur de dev, indiquez la commande et son port. Sans cela,
                Studio sert les fichiers statiques.
              </p>
              <input
                class="input"
                placeholder="npm run dev"
                value={command()}
                onInput={(event) => setCommand(event.currentTarget.value)}
              />
              <input
                class="input"
                placeholder="5173"
                inputmode="numeric"
                value={port()}
                onInput={(event) => setPort(event.currentTarget.value)}
              />
            </details>
          </div>
        }
      >
        {(info) => (
          <>
            <div class="studio-frame-wrap">
              <iframe
                ref={frame}
                class="studio-frame"
                title="Studio preview"
                src={info().previewUrl}
                sandbox="allow-scripts allow-same-origin allow-forms allow-popups"
                referrerpolicy="no-referrer"
              />
            </div>
            <p class="micro faint studio-workspace" title={info().workspace}>
              {info().workspace}
            </p>

            <div class="studio-block">
              <p class="micro">SÉLECTION</p>
              <Show
                when={selection()}
                fallback={<p class="micro faint">Cliquez un élément dans la preview.</p>}
              >
                <p class="studio-selection">
                  {selection()?.summary ??
                    `${selection()?.element?.tag ?? "element"} · ${selection()?.element?.text ?? ""}`}
                </p>
              </Show>
              <textarea
                class="studio-note"
                rows={2}
                placeholder="Décrire le changement attendu…"
                value={note()}
                onInput={(event) => setNote(event.currentTarget.value)}
              />
              <div class="studio-actions">
                <button class="btn ghost small" onClick={() => void annotate()}>
                  Annoter
                </button>
                <button class="btn ghost small" onClick={() => void loadDiff()}>
                  Voir le diff
                </button>
                <button
                  class="btn small"
                  classList={{ danger: armed() }}
                  onClick={() => void merge()}
                >
                  {armed() ? "Confirmer le merge" : "Merger"}
                </button>
              </div>
              <Show when={annotations().length > 0}>
                <ul class="studio-annotations">
                  <For each={annotations()}>
                    {(annotation) => (
                      <li>
                        <span class="micro faint">{annotation.priority}</span>
                        <span>{annotation.note}</span>
                      </li>
                    )}
                  </For>
                </ul>
              </Show>
            </div>

            <Show when={changes()}>
              {(list) => (
                <div class="studio-block studio-diff">
                  <div class="section-head">
                    <p class="micro">DIFF · {list().length}</p>
                    <Show when={list().length === 0}>
                      <span class="micro faint">AUCUN CHANGEMENT</span>
                    </Show>
                  </div>
                  <For each={list()}>
                    {(change) => (
                      <details class="studio-file">
                        <summary>
                          <span class="micro">{change.kind}</span> {change.path}
                        </summary>
                        <Show
                          when={!change.binary}
                          fallback={<p class="micro faint">(binaire)</p>}
                        >
                          <pre>{change.diff}</pre>
                        </Show>
                      </details>
                    )}
                  </For>
                </div>
              )}
            </Show>
          </>
        )}
      </Show>
    </aside>
  );
}
