import { For, Match, Show, Switch } from "solid-js";
import type { Part, TimelineItem } from "../api";
import type { T } from "../i18n";

type Props = { t: T; items: TimelineItem[]; busy: boolean };

function clock(value: number) {
  return new Date(value).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
}

function summary(part: Part) {
  if (part.title) return part.title;
  const input = part.input as Record<string, unknown> | undefined;
  if (input && typeof input === "object") {
    for (const key of ["path", "command", "url", "pattern", "query"]) {
      const value = input[key];
      if (typeof value === "string") return value;
    }
  }
  return part.tool ?? "tool";
}

function DiffBlock(props: { output: string }) {
  const lines = () => props.output.split("\n").slice(0, 400);
  return (
    <pre class="tool-output diff">
      <For each={lines()}>
        {(line) => (
          <span
            classList={{
              "diff-add": line.startsWith("+") && !line.startsWith("+++"),
              "diff-del": line.startsWith("-") && !line.startsWith("---"),
              "diff-meta": line.startsWith("@@") || line.startsWith("---") || line.startsWith("+++"),
            }}
          >
            {line + "\n"}
          </span>
        )}
      </For>
    </pre>
  );
}

function ToolCard(props: { part: Part; t: T }) {
  const status = () => props.part.status ?? "pending";
  const isDiff = () =>
    Boolean(props.part.output && /^(---|\+\+\+|@@)/m.test(props.part.output));
  return (
    <div class="tool-card" classList={{ error: status() === "error" }}>
      <div class="tool-head">
        <span class="status-dot" classList={{ ok: status() === "completed", run: status() === "running", bad: status() === "error" }} />
        <span class="micro tool-name">{props.part.tool}</span>
        <span class="tool-title">{summary(props.part)}</span>
        <span class="micro faint tool-status">{status()}</span>
      </div>
      <Show when={props.part.error}>
        <pre class="tool-error">{props.part.error}</pre>
      </Show>
      <Show when={props.part.output}>
        <details class="tool-details">
          <summary class="micro">OUTPUT</summary>
          <Show when={isDiff()} fallback={<pre class="tool-output">{props.part.output}</pre>}>
            <DiffBlock output={props.part.output!} />
          </Show>
        </details>
      </Show>
    </div>
  );
}

function PartView(props: { part: Part; t: T }) {
  return (
    <Switch>
      <Match when={props.part.type === "text"}>
        <p class="body-text">{props.part.text}</p>
      </Match>
      <Match when={props.part.type === "reasoning"}>
        <details class="reasoning">
          <summary class="micro">{props.t("session.reasoning")}</summary>
          <pre>{props.part.text}</pre>
        </details>
      </Match>
      <Match when={props.part.type === "tool"}>
        <ToolCard part={props.part} t={props.t} />
      </Match>
      <Match when={props.part.type === "step-finish"}>
        <div class="step-meta micro">
          <span>{props.part.reason ?? "finish"}</span>
          <span>{(props.part.tokens?.input ?? 0).toLocaleString()} in</span>
          <span>{(props.part.tokens?.output ?? 0).toLocaleString()} out</span>
          <Show when={(props.part.cost ?? 0) > 0}>
            <span>${(props.part.cost ?? 0).toFixed(4)}</span>
          </Show>
        </div>
      </Match>
      <Match when={props.part.type === "error"}>
        <div class="error-part">
          <span class="micro">{props.part.reason ?? "ERROR"}</span>
          <p>{props.part.text ?? props.part.error ?? props.part.reason}</p>
        </div>
      </Match>
      <Match when={props.part.type === "file" || props.part.type === "snapshot" || props.part.type === "patch"}>
        <div class="step-meta micro">
          <span>{props.part.type}</span>
          <span>{props.part.path ?? props.part.hash ?? ""}</span>
        </div>
      </Match>
    </Switch>
  );
}

export default function Timeline(props: Props) {
  return (
    <div class="timeline" aria-live="polite">
      <Show when={props.items.length === 0}>
        <div class="timeline-empty">
          <span class="mark" aria-hidden="true">
            <span /><span /><span /><span /><span /><span />
          </span>
          <p class="micro faint">AUCUNE ACTIVITÉ</p>
        </div>
      </Show>
      <For each={props.items}>
        {(item) => (
          <article
            class="message"
            classList={{ assistant: item.message.role === "assistant", user: item.message.role === "user" }}
          >
            <header class="message-head">
              <span class="micro">
                {item.message.role === "user" ? props.t("session.you") : props.t("session.agent")}
              </span>
              <span class="micro faint">{clock(item.message.timeCreated)}</span>
            </header>
            <div class="message-parts">
              <For each={item.parts}>{(part) => <PartView part={part} t={props.t} />}</For>
            </div>
          </article>
        )}
      </For>
      <Show when={props.busy}>
        <div class="working">
          <span class="pulse" />
          <span class="micro">EN COURS</span>
        </div>
      </Show>
    </div>
  );
}
