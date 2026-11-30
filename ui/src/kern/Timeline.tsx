import { For, Match, Show, Switch, createEffect, createMemo, createSignal, onCleanup } from "solid-js";
import type { Message, Part, TimelineItem } from "../api";
import { Icon } from "./icons";
import { RollingNumber, StatusGlyph, inferGlyphMode } from "./StatusGlyph";
import {
  beginEditMessage,
  branchMessage,
  openFilePeek,
  retryMessage,
  revertSnapshot,
  send,
  sessionState,
  t,
} from "./store";

type Turn = {
  id: string;
  user?: Message;
  userParts: Part[];
  assistants: { message: Message; parts: Part[] }[];
};

type GroupItem =
  | { kind: "file"; path: string; add: number; del: number; output?: string | null }
  | { kind: "command"; command: string; output?: string | null; exit?: number | null; title?: string }
  | { kind: "tool"; name: string; title: string; output?: string | null };

type Row =
  | { kind: "prose"; id: string; text: string }
  | { kind: "thought"; id: string; text: string; ms?: number }
  | { kind: "group"; id: string; mode: "explore" | "edit" | "run" | "tool"; label: string; items: GroupItem[]; ms?: number }
  | { kind: "error"; id: string; text: string };

const EXPLORE = new Set(["read", "glob", "grep", "list", "webfetch", "websearch", "skill"]);
const EDIT = new Set(["write", "edit", "patch", "apply_patch"]);
const SHELL = new Set(["shell", "bash", "execute"]);

function clock(value: number) {
  return new Date(value).toLocaleTimeString("en", { hour: "2-digit", minute: "2-digit" });
}

function duration(from: number, to: number) {
  const seconds = Math.max(0, Math.round((to - from) / 1000));
  if (seconds < 60) return `${seconds}s`;
  return `${Math.floor(seconds / 60)}m ${String(seconds % 60).padStart(2, "0")}s`;
}

function toolPath(part: Part) {
  const input = part.input as Record<string, unknown> | undefined;
  const value = input?.path ?? input?.file ?? input?.filename;
  return typeof value === "string" ? value : "";
}

function toolCommand(part: Part) {
  const input = part.input as Record<string, unknown> | undefined;
  const value = input?.command ?? input?.cmd;
  return typeof value === "string" ? value : part.title ?? "";
}

function diffStats(output: string | null | undefined) {
  if (!output) return { add: 0, del: 0 };
  let add = 0;
  let del = 0;
  for (const line of output.split("\n").slice(0, 2000)) {
    if (line.startsWith("+") && !line.startsWith("+++")) add += 1;
    if (line.startsWith("-") && !line.startsWith("---")) del += 1;
  }
  return { add, del };
}

function exitCode(output: string | null | undefined) {
  if (!output) return null;
  const match = output.match(/\[exit (\d+)\]/);
  return match ? Number(match[1]) : null;
}

function classify(tool: string): "explore" | "edit" | "run" | "tool" {
  if (EXPLORE.has(tool)) return "explore";
  if (EDIT.has(tool)) return "edit";
  if (SHELL.has(tool)) return "run";
  return "tool";
}

function buildTurns(items: TimelineItem[]): Turn[] {
  const turns: Turn[] = [];
  for (const item of items) {
    if (item.message.role === "user") {
      turns.push({ id: item.message.id, user: item.message, userParts: item.parts, assistants: [] });
      continue;
    }
    if (item.message.role !== "assistant") continue;
    const last = turns[turns.length - 1];
    if (last) last.assistants.push({ message: item.message, parts: item.parts });
    else turns.push({ id: item.message.id, userParts: [], assistants: [{ message: item.message, parts: item.parts }] });
  }
  return turns;
}

function buildRows(turn: Turn): Row[] {
  const rows: Row[] = [];
  let group: Extract<Row, { kind: "group" }> | null = null;

  const flush = () => {
    if (group) {
      rows.push(group);
      group = null;
    }
  };
  const ensure = (mode: "explore" | "edit" | "run" | "tool") => {
    if (!group || group.mode !== mode) {
      flush();
      group = { kind: "group", id: `${turn.id}-${mode}-${rows.length}`, mode, label: "", items: [] };
    }
    return group;
  };

  for (const assistant of turn.assistants) {
    for (const part of assistant.parts) {
      if (part.type === "text") {
        const text = part.text ?? "";
        if (!text.trim()) continue;
        flush();
        rows.push({ kind: "prose", id: part.id ?? `${assistant.message.id}-text-${rows.length}`, text });
        continue;
      }
      if (part.type === "reasoning") {
        const text = part.text ?? "";
        flush();
        rows.push({
          kind: "thought",
          id: part.id ?? `${assistant.message.id}-thought-${rows.length}`,
          text,
          ms: part.timeEnd && part.timeStart ? part.timeEnd - part.timeStart : undefined,
        });
        continue;
      }
      if (part.type === "error") {
        flush();
        rows.push({
          kind: "error",
          id: part.id ?? `${assistant.message.id}-error-${rows.length}`,
          text: part.text ?? part.error ?? part.reason ?? t("kern.agentError"),
        });
        continue;
      }
      if (part.type !== "tool") continue;
      const name = part.tool ?? "tool";
      const mode = classify(name);
      const target = ensure(mode);
      target.items.push(
        mode === "edit"
          ? { kind: "file", path: toolPath(part) || part.title || name, ...diffStats(part.output), output: part.output }
          : mode === "run"
            ? {
                kind: "command",
                command: toolCommand(part),
                output: part.output,
                exit: exitCode(part.output),
                title: part.title ?? undefined,
              }
            : mode === "explore"
              ? {
                  kind: "tool",
                  name,
                  title:
                    toolPath(part) ||
                    (part.input as Record<string, unknown> | undefined)?.pattern?.toString() ||
                    (part.input as Record<string, unknown> | undefined)?.query?.toString() ||
                    part.title ||
                    name,
                  output: part.output,
                }
              : { kind: "tool", name, title: part.title || toolPath(part) || name, output: part.output },
      );
    }
  }
  flush();

  return rows.map((row) => {
    if (row.kind !== "group") return row;
    if (row.mode === "edit") {
      const add = row.items.reduce((sum, item) => sum + (item.kind === "file" ? item.add : 0), 0);
      const del = row.items.reduce((sum, item) => sum + (item.kind === "file" ? item.del : 0), 0);
      return { ...row, label: `Edited ${row.items.length} file${row.items.length === 1 ? "" : "s"} · +${add} −${del}` };
    }
    if (row.mode === "run") {
      const first = row.items.find((item) => item.kind === "command");
      return {
        ...row,
        label:
          row.items.length === 1 && first?.kind === "command"
            ? `Ran ${first.command.split("\n")[0].slice(0, 72)}`
            : `Ran ${row.items.length} command${row.items.length === 1 ? "" : "s"}`,
      };
    }
    if (row.mode === "explore") {
      return { ...row, label: `Explored ${row.items.length} item${row.items.length === 1 ? "" : "s"}` };
    }
    return { ...row, label: `Used ${row.items.length} tool${row.items.length === 1 ? "" : "s"}` };
  });
}

function turnStats(turn: Turn) {
  let add = 0;
  let del = 0;
  let files = 0;
  let commands = 0;
  let failed = false;
  let testsPassed = false;
  let testsFailed = false;
  let last = 0;
  const touched = new Map<string, { path: string; add: number; del: number }>();
  for (const assistant of turn.assistants) {
    last = Math.max(last, assistant.message.timeUpdated ?? assistant.message.timeCreated ?? 0);
    for (const part of assistant.parts) {
      last = Math.max(last, part.timeUpdated ?? 0);
      if (part.type !== "tool") continue;
      const name = part.tool ?? "";
      if (EDIT.has(name)) {
        files += 1;
        const stats = diffStats(part.output);
        add += stats.add;
        del += stats.del;
        const p = toolPath(part);
        if (p) {
          const prev = touched.get(p) ?? { path: p, add: 0, del: 0 };
          prev.add += stats.add;
          prev.del += stats.del;
          touched.set(p, prev);
        }
      }
      if (SHELL.has(name)) {
        commands += 1;
        const code = exitCode(part.output);
        if (code !== null && code !== 0) {
          failed = true;
          if (/test|spec/i.test(toolCommand(part))) testsFailed = true;
        }
        if (code === 0 && /test|spec/i.test(toolCommand(part))) testsPassed = true;
      }
      if (part.status === "error") failed = true;
    }
  }
  const started = turn.user?.timeCreated ?? turn.assistants[0]?.message.timeCreated ?? 0;
  return {
    add,
    del,
    files,
    touchedFiles: Array.from(touched.values()),
    commands,
    failed,
    testsPassed,
    testsFailed,
    duration: started && last ? last - started : 0,
  };
}

function copy(value: string) {
  void navigator.clipboard?.writeText(value).catch(() => undefined);
}

function Inline(props: { text: string }) {
  const parts = () => props.text.split(/(`[^`]+`|\*\*[^*]+\*\*)/g);
  return (
    <For each={parts()}>
      {(part) => {
        if (part.startsWith("`") && part.endsWith("`")) return <code>{part.slice(1, -1)}</code>;
        if (part.startsWith("**") && part.endsWith("**")) return <strong>{part.slice(2, -2)}</strong>;
        return <>{part}</>;
      }}
    </For>
  );
}

function CodeBlock(props: { language: string; code: string }) {
  const [copied, setCopied] = createSignal(false);
  let timer: number | undefined;
  onCleanup(() => window.clearTimeout(timer));

  function handleCopy() {
    copy(props.code);
    setCopied(true);
    window.clearTimeout(timer);
    timer = window.setTimeout(() => setCopied(false), 1600);
  }

  return (
    <div class="code-block">
      <div class="code-head">
        <span>{props.language || "code"}</span>
        <button
          type="button"
          class="icon-btn code-copy-btn"
          classList={{ copied: copied() }}
          onClick={handleCopy}
          aria-label={t("kern.copyCode")}
          title={t("kern.copyCode")}
        >
          <Icon name={copied() ? "check" : "copy"} size={13} />
        </button>
        <span class="visually-hidden" role="status">{copied() ? t("common.copied") : ""}</span>
      </div>
      <pre>{props.code}</pre>
    </div>
  );
}

function Prose(props: { text: string }) {
  const blocks = createMemo(() => props.text.split(/```/));
  return (
    <For each={blocks()}>
      {(block, index) => {
        if (index() % 2 === 1) {
          const lines = block.replace(/^\n/, "").split("\n");
          const language = lines[0] && !lines[0].includes(" ") ? lines[0] : "";
          const code = language ? lines.slice(1).join("\n") : block;
          return <CodeBlock language={language} code={code.replace(/\n$/, "")} />;
        }
        return (
          <For each={block.split(/\n{2,}/)}>
            {(paragraph) => (
              <Show when={paragraph.trim()}>
                <p class="rc-prose">
                  <Inline text={paragraph.trim()} />
                </p>
              </Show>
            )}
          </For>
        );
      }}
    </For>
  );
}

function Group(props: { row: Extract<Row, { kind: "group" }>; onOpenGit: () => void }) {
  const [open, setOpen] = createSignal(false);
  const icon = () => (props.row.mode === "edit" ? "file-diff" : props.row.mode === "run" ? "terminal" : "search");
  const failedExit = () => {
    for (const item of props.row.items) if (item.kind === "command" && item.exit) return item.exit;
    return null;
  };
  return (
    <details class="tool-line" open={open()} onToggle={(event) => setOpen((event.currentTarget as HTMLDetailsElement).open)}>
      <summary class="tool-head">
        <Icon name="chevron-right" size={12} class={`rc-chev ${open() ? "open" : ""}`} />
        <Icon name={icon()} size={14} />
        <span class="tool-label">{props.row.label}</span>
        <Show when={failedExit() !== null}>
          <span class="rc-group-failed">exit {failedExit()}</span>
        </Show>
      </summary>
      <div class="tool-detail">
        <For each={props.row.items}>
          {(item) => (
            <Switch>
              <Match when={item.kind === "file" ? item : undefined}>
                {(file) => (
                  <button
                    class="tool-row"
                    title={t("kern.peek")}
                    onClick={() => openFilePeek(file().path)}
                  >
                    <span class="rc-file-badge" aria-hidden="true"><Icon name="pencil" size={10} /></span>
                    <code>{file().path}</code>
                    <span class="stat" style={{ "margin-left": "auto" }}>
                      <span class="add">+{file().add}</span> <span class="del">−{file().del}</span>
                    </span>
                  </button>
                )}
              </Match>
              <Match when={item.kind === "command" ? item : undefined}>
                {(command) => (
                  <div class="tool-row" style={{ display: "block", padding: "6px 0" }}>
                    <div style={{ display: "flex", gap: "8px", "align-items": "center" }}>
                      <span class="prompt">$</span>
                      <code>{command().command}</code>
                      <Show when={command().exit !== null}>
                        <span class="rc-exit" classList={{ bad: command().exit !== 0 }}>
                          exit {command().exit}
                        </span>
                      </Show>
                    </div>
                    <Show when={command().output}>
                      <details>
                        <summary class="micro">{t("kern.output")}</summary>
                        <pre class="tool-output">{command().output}</pre>
                      </details>
                    </Show>
                  </div>
                )}
              </Match>
              <Match when={item.kind === "tool" ? item : undefined}>
                {(tool) => (
                  <div class="tool-row">
                    <span class="rc-mini-name">{tool().title}</span>
                    <span class="rc-mini-meta">{tool().name}</span>
                  </div>
                )}
              </Match>
            </Switch>
          )}
        </For>
      </div>
    </details>
  );
}

function ActiveTurnStatus(props: { turn: Turn }) {
  const startedAt = () => props.turn.user?.timeCreated ?? props.turn.assistants[0]?.message.timeCreated ?? Date.now();
  const [elapsedMs, setElapsedMs] = createSignal(0);

  createEffect(() => {
    const start = startedAt();
    setElapsedMs(Math.max(0, Date.now() - start));
    const timer = window.setInterval(() => {
      setElapsedMs(Math.max(0, Date.now() - start));
    }, 500);
    onCleanup(() => window.clearInterval(timer));
  });

  const actionText = () => sessionState()?.currentAction || t("kern.working");
  const tokens = () =>
    props.turn.assistants.reduce(
      (sum, a) =>
        sum +
        a.parts.reduce((ps, p) => ps + (p.tokens?.output ?? 0), 0),
      0,
    );

  return (
    <div class="turn-status-bar">
      <StatusGlyph mode={inferGlyphMode(actionText())} size={15} />
      <span class="turn-status-shimmer">{actionText()}</span>
      <Show when={elapsedMs() >= 1000 || tokens() > 0}>
        <span class="turn-status-meta">
          <Show when={elapsedMs() >= 1000}>
            <span>{duration(0, elapsedMs())}</span>
          </Show>
          <Show when={tokens() > 0}>
            <span>·</span>
            <span>
              <RollingNumber value={tokens()} /> tok
            </span>
          </Show>
        </span>
      </Show>
    </div>
  );
}

function TurnView(props: { turn: Turn; index: number; last: boolean; busy: boolean; onOpenGit: () => void }) {
  const rows = createMemo(() => buildRows(props.turn));
  const stats = createMemo(() => turnStats(props.turn));
  const userText = () =>
    props.turn.userParts
      .filter((part) => part.type === "text")
      .map((part) => part.text ?? "")
      .join("\n\n")
      .trim();
  const files = () =>
    props.turn.userParts
      .filter((part) => part.type === "file" || part.path)
      .map((part) => part.path)
      .filter((value): value is string => Boolean(value));
  const snapshot = () => props.turn.userParts.find((part) => part.type === "snapshot" && part.hash);

  return (
    <article class="rc-turn" classList={{ "is-last": props.last }}>
      <Show when={userText()}>
        <div class="rc-turn-start">
          <div class="message user">
            <div class="user-bubble">{userText()}</div>
            <Show when={props.turn.user && !props.busy}>
              <div class="rc-user-actions">
                <button
                  class="icon-btn"
                  aria-label={t("kern.editMessage")}
                  title={t("kern.editMessage")}
                  onClick={() => beginEditMessage(props.turn.user!.id, userText())}
                >
                  <Icon name="pencil" size={12} />
                </button>
                <button
                  class="icon-btn"
                  aria-label={t("kern.branchHere")}
                  title={t("kern.branchHere")}
                  onClick={() => void branchMessage(props.turn.user!.id)}
                >
                  <Icon name="git-branch" size={12} />
                </button>
                <Show when={snapshot()}>
                  <button
                    class="icon-btn"
                    aria-label={t("kern.revertCheckpoint")}
                    title={t("kern.revertCheckpoint")}
                    onClick={() => void revertSnapshot(props.turn.user!.id)}
                  >
                    <Icon name="rotate-ccw" size={12} />
                  </button>
                </Show>
              </div>
            </Show>
          </div>
        </div>
      </Show>
      <Show when={files().length > 0}>
        <div class="rc-chips">
          <For each={files()}>
            {(path) => (
              <span class="rc-chip">
                <Icon name="file" size={11} />
                {path}
              </span>
            )}
          </For>
        </div>
      </Show>
      <div class="rc-agent">
        <For each={rows()}>
          {(row) => (
            <Switch>
              <Match when={row.kind === "prose"}>
                <Prose text={(row as Extract<Row, { kind: "prose" }>).text} />
              </Match>
              <Match when={row.kind === "thought"}>
                <details class="thinking">
                  <summary>
                    <Icon name="sparkles" size={13} />
                    <span>{t("kern.thinking")}</span>
                    <Show when={(row as Extract<Row, { kind: "thought" }>).ms}>
                      {(ms) => <span class="rc-muted">for {duration(0, ms())}</span>}
                    </Show>
                  </summary>
                  <div class="thinking-body">{(row as Extract<Row, { kind: "thought" }>).text}</div>
                </details>
              </Match>
              <Match when={row.kind === "group"}>
                <Group row={row as Extract<Row, { kind: "group" }>} onOpenGit={props.onOpenGit} />
              </Match>
              <Match when={row.kind === "error"}>
                <div class="rc-error-row">
                  <Icon name="alert-triangle" size={14} />
                  <span>{(row as Extract<Row, { kind: "error" }>).text}</span>
                  <Show when={userText() && !props.busy}>
                    <button
                      class="btn ghost tiny"
                      onClick={() =>
                        props.turn.user
                          ? void retryMessage(props.turn.user.id)
                          : void send(userText())
                      }
                    >
                      <Icon name="rotate-ccw" size={11} /> {t("kern.retryBtn")}
                    </button>
                  </Show>
                </div>
              </Match>
            </Switch>
          )}
        </For>

        <Show when={props.busy && props.last}>
          <ActiveTurnStatus turn={props.turn} />
        </Show>

        <Show when={(!props.busy || !props.last) && stats().touchedFiles.length > 0}>
          <div class="touched-files-strip">
            <span class="touched-files-label">
              <Icon name="file-diff" size={11} /> {t("kern.touchedLabel")}
            </span>
            <For each={stats().touchedFiles}>
              {(file) => (
                <button
                  type="button"
                  class="touched-file-chip"
                  title={file.path}
                  onClick={() => openFilePeek(file.path)}
                >
                  <span>{file.path.split(/[\\/]/).pop()}</span>
                  <Show when={file.add > 0 || file.del > 0}>
                    <span class="stat">
                      <span class="add">+{file.add}</span> <span class="del">−{file.del}</span>
                    </span>
                  </Show>
                </button>
              )}
            </For>
          </div>
        </Show>

        <Show when={!props.busy || !props.last}>
          <div class="rc-turn-summary">
            <span classList={{ "rc-summary-ok": !stats().failed, "rc-summary-bad": stats().failed }}>
              <Icon name={stats().failed ? "x-circle" : "circle-check"} size={13} />
              {stats().failed ? t("kern.failed") : t("kern.completed")}
            </span>
            <Show when={stats().duration > 0}>
              <span>{duration(0, stats().duration)}</span>
            </Show>
            <Show when={stats().files > 0}>
              <span>{stats().files} file{stats().files === 1 ? "" : "s"}</span>
            </Show>
            <Show when={stats().testsPassed}>
              <span class="rc-evidence ok">{t("kern.testsPassed")}</span>
            </Show>
            <Show when={stats().testsFailed}>
              <span class="rc-evidence bad">{t("kern.testsFailed")}</span>
            </Show>
            <Show when={stats().files > 0 || stats().commands > 0}>
              <button class="btn ghost small" style={{ "margin-left": "auto" }} onClick={props.onOpenGit}>
                {t("kern.reviewChanges")}
              </button>
            </Show>
          </div>
        </Show>
      </div>
    </article>
  );
}

export default function Timeline(props: { items: TimelineItem[]; busy: boolean; onOpenGit: () => void }) {
  const turns = createMemo(() => buildTurns(props.items));
  let scroller: HTMLDivElement | undefined;
  let atBottom = true;

  return (
    <div
      class="chat-scroll"
      ref={scroller}
      onScroll={() => {
        if (!scroller) return;
        atBottom = scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 48;
      }}
      aria-label={t("kern.conversationLabel")}
    >
      <Show
        when={turns().length > 0}
        fallback={
          <div class="chat-empty">
            <p class="rc-empty-title">{t("kern.emptyTitle")}</p>
            <p class="rc-empty-copy">{t("kern.emptyCopy")}</p>
          </div>
        }
      >
        <div class="chat-column">
          <For each={turns()}>
            {(turn, index) => (
              <TurnView
                turn={turn}
                index={index()}
                last={index() === turns().length - 1}
                busy={props.busy}
                onOpenGit={props.onOpenGit}
              />
            )}
          </For>
          <div class="live-edge">{t("kern.liveEdge")}</div>
        </div>
      </Show>
    </div>
  );
}
