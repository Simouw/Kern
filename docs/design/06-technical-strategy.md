# 06 — Technical strategy

This document explains how to build the redesign inside the existing Rust + SolidJS architecture without a big-bang rewrite. It assumes the current engine, event log, storage and tool model are kept; the work is additive and staged.

---

## 1. Principles

1. **Engine owns truth.** Status, queue, permissions and checkpoints are decided by the server, not inferred only in the client.
2. **Events are durable, UI state is derived.** The client applies events to a normalized store; it does not refetch the world on every delta.
3. **Additive first.** New tables/events/endpoints; old clients ignore what they do not know. No breaking changes to `Session`, `Message` or `Part` until a major version.
4. **Measure before optimizing.** Structural fixes (grouping, collapsing, no full refetch) come before a virtualizer.
5. **Security is part of UX.** A permission decision must show the real effect; a preview must not gain the app token.
6. **Every phase ships a usable slice.** No quarter-long branch with no user-visible value.

---

## 2. Target UI architecture

### 2.1 Modules

```
ui/src/
  app/
    shell.tsx            rail + context + stage + signal
    navigation.ts        history, tabs, deep links, restore
    shortcuts.ts         command/keybinding registry
    persistence.ts       drafts, tabs, panel sizes, detail presets
  stores/
    app.ts               projects, sessions, inbox, providers, settings
    session.ts           normalized messages/parts/status/queue/turns
    events.ts            SSE client + reducer application + gap handling
    timeline.ts          selectors/grouping/detail projection
  surfaces/
    inbox/
    sessions/
    session/
      conversation/
      changes/
      preview/
    projects/
    git/
    settings/
  components/            primitives from the design system
  styles/
    tokens.css
    base.css
    components.css
```

Keep the current `api.ts` types but split it into `api/` modules as it grows. Do not introduce a router dependency; implement a small history/tab store over `history.pushState`.

### 2.2 App store

```ts
type AppState = {
  boot: { ready: boolean; error: string | null };
  projects: Record<string, Project>;
  sessions: Record<string, SessionSummary>;
  inbox: { order: string[]; byId: Record<string, InboxEntry>; loaded: boolean };
  tabs: { order: string[]; active: string | null; closed: ClosedTab[] };
  panels: { rail: boolean; context: boolean; signal: boolean; contextWidth: number };
  settings: UserSettings;
  providers: Record<string, ProviderInfo>;
  connection: { server: "ok" | "offline"; providers: Record<string, ProviderHealth> };
};
```

Use `createStore` from `solid-js/store` for fine-grained updates. Avoid a single giant signal with immutable replacement except at boundaries.

### 2.3 Per-session store

```ts
type SessionState = {
  id: string;
  meta: Session;
  status: SessionStatus;           // durable attention + since + current action
  messages: Record<string, Message>;
  messageOrder: string[];
  parts: Record<string, Part>;
  partOrder: Record<string, string[]>; // messageID -> part IDs
  turns: Record<string, Turn>;
  turnOrder: string[];
  queue: QueueEntry[];
  pending: { permission?: PermissionRequest; question?: Question };
  changes: TurnChanges | null;
  evidence: Evidence[];
  scroll: { atBottom: boolean; anchor?: string };
  draft: { text: string; chips: Chip[] };
  loading: boolean;
  error: string | null;
  lastSeq: number;
};
```

Normalization is essential: `part.updated` should update one part by ID, not rebuild an array of messages. The timeline selector derives rows with `createMemo` and stable keys.

### 2.4 Event pipeline

```
Initial load:
  GET /api/session/:id
  GET /api/session/:id/message        → snapshot
  GET /api/session/:id/state          → status/permission/queue
  GET /api/session/:id/event-cursor   → cursor
  open SSE ?after=cursor

Live:
  SSE message → validate → if seq > lastSeq + 1, resync
                → applyEvent(store, event)
                → schedule a frame flush (requestAnimationFrame)
```

`applyEvent` is a pure reducer:

| Event | Effect |
|---|---|
| `session.updated` | Replace meta; update title/archive/selection; update inbox ordering. |
| `session.status` | Update status/attention/since/current action. |
| `message.created` | Insert into `messages`, append to `messageOrder`, create a turn if role=user. |
| `message.updated` | Replace message; update turn. |
| `part.created` | Insert part; append to `partOrder[messageID]`; initialize turn activity. |
| `part.updated` | Replace part; if tool status changed, update activity/evidence. |
| `permission.asked` | Set pending permission; status -> needs_approval; upsert a turn history item. |
| `permission.replied` | Clear pending; add a decision history item. |
| `queue.updated` | Replace queue; update status hint. |
| `turn.updated` | Update summary/outcome/change set/evidence. |
| `session.idle` | Reconcile status from the payload; schedule a turn summary refresh if needed. |
| `session.error` | Set failed status; attach error card. |
| `session.deleted` | Remove session, close tab, navigate to Inbox. |

Rules:

- Coalesce text deltas into one frame. Do not call `setStore` for every token.
- Keep a `lastSeq`; if an event has `seq` and it is not `lastSeq + 1`, refetch the snapshot (or replay from `after=lastSeq`). The server already supports replay.
- On reconnect, use exponential backoff (0.5s, 1s, 2s, 4s, max 15s) with jitter; pause when `document.hidden`, resume on visibility.
- On `session.idle`, do not assume the turn summary is complete until a `turn.updated` or a short grace period; otherwise show “Finishing…”.
- The initial snapshot and the SSE replay must be race-free: read the cursor before opening the stream; if events arrive with seq ≤ snapshot max, ignore duplicates.

### 2.5 Streaming performance

The current `part.updated` carries the full part text, and the client refetches the entire timeline. Instead:

1. Keep `part.updated` as the canonical event (durable, replayable), but apply it in place.
2. Coalesce broadcasts server-side per `(session, part)` at ~50 ms. Persist every delta (or batch every ~100 ms) but broadcast at most 20/s.
3. The client applies the latest text per frame; a `createMemo` for the rendered text prevents sibling re-renders.
4. For very long text, render the streaming tail in a lightweight node and re-render markdown only on settle (or every 250 ms). This avoids parsing markdown on every token.

Optional future: a `part.delta` event with an ordinal and appended text; replay could reconstruct from snapshots. Do not add it until metrics show `part.updated` payloads are the bottleneck.

### 2.6 Timeline projection

Build a selector that mirrors the design:

```ts
type Row =
  | { kind: "turn"; id: string; turn: Turn }
  | { kind: "user"; id: string; message: Message; chips: Chip[] }
  | { kind: "activity"; id: string; group: ActivityGroup }
  | { kind: "thought"; id: string; part: Part; duration?: number }
  | { kind: "change"; id: string; files: FileChange[]; stats: Stats }
  | { kind: "command"; id: string; command: CommandInfo }
  | { kind: "error"; id: string; error: ErrorInfo }
  | { kind: "prose"; id: string; text: string }
  | { kind: "turnSummary"; id: string; summary: TurnSummary }
  | { kind: "notice"; id: string; notice: Notice };
```

- Group consecutive tools by mode (`explore`, `edit`, `run`, `event`) and only within the same assistant message/turn.
- Never group failures; a failed tool gets its own row.
- Group reads/searches separately from edits and shell commands.
- A file edit group aggregates changed files across consecutive edit tools; show the union with stats.
- A shell group shows the commands; expand to shell blocks with output.
- Reasoning: group consecutive reasoning parts into one thought row; streaming reasoning shows a live line if Detail=Full.
- Detail projection reads a `TimelineDetail` object and filters/positions rows; do not bake density into components.

Use stable keys: message ID + part ID; groups use the first part ID. Avoid index keys.

### 2.7 Virtualization

Staged approach:

1. **Collapse by default.** Activity groups, file cards and shell outputs are collapsed; this removes most DOM.
2. **`content-visibility: auto`** on turn blocks with `contain-intrinsic-size` estimates. Cheap, no dependency.
3. **Windowed timeline** only when rows > 200 or measured render > 50 ms. A custom virtualizer with measured heights and a bottom anchor is preferred over a heavy dependency; keep an overscan of 6 rows and a height cache keyed by row ID.
4. **Never virtualize the composer or the status lane.**

Acceptance: 10,000 parts, 500 turns, scroll at 60 fps on a 2020 laptop; session open < 600 ms with a snapshot.

### 2.8 Markdown and code

- Use a real Markdown parser with sanitization. Suggested: `marked` + `DOMPurify`, or `micromark` + a sanitizer. Render links, lists, tables, blockquotes, inline code and code fences.
- Sanitize all agent output; disallow raw HTML by default. Links open externally with `rel="noreferrer"` and a confirmation for non-http(s).
- Code highlighting: lazy-load `highlight.js/lib/core` with 8–10 common languages (ts, tsx, js, jsx, rust, json, bash, css, html, python). Do not load all languages. If bundle budget is tight, use a lightweight tokenizer or no highlighting initially.
- Copy buttons on code blocks and shell blocks; copy preserves plain text.
- Streaming: render plain text until a code fence closes, then highlight; or highlight at most every 250 ms.

### 2.9 Navigation, tabs and persistence

- `navigation.ts` stores a stack of `{ view, sessionId, surface, turnId }`; `push`, `replace`, `back`, `forward`.
- `history.pushState` on every navigation; listen to `popstate`.
- `tabs` store persists `order`, `active`, `closed` (max 10) in `localStorage`, plus the route.
- Session drafts persist per session in `localStorage` (text + chips) and are restored before the session loads.
- Scroll position persists per session (`scrollTop` or anchor message ID). Restore after the first render; if the user was at the bottom, keep following.
- Panel widths (context/signal), detail preset, density, theme persist in `localStorage` under a versioned key.
- Never store secrets in `localStorage` beyond the existing token; see security.

### 2.10 Command registry and shortcuts

```ts
type Command = {
  id: string;
  title: string;
  description?: string;
  category: string;
  scope: "global" | "inbox" | "session" | "review" | "palette";
  keys?: string[];             // e.g. ["mod+shift+r"]
  when?: (ctx: CommandContext) => boolean;
  run: (ctx: CommandContext) => void | Promise<void>;
};
```

- One registry; the palette, settings shortcut list, menus and tooltips read from it.
- A dispatcher checks scope and `when`; it ignores keys while an input is focused unless the command opts in.
- Chord support (`G` then `I`) with a 900 ms timeout and a visible chord hint.
- Detect duplicate bindings at startup in development; show them in Settings → Keyboard.
- Add `?` overlay generated from the registry.
- Persist custom bindings later; the first release can ship fixed bindings plus a reference.

### 2.11 i18n and copy

- Keep `ui/src/i18n.ts` but split dictionaries per domain; add a test that both locales have the same keys and no empty values.
- No string concatenation for grammar; use parameterized messages and plural forms.
- Dates/times via `Intl.DateTimeFormat`; relative times via a single helper with a 60 s clock, not per-row timers.
- Add a copy lint for forbidden words and inconsistent product terms.
- Use one clock provider for relative times to avoid hundreds of intervals.

---

## 3. Engine and API work

### 3.1 Durable status and attention

Add a table (append-only migration `0002_session_state`):

```sql
CREATE TABLE session_state (
  session_id TEXT PRIMARY KEY,
  state TEXT NOT NULL,               -- needs_approval|needs_answer|failed|working|done|reviewed|idle|archived|read_only
  attention TEXT NOT NULL,           -- needs_you|working|done|none
  since INTEGER NOT NULL,
  current_action TEXT,
  last_turn_id TEXT,
  last_outcome TEXT,                 -- completed|stopped|failed|denied
  unread INTEGER NOT NULL DEFAULT 0,
  reviewed_at INTEGER,
  updated INTEGER NOT NULL,
  FOREIGN KEY (session_id) REFERENCES session_v2(id) ON DELETE CASCADE
);
CREATE INDEX session_state_attention_idx ON session_state (attention, since);
```

Status update points:

- session create → `idle` (or `draft`);
- run start → `working` + action;
- tool start/update → `current_action` (throttled, not every token);
- permission asked → `needs_approval` + since;
- question asked → `needs_answer`;
- run end → `done` or `failed`; `unread=1`;
- review → `reviewed` + `reviewed_at`;
- archive → `archived`;
- read-only import → `read_only`.

Emit a richer `session.status`:

```json
{
  "type": "session.status",
  "properties": {
    "sessionID": "ses_…",
    "status": "busy",
    "state": "needs_approval",
    "attention": "needs_you",
    "since": 1794500000000,
    "currentAction": "run shell",
    "lastTurnID": "turn_…",
    "lastOutcome": null
  }
}
```

Keep the existing `status: "busy" | "idle"` field for compatibility; add `state` (the attention state) and `attention` alongside. Old clients keep working; new clients read `state`.

**Boot reconciliation:** on server start, any persisted `working` state is stale because runs are in-memory. Set it to `failed` with `currentAction: "interrupted by restart"` or `idle` with a notice; show a banner “R-Code restarted while this session was working. The last turn may be incomplete.” Do not pretend it is still running.

**API:**

- `GET /api/inbox?archived=false` → `InboxEntry[]` with session summary, `state`, `attention`, `since`, project, branch, current action, pending kind.
- `POST /api/session/:id/read` → mark the latest turn seen (`state` stays `done`; reviewed is explicit).
- `POST /api/session/:id/reviewed` → mark reviewed (body: `{ turnID }`).
- `GET /api/session/:id/state` extended with `state`, queue entries, turn summary.

### 3.2 Queue persistence and steering

Use the existing `session_inbox` table; add `time_updated` if needed.

```sql
ALTER TABLE session_inbox ADD COLUMN time_updated INTEGER NOT NULL DEFAULT 0;
CREATE INDEX session_inbox_session_time_idx ON session_inbox (session_id, time_created);
```

Store `data` as JSON:

```json
{
  "id": "que_…",
  "texts": ["..."],
  "model": {"providerId":"...","modelId":"..."},
  "agent": "build",
  "chips": [{"kind":"file","path":"...","range":null}],
  "steer": false,
  "status": "queued|sending|failed",
  "timeCreated": 1794500000000
}
```

API:

- `GET /api/session/:id/queue`
- `POST /api/session/:id/queue` (enqueue)
- `PATCH /api/session/:id/queue/:queueID` (edit text/chips, toggle steer)
- `DELETE /api/session/:id/queue/:queueID`
- `POST /api/session/:id/queue/:queueID/send-now`
- `POST /api/session/:id/queue/resume`

Run loop:

- On start, load the persisted queue for the session; the first prompt is the current one, the rest are queued.
- On `stop`, cancel the run but keep the queue; emit `queue.updated`.
- On failure, keep the queue; do not clear it. Add `lastOutcome: failed`.
- On completion, pop the next queue item and start the next run (as today), but update status to `working` with a fresh `since`.
- Steering: phase 2. At a step boundary (after tool results, before the next model call), if the front queue item has `steer: true`, append it as a user message to the history and continue the same run (or start a new run if the provider requires). Emit `turn.steered`. If not supported, hide/disable the Steer affordance.

**Why persist:** a local app can restart or crash; losing queued prompts is unacceptable for a supervision tool.

### 3.3 Permission metadata, scope and audit

Extend `PermissionAsked`:

```json
{
  "id": "...",
  "sessionID": "...",
  "permission": "shell",
  "pattern": "npm test -- --runInBand",
  "title": "Run tests",
  "risk": "execute",
  "summary": "Run the test suite in /Users/me/code/acme/api.",
  "input": {"command":"npm test -- --runInBand","cwd":"/Users/me/code/acme/api"},
  "preview": {"kind":"command","command":"...","cwd":"...","writes":[],"network":[]},
  "scopes": ["once","session","project","always_command"],
  "expiresAt": 1794500300000
}
```

- Risk classification: `read`, `write`, `execute`, `network`, `destructive`. Derive from tool name + arguments + path; do not trust the model.
- For edit/write/patch: compute a diff preview against the current file (bounded, e.g. 200 lines) and include the affected paths.
- For shell: include cwd, command, whether it writes (best-effort: `git status` before/after or a conservative classifier), and network hosts if detectable.
- Reply body: `{ reply: "allow"|"deny", scope: "once"|"session"|"project"|"always_command", message?: string }`.
- Persist scopes in the existing `permission` table for project/always; session scope in memory + `session_state`/a `session_permission` table (or the session's `permission` JSON column, which exists but is unused).
- Audit: append a `permission.replied` event with scope, decision, and a redacted summary. Show recent decisions in Settings → Permissions.
- Timeout: 300 s default, configurable; emit `permission.expired` and a denial reason to the agent; UI shows a countdown.
- Deny-with-instruction: the reply can include `message`; the server queues it as the next user message (or appends to the run if the provider supports it). Be explicit in the UI: “Your note will be sent after the current turn stops.”

**Global “Never ask” mode.** `Config.never_ask_permissions` is persisted in the global `config.json` and exposed through `PATCH /api/config`. `RunOptions.never_ask` turns a policy `Ask` into `Allow`; `Deny` remains untouched, as do path confinement and sensitive-file checks. The UI shows `FULL ACCESS` in the session header and signal rail.

### 3.4 Turns, checkpoints and turn diffs

This is the largest engine addition. It should be staged.

#### Phase A — derived turns (no schema)

- The client groups messages into turns by user message.
- The server already knows which user message started a run; add `turn_id` to the run options and to assistant messages (a new optional field on `Message` or a mapping table).
- Emit `turn.started` / `turn.completed` with `turnID`, `userMessageID`, timestamps, outcome, duration, tokens, cost, final text.
- The client derives changed files from tool parts (`write`, `edit`, `patch`) by parsing inputs and diff outputs. This is approximate but useful immediately.

#### Phase B — file checkpoints (works for non-Git directories)

Tables:

```sql
CREATE TABLE checkpoint (
  id TEXT PRIMARY KEY,
  session_id TEXT NOT NULL,
  turn_id TEXT,
  kind TEXT NOT NULL,          -- turn_start|turn_end|manual
  created INTEGER NOT NULL,
  FOREIGN KEY (session_id) REFERENCES session_v2(id) ON DELETE CASCADE
);
CREATE TABLE checkpoint_file (
  checkpoint_id TEXT NOT NULL,
  path TEXT NOT NULL,
  blob_hash TEXT,
  mode INTEGER,
  deleted INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (checkpoint_id, path),
  FOREIGN KEY (checkpoint_id) REFERENCES checkpoint(id) ON DELETE CASCADE
);
```

- Reuse `blob` for content-addressed bytes.
- Capture a **pre-image** before a mutating tool executes: `write`, `edit`, `patch` (read the file if it exists), and a **post-image** after. Store only files the tool touches.
- For `shell`, capture `git status --porcelain` and `git diff --binary` before/after if the workspace is a Git repository; store a checkpoint referencing the diff. For non-Git workspaces, mark shell changes as “not attributed” and explain in the UI. Do not pretend shell edits are covered.
- `checkpoint` per turn: `turn_start` before the first tool, `turn_end` after the run. The turn diff is `diff(turn_start, turn_end)` for tool-edited files plus the Git diff for shell changes.
- Revert: restore pre-images from `blob` for tool-edited files; for Git shell changes, use `git checkout -- <paths>` only if the user confirms and the working tree is clean for those paths; otherwise refuse with a clear explanation.
- Retention: keep the last N turns (configurable, default 20) per session; delete orphaned blobs with a GC job.
- Config: `snapshots` already exists; default on for new sessions, off for imported/read-only.

#### Phase C — hunk-level review

- Use the existing `similar` crate to compute hunks; store or compute on demand.
- Hunk revert applies the reverse patch to the current file if the file has not changed since the checkpoint (compare hash); otherwise refuse and offer “Open diff”.
- Line comments are UI-only (stored in a new `review_comment` table or JSON) and become context chips when sent to the agent.

#### Turn diff API

- `GET /api/session/:id/turns` → turn summaries.
- `GET /api/session/:id/turns/:turnID` → summary, files, evidence.
- `GET /api/session/:id/turns/:turnID/diff?file=...` → unified diff/patch.
- `POST /api/session/:id/turns/:turnID/revert` → whole turn.
- `POST /api/session/:id/turns/:turnID/revert-hunk` → phase C.
- `POST /api/session/:id/turns/:turnID/review` → mark reviewed.

### 3.5 Evidence

- Extend `ToolOutput` usage: the agent currently drops `metadata` when saving a tool part. Add `metadata: Value` to `PartData::Tool` (default null) and save it.
- Shell metadata already includes `exit` and `command`; add `durationMs`, `timedOut`, `interrupted`, `cwd`.
- For edit/write/patch, add `changedFiles` and `additions`/`deletions` metadata (computed from the pre/post image or the patch).
- Classify commands conservatively: `test` if the command contains `test`, `cargo test`, `pytest`, `vitest`, `jest`, `go test`; `lint` for `lint`, `eslint`, `clippy`, `ruff`; `build` for `build`, `tsc`, `cargo build`; `install` for `install`, `add`, `npm i`. Store `kind` in metadata; the UI can show evidence chips. Never claim a test passed unless exit code is 0 and the command matches a test classifier.
- Evidence is shown in the turn summary and Review; failed evidence is always visible, even in Compact.

### 3.6 Files API (for @ mentions and review)

- `GET /api/session/:id/files?path=` → a bounded tree (respect `.gitignore`, skip `.git`, `node_modules`, secrets, binaries). Cache per session/project.
- `GET /api/session/:id/file?path=&rev=` → text content (bounded, no secrets, no binary). Used for previews and context chips.
- `GET /api/session/:id/search?q=` → optional; reuse the `grep` tool? Do not duplicate; use the existing tool for agent, and a lightweight file-name search for the palette initially.
- Security: path confinement (same rules as permission engine), size limits, no symlink escape, redact sensitive files.

### 3.7 Studio / Preview

- Keep the separate loopback server and per-session token.
- Add a **preview context payload** to attachments:
  - selector, tag, id/classes, role/name, text (bounded), box, key computed styles, contrast, viewport, URL, timestamp;
  - optional screenshot (see below);
  - console errors and network failures captured by the injected bridge (bounded).
- Multi-select: the inspector sends an array of selected elements; the attachment body lists them; the UI shows chips.
- Measurement: the overlay computes box/margin/padding and sends it; no layout mutation.
- Screenshot: hard problem. Options:
  1. Browser `html2canvas`-style DOM snapshot: heavy, inaccurate for cross-origin assets and fonts; not recommended.
  2. Server-side headless browser: adds a large dependency (Chromium) and a security surface; out of scope for the single-binary promise.
  3. Ask the user to capture/attach: reliable but manual.
  4. Tauri webview screenshot of the preview region: platform-specific; a later spike.
  Recommendation: ship element metadata + console/network first; add screenshot only after a technical spike and a clear fallback.
- Security: keep the preview origin separate; do not expose the app token to preview code; keep the API proxy exception (R-Code preview) narrowly scoped and documented; sandbox with `allow-scripts allow-forms allow-popups` and no `allow-same-origin` if the inspector bridge can work without it; otherwise document the boundary.

### 3.8 Worktrees (parallel isolation)

- Add to `rcode-git`: `worktree_list`, `worktree_create` (detached or branch), `worktree_remove` (with force only after confirmation).
- Add `GET/POST/DELETE /api/git/worktrees`.
- Session creation accepts `worktree: "new" | path`; the session directory becomes the worktree path; the project stays the same.
- The UI offers “New session in worktree” in the project menu and in the new-session flow; after completion, “Review / merge / remove worktree”.
- Cleanup: when a session is archived/deleted, ask whether to remove its worktree; never remove automatically if it has uncommitted changes.
- This is phase 3; it depends on turn/review being useful first.

### 3.9 Desktop shell

Add Tauri plugins and a minimal command layer:

- `tauri-plugin-dialog` — native folder picker for “Open project” and worktree roots.
- `tauri-plugin-notification` — native notifications for needs-you/done/failed; permission request on macOS.
- `tauri-plugin-window-state` — remember size/position/maximized.
- `tauri-plugin-global-shortcut` — optional “summon R-Code” shortcut; off by default.
- `tauri-plugin-single-instance` — focus the existing window instead of opening a second.
- `tauri-plugin-deep-link` — `rcode://session/<id>` links (optional).
- Native menu (`tauri::menu`) with New Session, Open Project, Command Palette, Toggle Sidebar, Settings, About, Quit; emit commands to the webview via events.
- macOS: transparent titlebar, inset traffic lights, draggable region; ensure the webview’s top bar respects the safe area.
- Windows/Linux: standard decorations initially; custom titlebar only if it can be accessible and keyboard-friendly.

Capabilities:

- Scope plugins to the main window; no remote content gets IPC.
- Keep the preview iframe outside the Tauri IPC surface; it is a separate loopback origin.
- Add a CSP: `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self'; connect-src 'self' http://127.0.0.1:*; frame-src http://127.0.0.1:*; object-src 'none'; base-uri 'none'`.
- Store the token in memory in the desktop shell where possible; the URL token is stripped by the UI after load. The current `localStorage` token remains for the browser build; document the trade-off and consider a same-site cookie for the browser.

---

## 4. API sketch

| Method | Path | Purpose |
|---|---|---|
| GET | `/api/inbox` | Cross-session attention queue |
| GET | `/api/session/:id/state` | Extended status, queue, pending, turn |
| GET | `/api/session/:id/turns` | Turn summaries |
| GET | `/api/session/:id/turns/:turnID` | Turn detail |
| GET | `/api/session/:id/turns/:turnID/diff` | Turn diff |
| POST | `/api/session/:id/turns/:turnID/revert` | Revert turn |
| POST | `/api/session/:id/turns/:turnID/review` | Mark reviewed |
| GET | `/api/session/:id/queue` | List queue |
| POST | `/api/session/:id/queue` | Enqueue |
| PATCH | `/api/session/:id/queue/:id` | Edit/steer |
| DELETE | `/api/session/:id/queue/:id` | Remove |
| POST | `/api/session/:id/queue/:id/send-now` | Stop current, send now |
| POST | `/api/session/:id/read` | Mark seen |
| GET | `/api/session/:id/files` | Bounded file tree |
| GET | `/api/session/:id/file` | File preview |
| GET | `/api/git/worktrees` | List worktrees |
| POST | `/api/git/worktrees` | Create |
| DELETE | `/api/git/worktrees` | Remove |

Keep old endpoints working. Add `version`/capability discovery if the UI and server can be deployed separately (the embedded UI usually makes this moot, but the browser build can be cached).

---

## 5. Data migrations

- Append-only `0002_session_state.sql`, `0003_turns.sql`, `0004_checkpoints.sql`, `0005_queue.sql`.
- Never rewrite `0001_init`; the migration runner applies in order in a transaction.
- Backfill `session_state` for existing sessions: status `idle`, attention `none`, unread 0; imported read-only `read_only`.
- Backfill turns? No; derive from messages on first load and store lazily.
- Test migrations against the real imported database copy (`~/.local/share/rcode/rcode.db`) and a fresh database.
- Keep a `schema_version` in `kv` or `migration` table; fail closed if a migration is missing.

---

## 6. Performance budgets

| Metric | Budget | Measurement |
|---|---|---|
| Cold start to interactive (desktop) | < 1.0 s local | Tauri/Chromium trace |
| Open 1,000-part session | < 150 ms after snapshot | render timing |
| Open 10,000-part session | < 600 ms with virtualization | render timing |
| Apply one event | < 8 ms p95 | `performance.mark` |
| Streaming frame | < 16 ms | frame timing |
| Palette keystroke → results | < 16 ms local | input handler timing |
| Palette open | < 80 ms | paint |
| Scroll | 60 fps | devtools |
| JS bundle | < 250 KB gzip | Vite build |
| CSS | < 60 KB gzip | Vite build |
| Memory, 5 sessions × 1k parts | < 250 MB | heap snapshot |
| Timeline DOM nodes | < 2,000 mounted | devtools |

If a budget is missed, fix the structural cause before adding a loading spinner.

---

## 7. Security and trust

- **Token:** keep the per-process token; strip it from the URL after load. For the browser build, consider an `HttpOnly; SameSite=Strict` cookie set by a one-time exchange, so JS cannot read it. For desktop, keep it in the webview memory and send via header; avoid `localStorage` if feasible.
- **CSP:** add the policy above; remove `unsafe-eval`; avoid inline scripts (Vite handles this).
- **Preview:** separate origin, per-session token, no app token in the iframe, narrow API proxy, sandbox flags documented. Treat the preview as untrusted project code.
- **Permissions:** never trust model-provided risk; classify on the server. Redact secrets from previews/logs. Audit decisions.
- **Files API:** path confinement, symlink checks, size limits, ignore secrets; never serve `.env`, keys, `.git/config`.
- **Git:** destructive commands require explicit confirmation; never auto-force-push; redact tokens from URLs.
- **Tauri:** least-privilege capabilities; no IPC for remote content; validate every path argument; do not expose shell execution through IPC.
- **Logs:** no prompts/tool output in default logs; debug logs are opt-in and redacted.

---

## 8. Testing

### Rust

- Unit tests for the status reducer (priority, debounce, restart reconciliation).
- Queue state machine tests (stop, failure, send-now, steer, restart).
- Permission scope tests (once/session/project/always; deny-with-instruction; expiry).
- Checkpoint capture/restore/diff tests, including non-Git and binary files.
- Turn diff tests with `similar`; unrelated workspace changes excluded.
- Migration tests on fresh and imported databases.
- API contract tests for new endpoints and SSE payloads.

### UI

- Add `vitest` + `@solidjs/testing-library` + `happy-dom` (or `jsdom`).
- Unit tests for the event reducer, timeline projection, status derivation, queue reducer, command registry.
- Component tests for approval, composer, queue, palette keyboard, tabs, diff.
- Playwright end-to-end: open session, stream a scripted SSE feed, approve, review, revert, queue, switch tabs, mobile viewport.
- `axe-core` on every main screen; fail on serious/critical.
- Visual snapshots at 390/768/1024/1440 for the core states.

### Performance harness

- A fixture session with 10,000 parts and 500 turns, served by a mock SSE feed.
- Measure open, scroll, event apply, palette, memory; fail CI on regression beyond 15%.
- Record the baseline before the redesign so improvements are provable.

---

## 9. Risks and mitigations

| Risk | Impact | Mitigation |
|---|---|---|
| Event schema churn breaks old clients | High | Additive fields; keep `busy/idle`; version capabilities; contract tests. |
| Checkpoint storage grows unbounded | Medium | Retention, blob dedupe, GC, per-session cap. |
| Shell changes are not attributable | High trust | Be explicit: “Shell changes are not covered by this turn’s checkpoint” and fall back to Git; do not fake coverage. |
| Virtualization breaks scroll/find | Medium | Stage it; keep `content-visibility` first; test anchors, search and reveal. |
| Markdown/highlight bundle bloat | Medium | Lazy-load highlighter; budget; sanitize. |
| Native plugins add platform bugs | Medium | Scope capabilities; feature-detect; test on all three OSes; graceful web fallback. |
| Preview security boundary | High | Separate origin, no app token, narrow proxy, CSP, sandbox, security review. |
| Permission scopes become too broad | High | Default once; exact command; explicit broad choices; audit; revoke UI. |
| Design system drift | Medium | Tokens + lint + component stories + visual QA. |
| Scope creep into an IDE | High | The design contract; “what not to build”; phase gates. |
| i18n regressions | Low | Key parity test + copy lint. |
| Server restart loses queue/status | High | Persist both; reconcile with an explicit “interrupted by restart” state. |

---

## 10. Delivery slices

Each slice should be independently shippable behind a flag where needed.

### Slice 1 — visible quality (1–2 weeks)

- Bundle fonts; consolidate tokens; fix copy/language; remove composer shadow; add native folder picker; pause toast timers; replace `window.confirm`; fix context meter to current context; add status labels/age to rows.
- Add the event reducer and stop full timeline refetches (can be done before visual changes).

### Slice 2 — control room (2–3 weeks)

- Rail + context panel + stage + signal rail shell.
- Inbox status model (client-derived first, server-backed in slice 3).
- Session tabs, back/forward, drafts, scroll restore.
- Composer context chips + queue visibility (read-only first).
- Detail presets + activity grouping + turn summaries (derived).

### Slice 3 — durable attention (2–3 weeks)

- `session_state`, `GET /api/inbox`, read/reviewed endpoints.
- Persisted queue + edit/remove/send-now; stop/failure keeps queue.
- Native notifications + badge.
- Approval card with exact input/risk/scope (scope persistence).
- Inbox inline actions + peek.

### Slice 4 — review (3–4 weeks)

- Turn records + file checkpoints for tool edits.
- Turn diff API + Changes surface (file-level).
- Whole-turn revert; review state; Git handoff.
- Evidence chips from tool metadata.
- Review comments (UI + send to agent).

### Slice 5 — visual context + isolation (3–4 weeks)

- Preview surface with multi-select, measurement, element inspector, console/network.
- Context chips + screenshot spike.
- Worktrees + “new session in worktree”.
- Git surface redesign; partial staging if time.
- Hunk-level review + revert (if slice 4 is stable).

### Slice 6 — polish (2 weeks)

- Keyboard grammar + `?` sheet + command palette modes/nesting.
- Motion/ sound (opt-in), accessibility audit, performance hardening, mobile bottom nav, visual QA.

The roadmap document turns these into a dependency graph with effort and success metrics.
