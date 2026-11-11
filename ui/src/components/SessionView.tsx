import { createSignal, Show } from "solid-js";
import type { AgentInfo, ModelInfo, PermissionRequest, Session, TimelineItem } from "../api";
import type { T } from "../i18n";
import Composer from "./Composer";
import Timeline from "./Timeline";
import StudioPanel from "./StudioPanel";

type Props = {
  t: T;
  session: Session;
  timeline: TimelineItem[];
  busy: boolean;
  queued: boolean;
  permission: PermissionRequest | null;
  models: ModelInfo[];
  agents: AgentInfo[];
  onSend: (text: string, model: string | undefined, agent: string | undefined) => void;
  onStop: () => void;
  onReply: (allow: boolean) => void;
  onAdopt: () => void;
  onDelete: () => void;
  initialStudio?: boolean;
};

export default function SessionView(props: Props) {
  const tokens = () => props.session.tokens.input + props.session.tokens.output;
  const [studioOpen, setStudioOpen] = createSignal(Boolean(props.initialStudio));
  const [deleteArmed, setDeleteArmed] = createSignal(false);
  return (
    <div class="stage" classList={{ "studio-open": studioOpen() }}>
      <section class="chat">
        <header class="session-head">
          <div>
            <p class="micro faint">{props.session.directory}</p>
            <h2 class="session-title">
              {props.session.title || props.t("session.untitled")}
            </h2>
          </div>
          <div class="session-flags">
            <button
              class="btn ghost small"
              classList={{ active: studioOpen() }}
              onClick={() => setStudioOpen((value) => !value)}
            >
              Studio
            </button>
            <Show when={props.session.readOnly}>
              <span class="badge warn">{props.t("session.readonly")}</span>
              <button class="btn ghost small" onClick={props.onAdopt}>
                {props.t("session.adopt")}
              </button>
            </Show>
            <span class="badge" classList={{ live: props.busy }}>
              <span class="status-dot" classList={{ run: props.busy, ok: !props.busy }} />
              {props.busy ? props.t("session.busy") : props.t("session.idle")}
            </span>
            <Show when={props.queued}>
              <span class="badge warn">{props.t("session.queued")}</span>
            </Show>
          </div>
        </header>

        <Timeline t={props.t} items={props.timeline} busy={props.busy} />

        <Show when={props.permission}>
          {(request) => (
            <div class="permission-bar" role="alertdialog" aria-label={props.t("permission.title")}>
              <div>
                <p class="micro">{props.t("permission.title")}</p>
                <p class="permission-title">{request().title}</p>
                <p class="micro faint">{request().pattern}</p>
              </div>
              <div class="permission-actions">
                <button class="btn ghost" onClick={() => props.onReply(false)}>
                  {props.t("permission.deny")}
                </button>
                <button class="btn primary" onClick={() => props.onReply(true)}>
                  {props.t("permission.allow")}
                </button>
              </div>
            </div>
          )}
        </Show>

        <Composer
          t={props.t}
          session={props.session}
          models={props.models}
          agents={props.agents}
          busy={props.busy}
          disabled={props.session.readOnly}
          onSend={props.onSend}
          onStop={props.onStop}
        />
      </section>

      <Show when={!studioOpen()} fallback={<StudioPanel t={props.t} session={props.session} />}>
      <aside class="rack">
        <div class="rack-block">
          <p class="micro">SESSION</p>
          <p class="mono-id">{props.session.id}</p>
          <p class="micro faint break">{props.session.directory}</p>
        </div>
        <div class="rack-block">
          <p class="micro">{props.t("session.modelLabel")}</p>
          <p class="rack-value">
            {props.session.model
              ? `${props.session.model.providerId}/${props.session.model.modelId}`
              : "—"}
          </p>
          <p class="micro">{props.t("session.agentLabel")}</p>
          <p class="rack-value">{props.session.agent ?? "build"}</p>
        </div>
        <div class="rack-block">
          <p class="micro">{props.t("session.context")}</p>
          <dl class="stats">
            <div>
              <dt class="micro faint">INPUT</dt>
              <dd>{props.session.tokens.input.toLocaleString()}</dd>
            </div>
            <div>
              <dt class="micro faint">OUTPUT</dt>
              <dd>{props.session.tokens.output.toLocaleString()}</dd>
            </div>
            <div>
              <dt class="micro faint">CACHE</dt>
              <dd>{props.session.tokens.cacheRead.toLocaleString()}</dd>
            </div>
            <div>
              <dt class="micro faint">TOTAL</dt>
              <dd>{tokens().toLocaleString()}</dd>
            </div>
          </dl>
          <div class="meter" aria-hidden="true">
            <span style={{ width: `${Math.min(100, (tokens() / 200_000) * 100)}%` }} />
          </div>
          <p class="micro faint">
            {props.t("session.cost")} ${props.session.cost.toFixed(4)}
          </p>
        </div>
        <div class="rack-block faint">
          <p class="micro">RACCOURCIS</p>
          <p class="micro faint">⏎ envoyer · ⇧⏎ ligne</p>
          <p class="micro faint">⌘K palette · bientôt</p>
        </div>
        <div class="rack-block">
          <button
            class="btn ghost small danger-ghost"
            onClick={() => {
              if (!deleteArmed()) {
                setDeleteArmed(true);
                window.setTimeout(() => setDeleteArmed(false), 4000);
                return;
              }
              props.onDelete();
            }}
          >
            {deleteArmed() ? props.t("session.confirmDelete") : props.t("session.delete")}
          </button>
        </div>
      </aside>
      </Show>
    </div>
  );
}
