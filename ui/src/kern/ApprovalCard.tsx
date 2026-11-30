import { Show, createSignal } from "solid-js";
import type { PermissionRequest, Session } from "../api";
import { basename } from "../lib";
import { Icon } from "./icons";
import { setFullAccessConfirm, t } from "./store";

function risk(permission: string) {
  if (["shell", "bash", "execute"].includes(permission)) return "high";
  if (["write", "edit", "patch", "apply_patch"].includes(permission)) return "medium";
  if (["webfetch", "websearch"].includes(permission)) return "network";
  if (permission.startsWith("mcp")) return "external";
  return "read";
}

export default function ApprovalCard(props: {
  request: PermissionRequest;
  session: Session;
  onReply: (allow: boolean) => void;
  onDenyWithNote: (note: string) => void;
}) {
  const [noteOpen, setNoteOpen] = createSignal(false);
  const [note, setNote] = createSignal("");
  const kind = () => risk(props.request.permission);

  return (
    <div class="approval-card">
      <div class="approval-head">
        <span style={{ color: "var(--state-attention)" }}>
          <Icon name="shield" size={15} />
        </span>
        <span>
          {props.request.permission.toUpperCase()} · {props.request.title || t("kern.permissionRequired")}
        </span>
        <span class="risk">Risk: {kind()}</span>
      </div>
      <div class="approval-command">
        <span class="prompt">$</span>
        {props.request.pattern || props.request.title || "sensitive action"}
      </div>
      <div class="approval-meta">
        in {basename(props.session.directory)} <span>·</span> {props.session.directory}
      </div>
      <div class="rc-collapse" data-open={noteOpen() ? "true" : "false"}>
        <div class="rc-collapse-inner">
          <div class="deny-note">
            <input
              placeholder={t("kern.denyPlaceholder")}
              value={note()}
              onInput={(event) => setNote(event.currentTarget.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter" && note().trim()) props.onDenyWithNote(note().trim());
                if (event.key === "Escape") setNoteOpen(false);
              }}
            />
            <button class="btn small" disabled={!note().trim()} onClick={() => props.onDenyWithNote(note().trim())}>
              Send
            </button>
          </div>
        </div>
      </div>
      <div class="approval-actions">
        <button class="btn primary small" onClick={() => props.onReply(true)}>
          Allow once
        </button>
        <button class="btn small" onClick={() => props.onReply(false)}>
          Deny
        </button>
        <button class="link-btn" style={{ "font-size": "11.5px" }} onClick={() => setNoteOpen((value) => !value)}>
          Deny with note…
        </button>
        <button class="link-btn full-access" onClick={() => setFullAccessConfirm(true)}>
          Full Access →
        </button>
      </div>
    </div>
  );
}
