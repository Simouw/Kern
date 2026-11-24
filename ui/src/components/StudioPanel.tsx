import { createEffect, createSignal, For, onCleanup, onMount, Show } from "solid-js";
import {
  studioApi,
  type RecrafterReport,
  type Selection,
  type Session,
  type StudioAttachment,
  type StudioInfo,
} from "../api";
import type { T } from "../i18n";
import { notify } from "../toast";
import { onStudioCommand } from "../studioBus";
import { Icon } from "../kern/icons";

type Props = {
  t: T;
  session: Session;
  focus: boolean;
  chatVisible: boolean;
  onToggleFocus: () => void;
  onToggleChat: () => void;
  onClose: () => void;
  onAttachmentsChanged?: () => void;
  onAttachmentCountChange?: (count: number) => void;
};

type Tab = "design" | "recrafter";

export default function StudioPanel(props: Props) {
  const [studio, setStudio] = createSignal<StudioInfo | null>(null);
  const [tab, setTab] = createSignal<Tab>("design");
  const [error, setError] = createSignal("");
  const [starting, setStarting] = createSignal(false);
  const [command, setCommand] = createSignal("");
  const [port, setPort] = createSignal("");
  const [upstreamUrl, setUpstreamUrl] = createSignal("");
  const [report, setReport] = createSignal<RecrafterReport | null>(null);
  const [preview, setPreview] = createSignal<{ ok: boolean; status: number; message: string } | null>(null);
  const [selectMode, setSelectMode] = createSignal(false);
  let frame: HTMLIFrameElement | undefined;

  const attachments = () => studio()?.attachments ?? [];

  createEffect(() => props.onAttachmentCountChange?.(attachments().length));

  function message(event: MessageEvent) {
    const data = event.data;
    const current = studio();
    if (!data || !current) return;
    if (data.type === "rcode-inspect-toggle" && data.token === current.token) {
      toggleSelectMode();
      return;
    }
    if (data.type === "rcode-comment-save" && data.token === current.token) {
      const body = String(data.body ?? "").trim();
      if (!body) return;
      const selection = (data.selection ?? null) as Selection | null;
      void (async () => {
        try {
          const existing = current.attachments.find(
            (attachment) =>
              attachment.kind === "comment" &&
              selection?.selector &&
              attachment.selection?.selector === selection.selector,
          );
          if (data.id || existing) {
            await studioApi.updateAttachment(
              props.session.id,
              String(data.id ?? existing!.id),
              body,
            );
          } else {
            await studioApi.attach(props.session.id, {
              kind: "comment",
              body,
              selection: selection ?? undefined,
              url: selection?.url,
            });
          }
          await refresh();
          sendAnnotations();
          props.onAttachmentsChanged?.();
          notify(props.t("studio.attached"), { tone: "success", timeout: 2200 });
        } catch (cause) {
          setError(String(cause));
        }
      })();
      return;
    }
    if (data.type === "rcode-comment-delete" && data.token === current.token) {
      void removeAttachment({ id: String(data.id) } as StudioAttachment);
      return;
    }
    if (data.type !== "rcode-selection" || data.token !== current.token) return;
    const payload = {
      url: data.url,
      viewport: data.viewport,
      element: data.element,
      selector: data.selector ?? null,
      rect: data.rect ?? null,
      time: Date.now(),
    };
    setStudio((info) => (info ? { ...info, selection: payload } : info));
    void studioApi.selection(props.session.id, payload).catch((cause) => setError(String(cause)));
  }

  function shortcut(event: KeyboardEvent) {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "i" && studio()) {
      event.preventDefault();
      toggleSelectMode();
    }
  }

  onMount(() => {
    window.addEventListener("message", message);
    window.addEventListener("keydown", shortcut);
    const syncAttachments = () => void refresh();
    window.addEventListener("rcode:studio-attachments-changed", syncAttachments);
    onCleanup(() => window.removeEventListener("rcode:studio-attachments-changed", syncAttachments));
  });
  onCleanup(() => {
    window.removeEventListener("message", message);
    window.removeEventListener("keydown", shortcut);
    document.documentElement.style.cursor = "";
  });

  createEffect(() => {
    const id = props.session.id;
    if (!id) return;
    setStudio(null);
    setReport(null);
    setError("");
    setSelectMode(false);
    void studioApi
      .get(id)
      .then((info) => setStudio(info))
      .catch(() => undefined);
  });

  async function refresh() {
    try {
      setStudio(await studioApi.get(props.session.id));
      queueMicrotask(sendAnnotations);
    } catch {
      /* stopped */
    }
  }

  function sendAnnotations() {
    const info = studio();
    if (!info || !frame?.contentWindow) return;
    const annotations = info.attachments
      .filter((attachment) => attachment.kind === "comment")
      .map((attachment) => ({
        id: attachment.id,
        body: attachment.body,
        selector: attachment.selection?.selector ?? null,
        rect: attachment.selection?.rect ?? attachment.selection?.element?.box ?? null,
        selection: attachment.selection ?? null,
      }));
    frame.contentWindow.postMessage(
      { type: "rcode-annotations", token: info.token, annotations },
      "*",
    );
  }

  function sendSelectMode(enabled: boolean) {
    frame?.contentWindow?.postMessage({ type: "rcode-inspect", enabled }, "*");
    document.documentElement.style.cursor = enabled ? "crosshair" : "";
  }

  function toggleSelectMode() {
    const next = !selectMode();
    setSelectMode(next);
    sendSelectMode(next);
  }

  async function checkPreview() {
    try {
      setPreview(await studioApi.previewStatus(props.session.id));
    } catch (cause) {
      setPreview({ ok: false, status: 0, message: String(cause) });
    }
  }

  createEffect(() => {
    const url = studio()?.previewUrl;
    if (url) void checkPreview();
    else setPreview(null);
  });

  async function start() {
    setStarting(true);
    setError("");
    try {
      const info = await studioApi.start(props.session.id, {
        command: command().trim() || undefined,
        port: port().trim() ? Number(port().trim()) : undefined,
        upstream: upstreamUrl().trim() || undefined,
      });
      setStudio(info);
      setSelectMode(false);
      await checkPreview();
      props.onAttachmentsChanged?.();
    } catch (cause) {
      setError(String(cause));
    } finally {
      setStarting(false);
    }
  }

  async function stop() {
    await studioApi.stop(props.session.id).catch(() => undefined);
    setStudio(null);
    setReport(null);
    setSelectMode(false);
  }

  async function removeAttachment(attachment: StudioAttachment) {
    try {
      await studioApi.removeAttachment(props.session.id, attachment.id);
    } catch (cause) {
      setError(String(cause));
    }
    await refresh();
    props.onAttachmentsChanged?.();
  }

  async function scan() {
    setError("");
    try {
      setReport(await studioApi.recrafter(props.session.id));
    } catch (cause) {
      setError(String(cause));
    }
  }

  function useDetectedCommand() {
    const dev = report()?.scripts.dev;
    if (!dev) return;
    setCommand(dev);
    setTab("design");
    notify(props.t("studio.commandReady"), { tone: "info" });
  }

  // The Studio rail outside this panel is the only place preview controls live;
  // it publishes intents that are applied here, where the state actually is.
  onMount(() => {
    const off = onStudioCommand((command) => {
      if (!studio() && command !== "start") return;
      switch (command) {
        case "toggle-select":
          toggleSelectMode();
          break;
        case "refresh":
          if (frame && studio()) frame.src = studio()!.previewUrl;
          void checkPreview();
          break;
        case "open-tab": {
          const url = studio()?.previewUrl;
          if (url) window.open(url, "_blank", "noopener,noreferrer");
          break;
        }
        case "toggle-chat":
          props.onToggleChat();
          break;
        case "toggle-focus":
          props.onToggleFocus();
          break;
        case "analyze":
          setTab("recrafter");
          void scan();
          break;
        case "stop":
          void stop();
          break;
        default:
          break;
      }
    });
    onCleanup(off);
  });

  return (
    <aside class="studio" classList={{ focus: props.focus }}>
      <header class="studio-head">
        <div class="studio-head-copy">
          <p class="micro">STUDIO</p>
          <p class="studio-sub">
            {studio() ? `${props.t("studio.live")} · ${studio()!.source}` : props.t("studio.subtitle")}
          </p>
        </div>
        <div class="studio-head-actions">
          <Show when={studio()}>
            <span class="studio-state micro faint" classList={{ ok: preview()?.ok !== false }}>
              {preview()?.ok === false ? props.t("studio.previewUnavailable") : props.t("studio.previewLive")}
            </span>
          </Show>
          <button
            class="icon-btn"
            classList={{ active: props.chatVisible }}
            title={props.chatVisible ? props.t("studio.hideChat") : props.t("studio.showChat")}
            aria-label={props.chatVisible ? props.t("studio.hideChat") : props.t("studio.showChat")}
            aria-pressed={props.chatVisible}
            onClick={props.onToggleChat}
          >
            <Icon name={props.chatVisible ? "panel-left" : "chat"} size={15} />
            <Show when={attachments().length > 0}>
              <span class="studio-count">{attachments().length}</span>
            </Show>
          </button>
          <button class="icon-btn" title={props.t("studio.close")} aria-label={props.t("studio.close")} onClick={props.onClose}>
            <Icon name="close" size={16} />
          </button>
        </div>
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
            <div class="studio-empty-mark" aria-hidden="true">
              <Icon name="columns" size={22} />
            </div>
            <h2>{props.t("studio.design")}</h2>
            <p class="studio-copy">{props.t("studio.emptyHint")}</p>
            <button class="btn primary" disabled={starting()} onClick={() => void start()}>
              <Icon name="play" size={14} />
              {starting() ? props.t("studio.starting") : props.t("studio.start")}
            </button>
            <details class="studio-advanced">
              <summary class="micro">{props.t("studio.advanced")}</summary>
              <p class="studio-copy">{props.t("studio.advancedHint")}</p>
              <label class="studio-field">
                <span class="micro">{props.t("studio.command")}</span>
                <input
                  class="input"
                  placeholder="npm run dev"
                  value={command()}
                  onInput={(event) => setCommand(event.currentTarget.value)}
                />
              </label>
              <label class="studio-field">
                <span class="micro">{props.t("studio.port")}</span>
                <input
                  class="input"
                  placeholder="5173"
                  inputmode="numeric"
                  value={port()}
                  onInput={(event) => setPort(event.currentTarget.value)}
                />
              </label>
              <label class="studio-field">
                <span class="micro">{props.t("studio.upstream")}</span>
                <input
                  class="input"
                  placeholder="http://localhost:5173"
                  value={upstreamUrl()}
                  onInput={(event) => setUpstreamUrl(event.currentTarget.value)}
                />
              </label>
            </details>
          </div>
        }
      >
        {(info) => (
          <>
            <nav class="studio-tabs" role="tablist">
              <button
                class="studio-tab"
                classList={{ active: tab() === "design" }}
                onClick={() => setTab("design")}
              >
                {props.t("studio.design")}
              </button>
              <Show when={!props.focus}>
                <button
                  class="studio-tab"
                  classList={{ active: tab() === "recrafter" }}
                  onClick={() => setTab("recrafter")}
                >
                  {props.t("studio.recrafter")}
                </button>
              </Show>
              <span class="studio-status micro faint">
                <span class="status-dot" classList={{ ok: preview()?.ok !== false }} />
                {preview()?.ok === false ? props.t("studio.previewUnavailable") : props.t("studio.previewLive")}
              </span>
            </nav>

            <div class="studio-frame-wrap" classList={{ "studio-hidden": tab() !== "design" }}>
              <iframe
                ref={frame}
                class="studio-frame"
                title="Studio live"
                src={info().previewUrl}
                sandbox="allow-scripts allow-same-origin allow-forms allow-popups"
                referrerpolicy="no-referrer"
                onLoad={() => {
                  sendSelectMode(selectMode());
                  sendAnnotations();
                }}
              />
              <Show when={preview() && !preview()!.ok}>
                <div class="preview-error">
                  <p class="micro">{props.t("studio.previewUnavailable")}</p>
                  <p class="micro faint">
                    HTTP {preview()!.status} · {preview()!.message || "aucune page"}
                  </p>
                  <p class="micro faint">{props.t("studio.previewHelp")}</p>
                  <button class="btn ghost small" onClick={() => void checkPreview()}>
                    {props.t("studio.previewRetry")}
                  </button>
                </div>
              </Show>
            </div>
            <Show when={tab() === "design" && !props.focus}>
              <p class="studio-hint micro faint">
                {selectMode() ? props.t("studio.hintActive") : props.t("studio.hintIdle")}
                {" · "}
                {attachments().length} {props.t("studio.annotations")}
              </p>
            </Show>

            <Show when={tab() === "recrafter"}>
              <div class="studio-block">
                <div class="section-head">
                  <p class="micro">RECRAFTER</p>
                  <button class="btn ghost small" onClick={() => void scan()}>
                    {props.t("studio.analyze")}
                  </button>
                </div>
                <p class="studio-copy">
                  Read-only inventory: framework, scripts, routes and components. The project is never executed.
                </p>
                <Show when={report()} fallback={<p class="micro faint">{props.t("studio.noReport")}</p>}>
                  {(value) => (
                    <div class="recrafter">
                      <p class="studio-selection">
                        {value().name ?? "projet"} · {value().frameworks.join(", ") || "web"} · {value().packageManager}
                      </p>
                      <dl class="recrafter-grid">
                        <div>
                          <dt class="micro faint">{props.t("studio.routes")}</dt>
                          <dd>{value().routes.length}</dd>
                        </div>
                        <div>
                          <dt class="micro faint">{props.t("studio.components")}</dt>
                          <dd>{value().components.length}</dd>
                        </div>
                        <div>
                          <dt class="micro faint">{props.t("studio.files")}</dt>
                          <dd>{value().sourceFiles}</dd>
                        </div>
                        <div>
                          <dt class="micro faint">{props.t("studio.assets")}</dt>
                          <dd>{value().assets}</dd>
                        </div>
                      </dl>
                      <Show when={value().scripts.dev}>
                        <div class="recrafter-command">
                          <code>{value().scripts.dev}</code>
                          <button class="btn ghost small" onClick={useDetectedCommand}>
                            {props.t("studio.useCommand")}
                          </button>
                        </div>
                      </Show>
                      <Show when={value().routes.length > 0}>
                        <p class="micro faint">{props.t("studio.routes")}</p>
                        <ul class="studio-annotations">
                          <For each={value().routes.slice(0, 12)}>
                            {(route) => <li><span>{route}</span></li>}
                          </For>
                        </ul>
                      </Show>
                      <Show when={value().notes.length > 0}>
                        <ul class="studio-annotations">
                          <For each={value().notes}>{(item) => <li><span>{item}</span></li>}</For>
                        </ul>
                      </Show>
                    </div>
                  )}
                </Show>
              </div>
            </Show>
          </>
        )}
      </Show>
    </aside>
  );
}
