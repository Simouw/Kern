import { createEffect, createSignal, onCleanup, Show } from "solid-js";
import type { Session } from "../api";
import { composerModel, current, inbox, modelBrand, models, preferredModel, t } from "./store";
import { BrandIcon, Icon } from "./icons";

export type ChatStatus = "working" | "attention" | "done" | "failed" | "idle" | "read_only";

export function statusOf(session: Session): ChatStatus {
  const entry = inbox().find((item) => item.session.id === session.id);
  const state = entry?.state.state ?? (session.readOnly ? "read_only" : "idle");
  switch (state) {
    case "needs_approval":
    case "needs_answer":
      return "attention";
    case "working":
      return "working";
    case "done":
    case "reviewed":
      return "done";
    case "failed":
      return "failed";
    case "read_only":
      return "read_only";
    default:
      return "idle";
  }
}

export function statusLabel(status: ChatStatus) {
  switch (status) {
    case "working":
      return t("kern.working");
    case "attention":
      return t("kern.needsAttention");
    case "done":
      return t("kern.done");
    case "failed":
      return t("kern.failed");
    case "read_only":
      return t("kern.readOnly");
    default:
      return t("kern.idle");
  }
}

export function StatusAvatar(props: { session: Session; size?: number; compact?: boolean }) {
  const size = () => props.size ?? 30;
  const [animate, setAnimate] = createSignal(false);
  let previous = statusOf(props.session);

  createEffect(() => {
    const next = statusOf(props.session);
    if (next !== previous) {
      previous = next;
      setAnimate(false);
      const raf = requestAnimationFrame(() => setAnimate(true));
      const timer = window.setTimeout(() => setAnimate(false), 900);
      onCleanup(() => {
        cancelAnimationFrame(raf);
        window.clearTimeout(timer);
      });
    }
  });

  const status = () => statusOf(props.session);
  const modelKey = () => {
    if (current()?.id === props.session.id && composerModel()) return composerModel();
    if (props.session.model) return `${props.session.model.providerId}/${props.session.model.modelId}`;
    return "";
  };
  const model = () =>
    models().find((item) => `${item.providerID}/${item.modelID}` === modelKey()) ??
    preferredModel() ??
    models()[0];
  const brand = () => modelBrand(model());
  const label = () => model()?.name ?? props.session.model?.modelId ?? t("kern.defaultModel");

  return (
    <span
      class={`model-avatar ${status()} ${props.compact ? "compact" : ""} ${animate() ? "status-animate" : ""} ${
        !props.compact && status() === "working" && current()?.id === props.session.id ? "live-working" : ""
      }`}
      style={{ "--avatar-size": `${size()}px` }}
      title={`${statusLabel(status())} · ${label()}`}
      aria-label={`${statusLabel(status())} · ${label()}`}
    >
      <BrandIcon name={brand()} size={Math.round(size() * 0.56)} />
      <Show when={status() === "working"}>
        <span class="avatar-state working">
          <Icon name="pencil" size={props.compact ? 7 : 9} stroke={2.3} />
        </span>
      </Show>
      <Show when={status() === "attention"}>
        <span class="avatar-state attention">
          <Icon name="bell" size={props.compact ? 7 : 9} stroke={2.3} />
        </span>
      </Show>
      <Show when={status() === "failed"}>
        <span class="avatar-state failed">
          <Icon name="alert-triangle" size={props.compact ? 7 : 9} stroke={2.3} />
        </span>
      </Show>
      <Show when={status() === "done" && props.compact}>
        <span class="avatar-state done">
          <Icon name="check" size={7} stroke={2.4} />
        </span>
      </Show>
      <Show when={status() === "done" && !props.compact}>
        <span class="avatar-zzz" aria-hidden="true">
          <i>z</i>
          <i>z</i>
          <i>z</i>
        </span>
      </Show>
    </span>
  );
}

export function StateGlyph(props: { session: Session }) {
  const status = () => statusOf(props.session);
  return (
    <>
      <Show when={status() === "working"}>
        <span class="row-state working" title={t("kern.working")}>
          <Icon name="pencil" size={13} />
        </span>
      </Show>
      <Show when={status() === "attention"}>
        <span class="row-state attention" title={t("kern.needsAttention")}>
          <Icon name="bell" size={13} />
        </span>
      </Show>
      <Show when={status() === "failed"}>
        <span class="row-state failed" title={t("kern.failed")}>
          <Icon name="alert-triangle" size={13} />
        </span>
      </Show>
      <Show when={status() === "done"}>
        <span class="row-state done" title={t("kern.done")}>
          <Icon name="circle-check" size={13} />
        </span>
      </Show>
    </>
  );
}
