import { createEffect, createSignal, onCleanup, onMount, Show } from "solid-js";
import {
  studioApi,
  type Selection,
  type Session,
  type StudioAttachment,
  type StudioInfo,
} from "../api";
import type { T } from "../i18n";
import { notify } from "../toast";
import { onStudioCommand } from "../studioBus";
import { Icon } from "../kern/icons";
import { activeTourId } from "../kern/tour/TourController";
import { tourStudioDemoMode } from "../kern/tour/tourSignals";
import { lang, openFilePeek, studioCompat, studioPreviewTick } from "../kern/store";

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

export default function StudioPanel(props: Props) {
  const [studio, setStudio] = createSignal<StudioInfo | null>(null);
  const [error, setError] = createSignal("");
  const [starting, setStarting] = createSignal(false);
  const [command, setCommand] = createSignal("");
  const [port, setPort] = createSignal("");
  const [upstreamUrl, setUpstreamUrl] = createSignal("");
  const [preview, setPreview] = createSignal<{ ok: boolean; status: number; message: string } | null>(null);
  const [selectMode, setSelectMode] = createSignal(false);
  const [viewportMode, setViewportMode] = createSignal<"desktop" | "tablet" | "mobile">("desktop");
  const [autoStartedFor, setAutoStartedFor] = createSignal<string | null>(null);
  const [liveUpdated, setLiveUpdated] = createSignal(false);
  const [demoPinned, setDemoPinned] = createSignal("");
  let frame: HTMLIFrameElement | undefined;
  let lastPreviewTick = 0;

  const attachments = () => studio()?.attachments ?? [];
  const demoPreviewActive = () => !studio() && tourStudioDemoMode() === "preview";

  createEffect(() => {
    if (!demoPreviewActive()) setDemoPinned("");
  });

  function previewUrl(base: string) {
    const url = new URL(base);
    url.searchParams.set("lang", lang());
    return url.toString();
  }

  createEffect(() => props.onAttachmentCountChange?.(attachments().length));

  function message(event: MessageEvent) {
    const data = event.data;
    const current = studio();
    if (!data || !current) return;
    if (data.type === "kern-inspect-toggle" && data.token === current.token) {
      toggleSelectMode();
      return;
    }
    if (data.type === "kern-comment-save" && data.token === current.token) {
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
    if (data.type === "kern-comment-delete" && data.token === current.token) {
      void removeAttachment({ id: String(data.id) } as StudioAttachment);
      return;
    }
    if (data.type !== "kern-selection" || data.token !== current.token) return;
    const payload = {
      url: data.url,
      viewport: data.viewport,
      element: data.element,
      selector: data.selector ?? null,
      rect: data.rect ?? null,
      time: Date.now(),
    };
    setStudio((info) => (info ? { ...info, selection: payload } : info));
    void studioApi
      .selection(props.session.id, payload)
      .then((resolved) => {
        setStudio((info) => (info ? { ...info, selection: resolved } : info));
      })
      .catch((cause) => setError(String(cause)));
  }

  function shortcut(event: KeyboardEvent) {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "i" && (studio() || demoPreviewActive())) {
      event.preventDefault();
      toggleSelectMode();
    }
  }

  onMount(() => {
    window.addEventListener("message", message);
    window.addEventListener("keydown", shortcut);
    const syncAttachments = () => void refresh();
    window.addEventListener("kern:studio-attachments-changed", syncAttachments);
    onCleanup(() => window.removeEventListener("kern:studio-attachments-changed", syncAttachments));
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
    setError("");
    setSelectMode(false);
    setLiveUpdated(false);
    void studioApi
      .get(id)
      .then((info) => setStudio(info))
      .catch(async () => {
        const compat = studioCompat();
        if (compat?.devCommand && !command()) setCommand(compat.devCommand);
        if (compat?.defaultPort && !port()) setPort(String(compat.defaultPort));
        if (!activeTourId() && compat?.hasStaticPreview && autoStartedFor() !== id) {
          setAutoStartedFor(id);
          await start();
        }
      });
  });

  createEffect(() => {
    const tick = studioPreviewTick();
    if (tick > 0 && tick !== lastPreviewTick && studio() && frame) {
      lastPreviewTick = tick;
      const next = new URL(previewUrl(studio()!.previewUrl));
      next.searchParams.set("_ts", String(tick));
      frame.src = next.toString();
      void checkPreview();
      setLiveUpdated(true);
      const timer = window.setTimeout(() => setLiveUpdated(false), 3200);
      onCleanup(() => window.clearTimeout(timer));
    }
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
      { type: "kern-annotations", token: info.token, annotations },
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
    if (!props.session.id) {
      notify(props.t("studio.tourDemoNeedProject"), { tone: "info", timeout: 2200 });
      return;
    }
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

  onMount(() => {
    const off = onStudioCommand((command) => {
      if (!studio() && command !== "start") return;
      switch (command) {
        case "toggle-select":
          toggleSelectMode();
          break;
        case "refresh":
          if (frame && studio()) frame.src = previewUrl(studio()!.previewUrl);
          void checkPreview();
          break;
        case "toggle-chat":
          props.onToggleChat();
          break;
        case "toggle-focus":
          props.onToggleFocus();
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
    <aside class="studio" data-tour="studio-panel" classList={{ focus: props.focus }}>
      <header class="studio-head" data-tour="studio-head">
        <div class="studio-head-copy">
          <p class="studio-title-label">
            {props.t("kern.studioLabel")}
            <Show when={liveUpdated()}>
              <span class="studio-updated-badge">{props.t("studio.updated")}</span>
            </Show>
          </p>
          <p class="studio-sub">
            {studio()
              ? `${props.t("studio.live")} · ${studio()!.source}`
              : demoPreviewActive()
                ? `${props.t("studio.live")} · http://localhost:5173`
                : studioCompat()?.frameworks.length
                  ? props.t("studio.detectedFrameworks", { list: studioCompat()!.frameworks.join(", ") })
                  : props.t("studio.subtitle")}
          </p>
        </div>
        <div class="studio-head-actions" data-tour="studio-toolbar">
          <Show when={studio() || demoPreviewActive()}>
            <button
              class="btn tiny preview-select-btn"
              classList={{ active: selectMode() }}
              title={props.t("studio.pickElement")}
              onClick={toggleSelectMode}
            >
              <Icon name="target" size={12} /> {selectMode() ? props.t("studio.selecting") : props.t("studio.select")}
            </button>
            <div class="preview-vp-group" role="group" aria-label={props.t("studio.viewport")}>
              <button
                type="button"
                class="preview-vp-btn"
                classList={{ active: viewportMode() === "desktop" }}
                onClick={() => setViewportMode("desktop")}
                title={props.t("studio.desktop")}
              >
                {props.t("studio.fullViewport")}
              </button>
              <button
                type="button"
                class="preview-vp-btn"
                classList={{ active: viewportMode() === "tablet" }}
                onClick={() => setViewportMode("tablet")}
                title={props.t("studio.tablet")}
              >
                768
              </button>
              <button
                type="button"
                class="preview-vp-btn"
                classList={{ active: viewportMode() === "mobile" }}
                onClick={() => setViewportMode("mobile")}
                title={props.t("studio.mobile")}
              >
                390
              </button>
            </div>
            <button
              class="icon-btn"
              title={props.t("studio.refresh")}
              aria-label={props.t("studio.refresh")}
              onClick={() => {
                if (frame && studio()) frame.src = previewUrl(studio()!.previewUrl);
                if (studio()) void checkPreview();
              }}
            >
              <Icon name="refresh" size={14} />
            </button>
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
          <Show
            when={demoPreviewActive()}
            fallback={
              <div class="studio-empty" data-tour="studio-launch">
                <div class="studio-empty-mark" aria-hidden="true">
                  <Icon name="columns" size={22} />
                </div>
                <h2>{props.t("studio.design")}</h2>
                <p class="studio-copy">{props.t("studio.emptyHint")}</p>
                <button class="btn primary" disabled={starting()} onClick={() => void start()}>
                  <Icon name="play" size={14} />
                  {starting() ? props.t("studio.starting") : props.t("studio.start")}
                </button>
                <details class="studio-advanced" open={tourStudioDemoMode() === "launch"}>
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
            <div class={`studio-frame-wrap preview-canvas-stage vp-${viewportMode()}`}>
              <div class="studio-tour-demo-app" classList={{ selecting: selectMode() }}>
                <div class="studio-tour-demo-bar">
                  <span class="studio-tour-demo-url">localhost:5173</span>
                  <span class="studio-tour-demo-vp">{viewportMode()}</span>
                </div>
                <div class="studio-tour-demo-card">
                  <h4
                    class="studio-tour-demo-el"
                    onClick={() => setDemoPinned("h4.hero-title · App.tsx:18")}
                  >
                    {props.t("studio.tourDemoCardTitle")}
                  </h4>
                  <p
                    class="studio-tour-demo-el"
                    onClick={() => setDemoPinned("p.subtitle · App.tsx:21")}
                  >
                    {props.t("studio.tourDemoCardDesc")}
                  </p>
                  <div class="studio-tour-demo-actions">
                    <button
                      type="button"
                      class="btn primary small studio-tour-demo-el"
                      onClick={() => {
                        if (!selectMode()) toggleSelectMode();
                        setDemoPinned("button.primary · App.tsx:26");
                      }}
                    >
                      {props.t("studio.tourDemoBtnPrimary")}
                    </button>
                    <button
                      type="button"
                      class="btn ghost small studio-tour-demo-el"
                      onClick={() => {
                        if (!selectMode()) toggleSelectMode();
                        setDemoPinned("button.secondary · App.tsx:31");
                      }}
                    >
                      {props.t("studio.tourDemoBtnSecondary")}
                    </button>
                  </div>
                  <Show when={demoPinned()}>
                    <div class="studio-tour-pinned">
                      <Icon name="pin" size={12} />
                      <span>{props.t("studio.tourPinnedSample", { target: demoPinned() })}</span>
                    </div>
                  </Show>
                </div>
              </div>
            </div>
            <p class="studio-hint micro faint">
              {selectMode() ? props.t("studio.hintActive") : props.t("studio.hintIdle")}
            </p>
          </Show>
        }
      >
        {(info) => (
          <>
            <div class={`studio-frame-wrap preview-canvas-stage vp-${viewportMode()}`}>
              <iframe
                ref={frame}
                class="studio-frame"
                title={props.t("studio.liveTitle")}
                src={previewUrl(info().previewUrl)}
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
                    HTTP {preview()!.status} · {preview()!.message || props.t("studio.noPage")}
                  </p>
                  <p class="micro faint">{props.t("studio.previewHelp")}</p>
                  <button class="btn ghost small" onClick={() => void checkPreview()}>
                    {props.t("studio.previewRetry")}
                  </button>
                </div>
              </Show>
            </div>
            <Show when={!props.focus}>
              <p class="studio-hint micro faint">
                {selectMode() ? props.t("studio.hintActive") : props.t("studio.hintIdle")}
                {" · "}
                {attachments().length} {props.t("studio.annotations")}
                <Show when={info().selection?.sourceHint}>
                  {(hint) => (
                    <>
                      {" · "}
                      <button
                        type="button"
                        class="studio-source-pill"
                        onClick={() => openFilePeek(hint().path, hint().line)}
                        title={`${hint().path}:${hint().line} (${hint().reason})`}
                      >
                        <Icon name="code" size={11} />
                        {hint().path}:{hint().line}
                      </button>
                    </>
                  )}
                </Show>
              </p>
            </Show>
          </>
        )}
      </Show>
    </aside>
  );
}
