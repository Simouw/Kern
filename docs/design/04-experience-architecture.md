# 04 — Experience architecture

This document defines the new product structure: navigation, surfaces, state models, and the interaction rules for every core loop. It is the specification the prototype and the technical plan implement.

---

## 1. The shell

```
┌──────┬────────────────────┬──────────────────────────────────────────────┬──────────────────┐
│      │                    │  STAGE HEADER                                │  SIGNAL RAIL     │
│ RAIL │  CONTEXT PANEL     │  project / session / branch      status      │  status          │
│ 64   │  296               ├──────────────────────────────────────────────┤  turn            │
│      │                    │  SURFACE TABS   Conversation Changes Preview │  context         │
│      │  domain-specific   ├──────────────────────────────────────────────┤  queue           │
│      │  list / filters    │                                              │  files           │
│      │                    │  WORK STAGE                                  │  (collapsible)   │
│      │                    │  max 760 reading measure                     │                  │
│      │                    │                                              │                  │
│      │                    ├──────────────────────────────────────────────┤                  │
│      │                    │  COMPOSER DOCK                               │                  │
└──────┴────────────────────┴──────────────────────────────────────────────┴──────────────────┘
```

### 1.1 Global rail (64 px)

One job: **change domain**. It is not a session list and not a settings menu.

| Item | Icon | Badge | Shortcut |
|---|---|---|---|
| Inbox | tray | count of items needing a person | `G I` |
| Sessions | stacked lines | working count (small dot) | `G S` |
| Projects | folder | — | `G P` |
| Search | magnifier | — | `Ctrl/⌘ K` |
| Settings (bottom) | sliders | — | `G ,` |
| Connection (bottom) | dot + provider mark | unhealthy/offline state | click for status |

Rules:

- The active domain is a **2 px mustard left rule + warm-white icon**, not a filled pill.
- Hover is a `surface-2` square with a 1 px hairline; no shadow.
- Tooltips show label + shortcut.
- The rail never scrolls; overflow goes to the command palette.
- The connection indicator is the only always-on status in the rail. It opens a popover with provider health, local/remote, and usage.

### 1.2 Context panel (296 px, collapsible)

One job: **show the objects in the current domain**. The content changes with the rail, not with the stage.

| Domain | Context panel content |
|---|---|
| Inbox | Views: Needs you, Working, Done, All. Project filter. Archived link. |
| Sessions | Search, open sessions, favourites, project groups with recent sessions. |
| Projects | Project list with active session counts and Git state. Add project. |
| Session | Session switcher: open tabs, recent, favourites; project scope. |
| Review | File tree of the turn (or hide panel for more diff width). |
| Preview | Page/element tree, annotations, console filters. |
| Settings | Section navigation. |
| Git | Repository/branch navigation. |

Rules:

- Width 296 px, resizable 240–360; remembered.
- Collapse with `Ctrl/⌘ B`; at <1200 px it becomes an overlay drawer.
- A header row with the domain title, count, search (if relevant), and a “new” action.
- Rows are 32 px, not cards. Section headers are 10 px uppercase labels with a count.
- The panel can be pinned open or auto-collapse on session open (user preference; default open on Inbox/Sessions, collapsed on Session below 1280).

### 1.3 Stage

One job: **the current object**. The stage is stable; it does not resize when the signal rail opens.

- Max reading measure 760 px for conversation/prose; diff and preview can use the full stage.
- Stage header 60 px: back/forward (global history), breadcrumb, title, status, primary actions.
- Surface tabs 38 px: Conversation, Changes, Preview. Git is a project action, not a session surface.
- Content scrolls independently; the composer is docked at the bottom of the conversation surface.
- The stage has one dominant object. On Conversation, it is the turn ledger; on Changes, the diff; on Preview, the canvas.

### 1.4 Signal rail (304 px, collapsible)

One job: **tell the truth about the current session** without competing with the work.

Sections, in order, each collapsible:

1. **Status** — state, since, current action, elapsed, stop.
2. **This turn** — outcome, duration, changed files, evidence, Review.
3. **Context** — current context usage, model limit, compaction, cost, tokens.
4. **Queue** — queued messages with edit/steer/remove.
5. **Files** — changed files in the current turn with stats; click to open Changes.
6. **Session** — project path, branch/worktree, model/agent, permission mode, archive/delete.

Rules:

- Collapse with `Ctrl/⌘ \`; auto-collapse below 1280 px.
- No duplicate controls: model and permission mode live in the composer; the rail shows their current values and opens the same pickers.
- The rail is read-mostly; the only primary action is Review or Stop, depending on state.
- Never put the transcript in the rail.

---

## 2. Domains and navigation

```mermaid
flowchart TD
  R[Rail] --> I[Inbox]
  R --> S[Sessions]
  R --> P[Projects]
  R --> C[Command palette]
  R --> SET[Settings]
  I -->|open| SV[Session]
  S -->|open| SV
  P -->|open project| PJ[Project]
  PJ -->|open session| SV
  SV -->|surface| CONV[Conversation]
  SV -->|surface| CHG[Changes]
  SV -->|surface| PRV[Preview]
  SV -->|project action| GIT[Git]
  C -->|go to| I & S & P & SET & SV
```

### 2.1 Navigation rules

- The rail changes the **domain**; the context panel changes the **filter/scope**; the stage changes the **object**.
- Opening a session adds a **tab** and selects it. It does not destroy the previous session.
- Back/forward follow the user’s navigation history across domains and sessions (`Alt+Left/Right`, `Ctrl/⌘ [` / `]`).
- Closing a tab does not delete a session; `Ctrl/⌘ Shift T` reopens the last closed.
- Deep links: `?session=<id>`, `?view=inbox`, `?view=review&session=<id>&turn=<id>`, `?view=preview&session=<id>`. Use `history.pushState`; no router dependency required.
- The browser back button and the app back button must agree.

### 2.2 Session tabs

A thin workbench bar sits at the top of the stage, below the app titlebar (desktop) or below the mobile bar:

```
[ Inbox ]  [ Fix auth tests ● ] [ Review billing diff ] [ + ]                      [ ⌄ ]
```

- Tabs show title, a status dot, and a close affordance on hover/focus.
- The active tab has a warm-white label and a 1 px bottom rule; inactive tabs are dim.
- Drag to reorder; middle-click closes; `Ctrl/⌘ 1..9` selects; `Ctrl/⌘ Tab` cycles.
- Overflow becomes a dropdown with search, not a horizontal scroll.
- Draft sessions appear with a dashed underline until first send.
- The bar is optional on mobile; the session switcher sheet replaces it.

Why a tab bar rather than only a sidebar: it makes parallel work explicit, preserves place, and gives a keyboard target. It is not an editor tab bar; it holds sessions, not files.

---

## 3. Status and attention model

### 3.1 States

| State | Meaning | Primary action | Visual |
|---|---|---|---|
| `needs_approval` | The agent is blocked on a permission request. | Review approval | Amber dot + shield; row tinted |
| `needs_answer` | The agent asked a question. | Answer | Amber dot + question mark |
| `failed` | The last turn failed or was interrupted by an error. | Inspect / Retry | Coral dot + alert |
| `working` | A run is active. | Watch / Stop | Working mark (three sweeping bars) |
| `done` | The last turn completed and has not been reviewed. | Review changes | Mint dot + check |
| `reviewed` | The user reviewed the last turn and accepted/left it. | Open | Neutral dot |
| `idle` | No active work, nothing new. | Open | No dot |
| `archived` | Intentionally out of the queue. | Restore | Dim |
| `read_only` | Imported session not adopted. | Adopt | Lock |

**Priority order for the inbox:** `needs_approval` (oldest first) → `needs_answer` (oldest first) → `failed` (newest first) → `working` (start time) → `done` (newest first) → `reviewed`/`idle` (recent) → `archived`.

**Color is never the only signal.** Every state has an icon and a text label in the row’s accessible name. The dot is a secondary cue.

### 3.2 Derivation

```mermaid
stateDiagram-v2
  [*] --> Draft
  Draft --> Working: send first prompt
  Working --> NeedsApproval: permission asked
  NeedsApproval --> Working: allow/deny
  Working --> NeedsAnswer: question asked
  NeedsAnswer --> Working: answer
  Working --> Done: turn completed
  Working --> Failed: error/interrupt
  Done --> Reviewed: user reviews
  Failed --> Working: retry
  Done --> Working: follow-up
  Reviewed --> Working: follow-up
  Idle --> Working: send
  Working --> Idle: stopped and queue empty
  Done --> Archived: archive
  Reviewed --> Archived: archive
  Failed --> Archived: archive
  Archived --> Idle: restore
```

Derivation rules:

- If a pending permission exists for the session (or any child session), the root is `needs_approval`.
- Else if a pending question exists, `needs_answer`.
- Else if a run is active, `working`.
- Else if the last turn ended in error and is unseen, `failed`.
- Else if the last turn completed and is unreviewed, `done`.
- Else if the user has reviewed, `reviewed`.
- Else `idle`.
- A session with no messages is `draft`.
- A session imported read-only is `read_only` until adopted; its underlying state is still computed.

**Durability:** status must survive a server restart and be visible before the client opens the session. Persist a `session_state` row (see technical plan) and emit `session.status` with a richer payload. The in-memory run map remains the live source; the persisted state is the last known truth, reconciled on boot.

### 3.3 “Since” and aging

- Each waiting state has a `since` timestamp: the permission request time, the question time, the turn end time, or the run start time.
- Display relative age in the inbox: “waiting 4m”, “working 12m”, “done 2h”.
- Aging is not a countdown; do not animate seconds. Update once per minute.
- A session waiting > 10 minutes gets a subtle “waiting” emphasis (not red); > 30 minutes can trigger a notification if the app is backgrounded.

### 3.4 Unread and reviewed

These are distinct from status:

- **Unread** means the user has not seen the latest completed turn. It drives the `done` state and the rail badge.
- **Reviewed** means the user opened the Changes surface for the last turn and either accepted it or chose “leave as is”. It is an explicit action, not just “opened the session”.
- Marking reviewed is undoable from the toast; it does not revert changes.

---

## 4. Inbox

The Inbox is the default domain when any session is `needs_approval`, `needs_answer`, `failed`, `working`, or `done`. With no active work, the default is Sessions (or a compact empty Inbox with “Start a session”).

### 4.1 Layout

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ Inbox                                                         [Search] [Filter]│
│ 3 need you · 2 working · 4 to review                                         │
├──────────────────────────────────────────────────────────────────────────────┤
│ NEEDS YOU                                                                    │
│ ┌──────────────────────────────────────────────────────────────────────────┐ │
│ │ ⚠  Approve shell command                              waiting 4m          │ │
│ │    Fix auth tests · acme/api · feature/auth                              │ │
│ │    npm test -- --runInBand                                               │ │
│ │                                              [Allow once] [Deny] [Open]  │ │
│ └──────────────────────────────────────────────────────────────────────────┘ │
│ ┌──────────────────────────────────────────────────────────────────────────┐ │
│ │ ?  Answer a question                                  waiting 9m          │ │
│ │    Review billing diff · acme/web · main                                 │ │
│ │    “Should I keep the legacy export?”                                    │ │
│ │                                              [Answer] [Open]            │ │
│ └──────────────────────────────────────────────────────────────────────────┘ │
│ WORKING                                                                      │
│ ┌──────────────────────────────────────────────────────────────────────────┐ │
│ │ ◌  Refactor settings page                             working 12m         │ │
│ │    acme/web · main · editing src/routes/settings.tsx                      │ │
│ │    [Stop] [Open]                                                         │ │
│ └──────────────────────────────────────────────────────────────────────────┘ │
│ TO REVIEW                                                                    │
│ ...                                                                          │
└──────────────────────────────────────────────────────────────────────────────┘
```

### 4.2 Row anatomy

- Leading status mark (18 px) with accessible label.
- Primary line: session title, truncated; if untitled, first prompt line, then “Untitled session”.
- Secondary line: project · branch · current action (if working) or waiting reason (if needs you).
- Right: age, then inline actions.
- Hover/focus reveals secondary actions (open in new tab, archive, mark reviewed, copy link).
- Rows are 56–72 px, not cards with shadows; use a 1 px bottom rule and a hover fill.

### 4.3 Inline actions

| State | Actions |
|---|---|
| `needs_approval` | Allow once (primary), Deny (ghost), Review details, Open |
| `needs_answer` | Answer (primary), Open |
| `failed` | Inspect error, Retry, Open |
| `working` | Stop, Open |
| `done` | Review changes (primary), Open, Mark reviewed |
| `reviewed` / `idle` | Open, Archive |

Actions must not require opening the session when the decision is unambiguous (approval of a low-risk command, mark reviewed). For destructive approvals, “Review details” is the primary; “Allow once” is not one-click from the inbox until the user has seen the detail once.

### 4.4 Peek

`Space` on a focused row opens a peek panel (right side of the stage or an overlay at 420 px) with:

- session summary, status, current turn, last user prompt;
- pending approval/question details;
- changed files summary;
- actions.

Peek is read-only except for the primary decision action. `Space` again or `Esc` closes; `↑/↓` moves the peek to adjacent rows. This is directly inspired by Linear’s Peek and adapted to sessions.

### 4.5 Empty and zero states

- **No sessions:** a single “Start a session” composer with native folder picker and provider status; no marketing hero.
- **No items needing you:** “Nothing needs you. 2 sessions are working.” with a link to Working.
- **No working:** “The desk is quiet.” with recent sessions.
- **Offline/provider error:** a banner with the specific provider, a retry, and a link to settings; do not show an empty list as if there were no work.

---

## 5. Session workspace

### 5.1 Header

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ ← →   acme/api / feature/auth / Fix auth tests            ● Working 12m      │
│                                                       [Review 4] [Preview] ⋯ │
├──────────────────────────────────────────────────────────────────────────────┤
│ Conversation   Changes 4   Preview                     Detail: Standard  ⌕   │
└──────────────────────────────────────────────────────────────────────────────┘
```

- **Breadcrumb:** project name (not full path), branch/worktree, session title.
- **Title:** editable inline; click to edit, Enter saves, Esc cancels.
- **Status:** icon + label + age; click opens the status popover (what is happening, stop, queue).
- **Primary session action:** Review changes when there are unreviewed changes; otherwise Preview or New turn.
- **Overflow:** rename, archive, delete, copy ID, open project, Git, export.
- **Surface tabs:** Conversation, Changes (count), Preview. The tab label uses “Changes” not “Diff” because it includes the file list and evidence.
- **Detail control:** Compact / Standard / Full for the timeline, persisted per user; not shown on Changes/Preview.
- **Search:** `Ctrl/⌘ F` opens an in-session find bar.

### 5.2 The turn ledger

The conversation is a sequence of **turns**, not messages.

```
TURN 3 · YOU · 14:32
  Fix the failing auth test. Keep the public API.

  [file: src/auth/session.test.ts] [selection: session.test.ts:42–58]

  ── agent ─────────────────────────────────────────────────────────────────
  ◌ Working · running tests · 00:38
  ▸ Explored 6 files · ran 3 commands
  ▸ Changed 4 files  +128 −42
  ▸ Thought for 12s
  The failure came from an expired fixture. I updated the clock boundary and
  added a regression case for refresh tokens.

  ✓ Tests passed (npm test -- --runInBand) · 2m 14s · 4 files · $0.08
  [Review changes] [Revert turn] [Copy summary]
```

#### Turn start

- A 10 px uppercase label `TURN N · YOU · 14:32` on the left, with a 2 px mustard rule above the user block.
- The prompt is prose, left aligned, max 76 ch. No chat bubble; a subtle `surface` block only when the prompt has attachments or is long.
- Context chips sit under the prompt: file, selection, diff, command output, preview element, prior session. Each chip has an icon, label, and remove (only before send).
- If the prompt is an answer to a question, show a small “Answer to question” label and the question summary.

#### Agent activity

- **Status line** at the top of the active turn: working mark, concrete action, elapsed, stop.
- **Activity groups** in chronological order:
  - `Explored 6 files · 2 searches` — one line; expand to file/search rows.
  - `Changed 4 files +128 −42` — a file group card; expand to file rows with stats and “Open diff”.
  - `Ran 3 commands` — one line; expand to command rows with exit codes and output.
  - `Thought for 12s` — one line; expand to the reasoning text (streamed live while thinking if Detail=Full).
  - `Started 1 subagent` — one line; expand to a subagent card with status and a link to its transcript (future).
  - Failures are never hidden in a group; they get their own error row/card.
- **Final prose** is plain text, no header, max 76 ch, with proper markdown.
- **Turn summary** is a single line + actions: outcome, duration, files, evidence, cost; `Review changes`, `Revert`, `Copy summary`.
- **Evidence chips** are specific: `Tests passed`, `Lint clean`, `Build ok`, `Preview live`, `Exit 0`. If no evidence, say “No verification command ran” — not a fake check.

#### Turn end states

| Outcome | Header | Body | Actions |
|---|---|---|---|
| Completed | `✓ Completed · 2m 14s` | Final prose + summary | Review, Revert, Follow-up |
| Completed with warnings | `✓ Completed with warnings · …` | Warning card | Review, Inspect |
| Interrupted by user | `■ Stopped after 38s` | Partial response, queue still visible | Resume, Retry, Review partial |
| Failed | `✕ Failed · provider error` | Error card with message, retry advice, request ID | Retry, Open settings |
| Permission denied | `⊘ Blocked by permission` | Which tool/path, “Deny & tell agent” | Retry with change, Edit prompt |

#### Spacing

Use the three-gap system from OpenCode:

- `s` (8 px) between activity rows in the same group;
- `m` (14 px) between the agent’s prose and its activity;
- `l` (28 px) around each user turn and between turn blocks.

No 26 px uniform gap. No borders around every message. Use one hairline at the turn boundary if needed, not around content.

### 5.3 Timeline density control

Three presets:

| Preset | Shell | Edits | Thinking | Tools | Notices |
|---|---|---|---|---|---|
| Compact | Grouped, collapsed | Grouped, collapsed | Grouped, collapsed | Grouped | Grouped |
| Standard (default) | Grouped, collapsed | File cards | One-line thought | Grouped | Grouped |
| Full | Separate, expanded | Separate, expanded | Separate, expanded | Separate | Separate |

- The control is a small segmented text control in the surface bar, labelled “Detail”.
- Persist per user, not per session (sessions inherit the current default).
- Smart default: Standard while working, Compact when the session has > 30 turns, Full if the user opens “Details” on a group (the app can remember the last choice).
- Keyboard: `D` cycles when focus is in the timeline, not in an input.

### 5.4 Scrolling and following

- If the user is at the bottom, new content follows automatically.
- If the user scrolls up, following stops; a “Jump to live” pill appears with the current status (“Working · 3 new steps”).
- `End` jumps to live; `Home` goes to the first turn; `Alt+↑/↓` moves between user turns.
- New content does not shift the reading position; use bottom-anchored insertion and reserve space for the status lane.
- The scroll position is restored per session when returning.

### 5.5 In-session search

- `Ctrl/⌘ F` opens a compact find bar above the timeline.
- Searches user prompts, assistant prose, tool output, command output and file names.
- Shows `1/12`, prev/next, close; matches are highlighted in the timeline.
- Does not search hidden collapsed content until expanded? It should search all content, expanding matched groups on jump.

---

## 6. Composer

### 6.1 Anatomy

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ [file src/auth/session.ts ×] [selection 42–58 ×] [command output ×]          │
│                                                                              │
│  Describe the task…                                                          │
│                                                                              │
│  [DeepSeek V4.1 · OpenCode Go] [build] [Supervised] [+]     [Stop] [Send ↑]  │
└──────────────────────────────────────────────────────────────────────────────┘
```

- **Context tray** (only when non-empty): chips with type icon, label, remove. Click opens a preview; drag to reorder; `Backspace` removes the last chip when the input is empty.
- **Input:** auto-growing textarea, 1–8 rows; Enter sends, Shift+Enter newline; `Ctrl/⌘ Enter` sends from anywhere; IME-safe.
- **Model chip:** model name + provider; opens the model picker; favorite models are pinned at the top of the picker, not as a separate row of chips in the composer (the current favorites bar adds clutter).
- **Agent chip:** primary agents; a menu with descriptions, not a raw `<select>`.
- **Permission mode chip:** Supervised / Auto-edit / Full; each with a one-line explanation and a warning for Full. Per session, default from settings.
- **Context add (`+`):** files, selection, current diff, last command output, preview element, prior session, image. Opens a searchable popover; also `@` in the input.
- **Primary action:** `Send` when idle; `Queue` when busy; `Stop` is a separate ghost button. The label must reflect the consequence.
- **Queue hint:** “Enter queues this message · ⌘↩ sends now” when busy.
- **Draft:** persisted per session; restored on return; cleared on send.

### 6.2 Context chips

| Type | Icon | Source | Payload |
|---|---|---|---|
| File | file | `@` or file picker | path + optional range |
| Selection | brackets | editor/preview selection | path + range + text |
| Diff | diff | current turn or file | path + hunk/range |
| Command | terminal | last failed/successful command | command + output + exit |
| Preview element | target | Studio selection | selector + element metadata + box + styles |
| Prior session | chat | session picker | session id + summary |
| Image | image | paste/drag | attachment id + preview |
| Issue/PR | link | GitHub | repo + number + title |

Rules:

- A chip shows a **human label** (“session.test.ts · lines 42–58”), not a raw selector.
- The tray shows a token estimate and a warning if the context is large.
- Removing a chip removes the content from the prompt payload; it does not delete the source.
- The sent message shows the same chips in a read-only row, so the user can see what the agent received.
- Chips are persisted in the message metadata (not only in the text) so they survive reload.

### 6.3 Queue

When a run is active, the composer is in **queue mode**:

- Above the input: queued messages as rows, newest last, with a drag handle, text preview, chips, and actions (edit, remove, send now, steer).
- The first queued message can be marked **Steer** if the engine supports boundary interruption; it shows a small “↳” icon and a tooltip explaining when it will be delivered.
- `Send now` cancels the current run and sends the message immediately; it asks for confirmation if the current run has unsaved work? No — it should show a toast with “Stopped the current run; sending your message” and keep the partial turn.
- `Stop` pauses the queue; it does not clear it. The queue remains visible and can be resumed.
- On failure, the queue remains; a banner offers “Retry last turn” and “Send next queued”.
- On app restart, queued messages are restored from the server (persisted in `session_inbox`).

### 6.4 Approval takeover

When a permission request arrives:

- The composer’s top area becomes an **approval card**; the input remains available for “Deny & tell agent”.
- The primary action of the card is risk-dependent: low-risk “Allow once” is primary; destructive “Deny” is primary.
- The card shows a countdown if the request will time out.
- After a decision, the card collapses to a one-line history entry in the turn (“Allowed shell · npm test”) so the transcript records the decision.
- If a question arrives, the composer becomes a question card with options and an “Other” input; answering sends a normal user message.

### 6.5 Disabled and read-only states

- Read-only imported session: composer replaced by a banner with “Adopt to continue”; explain what adoption changes.
- No provider configured: composer disabled with a specific “Connect a provider” action; do not let the user type and fail.
- No project: “Open a project” action; native folder picker.
- Offline: show the exact unavailable provider/model; keep the draft; retry when reconnected.

---

## 7. Approvals

### 7.1 Card anatomy

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ ⚠ APPROVAL NEEDED · SHELL · RISK: EXECUTE                     expires in 4:32 │
│                                                                              │
│  npm test -- --runInBand                                                     │
│  in /Users/me/code/acme/api                                                  │
│                                                                              │
│  Why: run the test suite after changing session.test.ts.                     │
│  Scope: this command only · workspace · writes: none · network: none         │
│                                                                              │
│  [Allow once]  [Allow for this session]  [Always allow this command]         │
│  [Deny]  [Deny & tell agent…]                                                │
└──────────────────────────────────────────────────────────────────────────────┘
```

### 7.2 Global mode: “Never ask”

A single global setting in Settings → Permissions can bypass **ask** decisions for shell, edits and network. It is deliberately not a blank cheque:

- explicit `deny` rules always win;
- workspace path confinement still applies;
- sensitive files (`.env`, keys, `.ssh`) stay protected;
- the session header shows `FULL ACCESS`, and the signal rail shows the active mode;
- the setting persists in the global config and applies to new runs.

This is the one global exception to “approval is a negotiation”. It is visible, reversible, and never silently enabled.

### 7.3 Rules

- **Show the exact input.** For shell: command, cwd, environment variables (redacted), timeout. For edit/write: path, diff preview, line count. For network: method, host, URL. For MCP: server, tool, arguments.
- **Risk:** `read`, `write`, `execute`, `network`, `destructive`. Destructive includes `rm`, `git reset --hard`, `git push --force`, writes outside the workspace, secret access. Use a coral label, not a red background.
- **Scope:** once / this session / this project / always (command pattern). Never default to “always”.
- **Default focus:** low-risk → Allow once; destructive → Deny. Keyboard `Y` / `N`; `Enter` activates the focused action only. Show the keys in the buttons.
- **Deny with instruction:** a small text field; sending denies the request and adds a user message to the session (“Don’t use that command; use the existing test script.”). This is the single most useful approval improvement.
- **Timeout:** show a countdown; on timeout, the request becomes “Expired” and the agent receives a denial with a reason. Do not silently leave the bar.
- **History:** every decision is a row in the turn (“Allowed shell · npm test · once”) and in an audit log (settings → Permissions → Recent decisions).
- **Subagents:** a subagent approval appears in the parent session with the subagent name; the user can answer without switching sessions.

---

## 8. Review

### 8.1 Entry points

- Turn summary `Review changes`.
- Session header `Review 4`.
- Inbox `Review changes`.
- Command palette `Review changes`.
- `Ctrl/⌘ Shift E`.
- A changed-files chip in the signal rail.

### 8.2 Layout

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ Review turn 3 · Fix auth tests       4 files +128 −42 · 2m14s · tests passed  │
│ [Revert turn] [Send review to agent] [Open in Git]                           │
├──────────────────────┬───────────────────────────────────────────────────────┤
│ FILES                │  src/auth/session.test.ts                  +72 −18   │
│ ▾ src/auth           │  ───────────────────────────────────────────────────  │
│   M session.test.ts  │  42  - expect(session.expiresAt).toBe(now)            │
│   M session.ts       │  42  + expect(session.expiresAt).toBeGreaterThan(now) │
│ ▸ src/lib            │  ...                                                  │
│                      │                                                       │
│ EVIDENCE             │  [Comment on line 42]                                 │
│ ✓ npm test           │                                                       │
│ ✓ lint               │                                                       │
└──────────────────────┴───────────────────────────────────────────────────────┘
```

- **Header:** turn identity, stats, duration, evidence, actions.
- **File tree:** 280 px; status icon (M/A/D/R), path, +/− stats, viewed checkbox. Collapsible by folder. Search/filter.
- **Diff:** unified by default; split toggle; syntax highlighting; sticky file header; hunk headers; line numbers; whitespace toggle.
- **Evidence:** commands and results, with expandable output; a failed command is coral and opens the relevant output.
- **Comments:** gutter click or `C` adds a line comment; comments appear as threads; “Send review to agent” creates a follow-up turn with all comments and file references as context.
- **Viewed tracking:** `V` marks a file viewed; the tree shows progress “3/4 viewed”; this is separate from “reviewed turn”.
- **Revert:** whole-turn revert in phase 1; hunk-level revert in phase 2. Always confirm with a dialog that lists affected files and says whether the workspace has unrelated changes.
- **Open in Git:** opens the project Git surface scoped to the changed files.

### 8.3 Empty and edge states

- No changes: “This turn changed no files.” Show evidence and the final answer; offer “Mark reviewed” and “Back to conversation”.
- Binary/image: show a preview and a “No text diff” label; image diff side-by-side when possible.
- Huge diff (> 2,000 lines or > 50 files): collapse files by default, show a summary, virtualize lines, offer “Open file” and “Load full file”.
- Conflicts or unrelated workspace changes: a banner explains that the turn diff excludes changes not authored by this turn; “Open full working tree” goes to Git.
- Read-only/imported: review is available, but revert/send-to-agent requires adoption.

---

## 9. Preview (Studio)

### 9.1 Entry points

- Session surface `Preview`.
- Turn summary “Preview live”.
- Command palette “Open preview”.
- `Ctrl/⌘ Shift D` (existing shortcut).

### 9.2 Layout

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ Preview  http://localhost:5173            [Desktop ▾] [Reload] [Select] [⋯]   │
├───────────────────────────────────────────────┬──────────────────────────────┤
│                                               │ ELEMENT                      │
│                                               │ button.primary “Save”        │
│              LIVE PREVIEW                     │ 320 × 40 · 12 px radius      │
│         with selection overlay                │ color #f1f0ea · contrast 4.8 │
│                                               │ [Attach to prompt]           │
│                                               ├──────────────────────────────┤
│                                               │ COMMENTS (2)                 │
│                                               │ …                            │
├───────────────────────────────────────────────┴──────────────────────────────┤
│ Console 2 · Network 1 · a11y 0                              [Attach selection]│
└──────────────────────────────────────────────────────────────────────────────┘
```

- **Toolbar:** URL, viewport presets (Desktop 1440, Laptop 1280, Tablet 834, Mobile 390, custom), zoom/fit, reload, select mode, screenshot, open external, more.
- **Canvas:** iframe with a selection overlay: hover outline, selected outline (mustard), measurement labels (width × height, margin/padding), multi-select with Shift, snap guidelines optional.
- **Element inspector:** tag, id/classes, role, name, box, key computed styles, contrast, text content, selector. “Attach to prompt” creates a chip.
- **Comments:** anchored to selector/rect; list with resolve; click scrolls to the element; comments become attachments.
- **Console/network:** captured from the preview where technically possible; errors are chips; clicking attaches the error.
- **Empty:** “Preview this project” with detected framework, detected command, port, and a primary Start; advanced options collapsed. If detection fails, explain what to install or how to provide a command.
- **Security:** the preview is a separate loopback origin with a per-session token; no access to the app token; iframe sandbox documented; external navigation blocked or warned.

### 9.3 What it is not

- Not a CSS editor. No property panel for changing styles, no drag-to-reorder layout, no design tool. The output is **context for the agent**, not a second editing surface.
- Not a browser. No tabs, bookmarks or extensions. One preview per session.

---

## 10. Git

Git remains a project-level surface, but it is restructured around the same review grammar.

### 10.1 Layout

- Header: repository name, branch, ahead/behind, fetch/pull/push, refresh, branch picker.
- Tabs: Changes, History, Branches, Pull requests, Issues, Releases.
- Changes: file list + diff, commit box, stage/unstage, discard, conflict resolution.
- History: commit list + commit detail/diff.
- Branches: local/remote, checkout, create, merge, delete; worktree badge.
- Pull requests: list + detail; create, review, merge.
- Issues/releases: lists with filters and links.

### 10.2 Improvements

- **Not a repository:** do not show a full-page error. Show a calm empty state: “This folder isn’t a Git repository.” Actions: “Choose another folder”, “Open project”, “Initialize repository” (explicit, with confirmation). Hide branch/ahead/behind labels that do not apply.
- **Turn attribution:** if a session is active, show “Changes from this session” first, with a link to the turn review; full working tree second.
- **Partial staging:** line/hunk selection in the diff, like GitHub Desktop; phase 2.
- **Keyboard:** `J/K` files, `[`/`]` hunks, `Space` stage/unstage, `C` commit, `P` push. Show hints in tooltips.
- **Destructive actions:** use the app dialog, not `window.confirm`; show the exact command and affected files; offer undo where possible.
- **AI commit message:** keep, but show the diff it used and let the user edit before commit; never auto-commit.
- **Empty states:** no commits, no branches, no remote, no GitHub auth — each with one clear next action.

---

## 11. Settings

### 11.1 Structure

| Section | Contents |
|---|---|
| General | Language, startup view, default project, restore last session, confirmations. |
| Appearance | Theme (dark now, paper later), density, timeline detail default, font size, reduced motion. |
| Models & providers | Recommended connection (OpenCode Console / API key), configured providers, catalog refresh, custom provider, model defaults and favorites. |
| Permissions | Default mode, saved rules, recent decisions, workspace boundaries, network policy. |
| Notifications | Native notifications, sound, when backgrounded, categories (needs you, done, failed), do not disturb. |
| Keyboard | Shortcut reference, conflict detection, reset. |
| Workspace | Default folder, worktree root, ignored paths, snapshots/checkpoints, retention. |
| About & diagnostics | Version, server status, database path, logs, `doctor` output, export diagnostics, licences. |

### 11.2 Rules

- Every section has a title and a one-line description; rows have a label, a help line, and a control.
- No session token in General. The desktop shell handles the token; the browser build has a dedicated “Connect to server” screen.
- Provider setup starts with two recommended paths, not a 200-row list. The full catalog is searchable.
- A “Test connection” action for each configured provider shows latency and a model sample; failures are specific.
- Settings changes apply immediately where possible; destructive changes confirm.
- The keyboard reference is generated from the command registry, so it cannot drift.

---

## 12. Command palette

### 12.1 Anatomy

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ ⌘K   Fix auth tests · acme/api                                    esc        │
│ ┌──────────────────────────────────────────────────────────────────────────┐ │
│ │ Search sessions, files, commands…                                        │ │
│ ├──────────────────────────────────────────────────────────────────────────┤ │
│ │ THIS SESSION                                                             │ │
│ │  ▸ Review changes                                           ⌘⇧E          │ │
│ │  ▸ Open preview                                             ⌘⇧D          │ │
│ │  ▸ Change model                                             ⌘⇧M          │ │
│ │  ▸ Change permission mode                                   ⌘⇧A          │ │
│ │ GO TO                                                                    │ │
│ │  ▸ Inbox                                                     G I          │ │
│ │  ▸ Sessions                                                  G S          │ │
│ │  ▸ Projects                                                  G P          │ │
│ │ SESSIONS                                                                 │ │
│ │  ▸ Fix auth tests · acme/api · working 12m                              │ │
│ │  ▸ Review billing diff · acme/web · needs you 4m                        │ │
│ │ FILES                                                                    │ │
│ │  ▸ src/auth/session.test.ts                                             │ │
│ └──────────────────────────────────────────────────────────────────────────┘ │
│ ↑↓ navigate   ↵ open   ⇥ mode   esc close                         R-CODE     │
└──────────────────────────────────────────────────────────────────────────────┘
```

### 12.2 Rules

- Opens with the current context: session actions first, then go-to, sessions, files, commands, settings.
- Fuzzy match with match highlighting; rank by frecency and context.
- Nested pages for “Change model”, “Change permission mode”, “Move session”, “Theme”; breadcrumb at the top; Backspace returns.
- Preview on highlight for sessions (peek summary) and files (path + first lines).
- Every action shows its shortcut if it has one.
- No debounce for local results; async sources (sessions/files) use a 120 ms debounce and show a loading line.
- Empty: “No results. Try a session title, a file path, or a command.” plus a “Create session” action.
- `Esc` closes; `Tab` cycles modes; `Ctrl/⌘ Enter` opens in a new tab where applicable.

### 12.3 Modes

- **Commands** (default): actions and navigation.
- **Files:** fuzzy file search in the current project.
- **Sessions:** search titles, prompts, projects, branches.
- **Settings:** search setting labels and descriptions.

Use a small mode indicator on the left of the input; `Tab` cycles; typing stays in the same input.

---

## 13. Keyboard model

### 13.1 Global

| Key | Action |
|---|---|
| `Ctrl/⌘ K` | Command palette |
| `Ctrl/⌘ B` | Toggle context panel |
| `Ctrl/⌘ \` | Toggle signal rail |
| `Ctrl/⌘ N` | New session |
| `Ctrl/⌘ Shift N` | New session in current project |
| `G I` | Inbox |
| `G S` | Sessions |
| `G P` | Projects |
| `G ,` | Settings |
| `Ctrl/⌘ [` / `]` | Back / forward |
| `Ctrl/⌘ Shift T` | Reopen closed session |
| `Ctrl/⌘ 1..9` | Select session tab |
| `Ctrl/⌘ Tab` | Next session |
| `Ctrl/⌘ Shift Tab` | Previous session |
| `?` | Shortcut sheet |
| `Esc` | Close overlay / clear selection |

### 13.2 Lists

| Key | Action |
|---|---|
| `J` / `↓` | Next row |
| `K` / `↑` | Previous row |
| `Enter` | Open |
| `Space` | Peek |
| `X` | Select / deselect |
| `Shift+↑/↓` | Extend selection |
| `E` | Archive |
| `R` | Review |
| `A` | Approve (if the focused row is an approval) |
| `N` | Deny (if the focused row is an approval) |
| `Ctrl/⌘ A` | Select all |
| `Esc` | Clear selection |

### 13.3 Session

| Key | Action |
|---|---|
| `Enter` | Send (in composer) |
| `Shift+Enter` | Newline |
| `Ctrl/⌘ Enter` | Send from anywhere |
| `Ctrl/⌘ .` | Stop |
| `Ctrl/⌘ Shift E` | Review changes |
| `Ctrl/⌘ Shift D` | Preview |
| `Ctrl/⌘ F` | Find in session |
| `Alt+↑/↓` | Previous/next user turn |
| `End` | Jump to live |
| `Home` | First turn |
| `D` | Cycle timeline detail (timeline focus) |
| `Ctrl/⌘ Shift M` | Model picker |
| `Ctrl/⌘ Shift A` | Permission mode |
| `Y` / `N` | Allow / deny focused approval |
| `Ctrl/⌘ Shift C` | Copy last response |

### 13.4 Review

| Key | Action |
|---|---|
| `J/K` | Next/previous file |
| `[` / `]` | Previous/next hunk |
| `V` | Mark file viewed |
| `C` | Comment on line |
| `Ctrl/⌘ Enter` | Send review to agent |
| `Esc` | Back to conversation |

### 13.5 Rules

- Shortcuts never fire while typing in an input, textarea or contenteditable, except `Ctrl/⌘` combinations explicitly allowed.
- Single-key shortcuts only apply when the relevant list/timeline has focus; the focus ring makes the zone explicit.
- All shortcuts are defined in one registry with scope, label and description; the `?` sheet and settings are generated from it.
- Conflicts are detected at startup in development and surfaced in Settings → Keyboard.
- `Esc` never closes the app or discards a draft; it closes the topmost layer.

---

## 14. Notifications

- **Native** when the app is not focused: “Fix auth tests needs your approval” / “Refactor settings is done — review 4 files”.
- **In-app**: a quiet toast or status chip when focused; no modal.
- **Badge**: rail Inbox count and app dock badge (desktop) for items needing a person; not for every completed turn.
- **Sound**: optional, off by default; separate from any future music/audio; three cues (needs you, done, error).
- **Do not disturb**: suppress native notifications and sound; keep the inbox.
- **Click**: focuses the app and opens the session, scrolled to the pending item or turn summary.
- **Coalescing**: one notification per session state change; do not notify for every streamed message. If several sessions finish within 30 s, group them (“3 sessions finished”).

---

## 15. Mobile

### 15.1 Structure

- Bottom navigation: Inbox, Sessions, Projects, Settings. (Search is in the header.)
- The rail/context panel disappear; the stage is full width.
- Session header collapses to: back, title, status; actions in an overflow sheet.
- Surface tabs remain, horizontally scrollable if needed (but no clipped tabs).
- Signal rail becomes a “Details” bottom sheet with Status, Turn, Context, Queue, Files.
- Composer is fixed above the safe area; attachments/chips wrap.
- Approval and question cards become bottom sheets with the same content and actions.
- Review uses a unified diff with file accordions; comments are a bottom sheet.
- Preview is full-screen with a compact toolbar; element inspector is a sheet.
- Tabs become a session switcher sheet; no horizontal tab strip.

### 15.2 Rules

- Touch targets ≥ 44 px.
- No hover-only actions; row actions are always visible or in a menu.
- No horizontal scroll on the page; code blocks and diffs scroll internally.
- One column; the task comes before telemetry.
- Native share/copy where possible.
- The mobile app is a supervision surface, not a full review workstation; “Open on desktop” is a valid action for large diffs.

---

## 16. Empty, loading, error and offline states

| State | Rule |
|---|---|
| Loading | Skeletons in the shape of the content (rows, turn blocks), no spinner-only pages. Keep the header and composer stable. |
| Empty | Explain what would appear, why it is empty, and one primary action. No marketing copy. |
| Error | Specific: what failed, where, what to do; include a request ID or log path; retry. |
| Offline | Preserve drafts and queue; show the exact unavailable provider/server; retry with backoff; do not pretend work is running. |
| Permission denied | Show the tool/path and the policy that denied it; offer “Open permissions”, “Retry with different approach”. |
| No provider | Disable the composer with a clear “Connect a provider” action; do not let the user type into a dead end. |
| No project | “Open a project” with native picker; show recent projects. |
| Read-only | Explain import/adoption; “Adopt” is explicit and describes what becomes writable. |
| Stale/expired | Mark the session/turn as stale; never show a spinner forever. |

---

## 17. Vocabulary and copy

### 17.1 Product vocabulary

| Term | Meaning | Do not use |
|---|---|---|
| Project | A directory/workspace | Workspace (except in technical copy), repo (unless Git) |
| Session | A durable line of work with history | Chat, thread, conversation (as the object) |
| Turn | One prompt → one agent run → one result | Message, exchange, iteration |
| Run | The agent execution inside a turn | Job, task |
| Activity | What the agent did (tools, thoughts, commands) | Steps, logs |
| Change set | Files/hunks attributable to a turn | Diff (as the object) |
| Review | The act of inspecting and deciding on a change set | Approve (reserved for permissions) |
| Inbox | The cross-project attention queue | Home, dashboard |
| Preview | The live rendered project | Studio (feature name only), browser |
| Approval | A permission decision | Permission popup |
| Queue | Messages waiting to be sent | Inbox (reserved for attention) |
| Steer | Deliver a queued message at the next safe boundary | Interrupt (reserved for stop) |

### 17.2 French/English

| English | French | Notes |
|---|---|---|
| Inbox | À traiter | Section label; “Boîte de réception” is too long. |
| Needs you | Action requise | Status; “À vous” is too vague. |
| Working | En cours | |
| Done | Terminé | |
| Reviewed | Relu | |
| Idle | Au repos | |
| Failed | Échec | |
| Turn | Tour | Define in the glossary; short and distinct. |
| Review changes | Relire les changements | |
| Preview | Aperçu | |
| Permission mode | Mode d’autorisation | |
| Session | Session | |
| Project | Projet | |

Rules:

- One language per locale; no English labels inside French sentences except product names (Git, GitHub, OpenCode, Studio, MCP).
- Sentence case for headings, labels and buttons; uppercase only for micro-labels and status chips.
- Errors name the object and the action: “Couldn’t open the preview: port 5173 is already in use.”
- Empty states are statements, not questions: “No sessions in this project.”
- No exclamation marks; no “Oops”; no “Great job”.

---

## 18. Acceptance criteria for the architecture

The experience architecture is correct when:

- [ ] A user can open the app and identify the next action in under 5 seconds with 10 active sessions.
- [ ] A session’s state is visible from the rail, the inbox, the session header, and the tab, consistently.
- [ ] A turn can be understood at a glance: outcome, duration, files, evidence; detail is optional.
- [ ] An approval can be decided with the exact input, risk, and scope visible; deny-with-instruction works.
- [ ] A queued message survives stop, failure, navigation and app restart.
- [ ] A user can switch between 5 sessions without losing draft, scroll or context.
- [ ] Review opens from the turn summary in one action; the diff is attributed to the turn.
- [ ] Preview selection becomes a context chip with a human label.
- [ ] Every core action has a keyboard path and a visible mouse path.
- [ ] No surface depends on hover alone; no destructive action uses `window.confirm`.
- [ ] The mobile layout has no horizontal page scroll and no clipped tabs.
