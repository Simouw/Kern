# 02 — Research

This is not a survey of screenshots. Each reference was cloned and read at the commit below; the mechanics that matter were traced to specific files. Public, proprietary products were studied through their documentation, changelogs and observable behaviour, not their source. R-Code itself was audited at HEAD `db95394` plus the uncommitted working-tree changes present on 13 November 2026.

---

## 1. Method and coverage

**Questions asked of every reference**

1. What user problem does this interaction solve?
2. What is the underlying mechanic — not the visual style?
3. What is the state model behind it?
4. What does it cost (complexity, performance, learning, accessibility)?
5. Where does it fail or become fragile?
6. What would R-Code need to do differently to make it better for **agent supervision**?

**Evidence levels**

- **Verified** — read in the repository at the pinned commit.
- **Observed** — seen in a running app or its public documentation.
- **Inferred** — a design judgement; not a claim about the reference.

### Repositories inspected

| Reference | Commit | What was inspected | Licence | Why it matters to R-Code |
|---|---|---|---|---|
| [OpenCode](https://github.com/anomalyco/opencode) | `83960f8a` | `packages/session-ui` timeline projection, detail presets, tool groups, shell/thought rows, `packages/app` shell, tabs, inbox, command palette | MIT | Closest agent interaction model; R-Code already speaks its protocol. |
| [Zed](https://github.com/zed-industries/zed) | `dc93abc` | `crates/agent_ui` agent panel, conversation view, message queue, subagent cards, thread search, agent diff, command palette, docs for parallel agents | GPL-3.0 / AGPL-3.0 | Best native keyboard/perf model and review mechanics. |
| [T3 Code](https://github.com/pingdotgg/t3code) | `1a4a299` | thread inbox/settled sections, permission modes, turn diffs/checkpoints, composer context, thread details, command palette, docs | MIT | Most complete “control plane” model; closest to R-Code’s supervision goal. |
| [Jean](https://github.com/coollabsio/jean) | `1d53d3c` | Tauri/Rust/React architecture, agent inbox, approvals, checkpoints, diff review, session tabs, context mentions | Apache-2.0 | Closest technical stack to R-Code. |
| [diri](https://github.com/cristicretu/diri) | `ab0bfdc` | Rust/GPUI session status reducer, attention states, sidebar rows, persistent holders, worktrees, git review | AGPL-3.0 | Best status/attention taxonomy for many parallel sessions. |
| [Onlook](https://github.com/onlook-dev/onlook) | `423e2e9` | canvas overlay, selection/hover/insert rects, measurement, editor bar, contextual buttons, chat panel, layers | Apache-2.0 | Visual context mechanics for Studio. |
| [GitButler](https://github.com/gitbutlerapp/gitbutler) | `edb574d` | branch/commit cards, drag/drop handlers, commit box, diff view, stack model | FSL-1.1 (not open source in the OSI sense) | Direct manipulation of change sets; use ideas only, not code. |
| [GitHub Desktop](https://github.com/desktop/desktop) | `3700c7f` | changes sidebar, line selection, diff switching, commit flow, history | MIT | Progressive disclosure and approachable Git. |
| [SourceGit](https://github.com/sourcegit-scm/sourcegit) | `2735a8a` | icon rail, working copy split, diff block navigation, command palettes, high-density toolbars | MIT | Dense navigation and diff navigation. |
| [Twenty](https://github.com/twentyhq/twenty) | `5790309` | `DESIGN.md`, command menu, side panel, navigation drawer, AI chat rules, states/copy | AGPL-3.0 (mostly) | A model for a written design system and interaction discipline. |
| [Cline](https://github.com/cline/cline) | `72b3d71` | chat rows, approval/auto-approve, diff edit rows, task header, context window | Apache-2.0 | Human-in-the-loop approvals and diff legibility. |

### Additional references (public UX/documentation)

- [Linear](https://linear.app) — contextual command menu, keyboard grammar, Peek, density, speed. Proprietary; studied via docs/changelog/teardown articles.
- [Conductor](https://www.conductor.build/docs) — workspace-per-task, diff review, parallel agents, merge/archive.
- [Paradev](https://paradev.com), [Nimbalyst](https://docs.nimbalyst.com), [Vibe Kanban](https://github.com/BloopAI/vibe-kanban) — the parallel-agent dashboard category.
- [Warp](https://docs.warp.dev) — blocks, context attachment, prompt queueing, conversation forking, interactive review.
- [Raycast](https://raycast.com) — command palette as a product surface (observed).
- [Figma](https://figma.com) — direct manipulation, selection tools, property inspectors (observed).

**Not done:** no proprietary code was copied or decompiled. GitButler’s FSL and Zed’s GPL/AGPL mean ideas and interaction patterns only; verify licence before reusing any code.

---

## 2. Verified mechanics, reference by reference

### 2.1 OpenCode — the timeline as a projection, not a list

OpenCode’s new app is the most directly relevant implementation because it solves the same problem R-Code has: an agent produces a long, noisy event stream, and a person must understand it without reading everything.

**Mechanic 1 — detail presets.** `packages/session-ui/src/timeline/detail.ts` defines seven categories (`shell`, `edit`, `thinking`, `subagents`, `notices`, `tools`, `commentary`), each with a placement (`separate`, `grouped`, `hidden`) and, for some, an expansion (`collapsed`, `expanded`). It ships five presets: `everything`, `detailed`, `compact`, `quiet`, `text-only`.

Why it works: it separates **what exists** from **how much is shown**. The user can choose a density without losing data, and the product can default intelligently (detailed while working, compact when reviewing). It also gives a principled answer to “should I hide tool calls?” — categories, not a single global toggle.

Source: [detail.ts](https://github.com/anomalyco/opencode/blob/83960f8a56b2f2b8ad0b751f23baaf9d0eb65ad9/packages/session-ui/src/timeline/detail.ts)

**Mechanic 2 — semantic tool rules.** `timeline-next/rules.ts` maps each tool to a mode (`explore`, `edit`, `run`, `tool`) and a layout (`line`, `file`, `event`). Reads/searches become one-line activity; edits become file cards; shell commands become run rows; subagents/background shells become events. Unknown tools fall back to a line.

Why it works: the timeline speaks the user’s language (“Explored 3 files · 2 commands”) instead of exposing tool names. It is also extensible: a new tool needs one rule, not a new component.

Source: [rules.ts](https://github.com/anomalyco/opencode/blob/83960f8a56b2f2b8ad0b751f23baaf9d0eb65ad9/packages/session-ui/src/timeline-next/rules.ts)

**Mechanic 3 — activity groups.** `timeline-next/tools/context-group.tsx` folds consecutive calls into one group row, with a label built from verbs and counts. It handles “thoughts only” (render the thoughts, not a group), “work only” (render an events row, not a group), and nested work runs (“Started 3 subagents”). Collapsing from a stuck header scrolls first so the header does not jump.

Why it works: it reduces a 30-row exploration to one row, while preserving order and allowing expansion. The “only” cases prevent empty or redundant groups — a common failure in naive grouping.

Source: [context-group.tsx](https://github.com/anomalyco/opencode/blob/83960f8a56b2f2b8ad0b751f23baaf9d0eb65ad9/packages/session-ui/src/timeline-next/tools/context-group.tsx)

**Mechanic 4 — spacing by meaning.** `timeline-next/spacing.ts` assigns gaps by block (`user`, `agent`, `event`) and item (`prose`, `line`): small between activity rows, medium between the agent’s words and its activity, large around each user action. Turn gaps are excluded so consecutive user messages stay together.

Why it works: spacing becomes information. The eye can see “this is one stretch of agent work” without borders or cards. This is a direct improvement over R-Code’s uniform 26 px gap.

Source: [spacing.ts](https://github.com/anomalyco/opencode/blob/83960f8a56b2f2b8ad0b751f23baaf9d0eb65ad9/packages/session-ui/src/timeline-next/spacing.ts)

**Mechanic 5 — a status line, not a spinner.** `timeline-next/status.ts` distinguishes `waitingApproval`, `waitingAnswer`, `waitingShell`, and `working`. `status-line.tsx` keeps a stable lane height and lets a live thought take the line’s place.

Why it works: “working” is not enough. The user needs to know whether the agent is waiting on them, on a shell, or on the model. A stable lane prevents layout jumps.

Source: [status.ts](https://github.com/anomalyco/opencode/blob/83960f8a56b2f2b8ad0b751f23baaf9d0eb65ad9/packages/session-ui/src/timeline-next/status.ts), [status-line.tsx](https://github.com/anomalyco/opencode/blob/83960f8a56b2f2b8ad0b751f23baaf9d0eb65ad9/packages/session-ui/src/timeline-next/status-line.tsx)

**Mechanic 6 — inbox statuses.** `packages/app/src/shell/titlebar/inbox-model.ts` defines `approval | input | working | failed | done | ready`. It groups needs (oldest first), unread (newest first), read, and working. It uses live `permission.asked` / `form.created` events to age requests, and a separate notification store for unread.

Why it works: the sidebar is a queue, not a list. The ordering is intentional: waiting-on-you oldest first (so nothing starves), unread newest first (so recent news wins), working by start time.

Source: [inbox-model.ts](https://github.com/anomalyco/opencode/blob/83960f8a56b2f2b8ad0b751f23baaf9d0eb65ad9/packages/app/src/shell/titlebar/inbox-model.ts), [inbox.tsx](https://github.com/anomalyco/opencode/blob/83960f8a56b2f2b8ad0b751f23baaf9d0eb65ad9/packages/app/src/shell/titlebar/inbox.tsx)

**Mechanic 7 — contextual command palette.** `packages/app/src/shell/commands/palette.ts` supports commands, files, sessions and settings in one palette. It has preferred command entries, recent files, session search with debounce, settings search, fuzzy matching with highlight, and a preview/highlight hook (`onHighlight`) that can apply and revert a command preview.

Why it works: the palette is not a list of actions; it is a search surface over the app’s objects. The preview hook lets arrow-key navigation show the result before committing.

Source: [palette.ts](https://github.com/anomalyco/opencode/blob/83960f8a56b2f2b8ad0b751f23baaf9d0eb65ad9/packages/app/src/shell/commands/palette.ts), [dialog.tsx](https://github.com/anomalyco/opencode/blob/83960f8a56b2f2b8ad0b751f23baaf9d0eb65ad9/packages/app/src/shell/commands/dialog.tsx)

**Limitations / what not to copy**

- The new OpenCode UI is extremely sophisticated and state-machine-heavy (hundreds of tests). R-Code does not need five detail presets or a full multi-server runtime on day one.
- Its timeline has many special cases (steer arrival, nested rails, patch grouping) that assume a mature client store. Porting the visuals without the state model would be fragile.
- The inbox’s `ready` state can become a large “read” pile; R-Code should separate “idle” from “reviewed” more explicitly.

---

### 2.2 Zed — the agent panel as a native, keyboard-first workspace

**Mechanic 1 — message queue with steer.** `crates/agent_ui/src/conversation_view/message_queue.rs` is a small state machine: entries are FIFO; `steer` marks a message to interrupt at the next turn boundary; `AutoProcess`, `Paused`, and `AbsorbingCancel` prevent double-sends; “Send Now” cancels the current generation; stopping pauses the queue rather than clearing it.

Why it works: it treats the queue as a first-class conversation object. It respects the difference between “wait until done” and “interrupt at a safe point”. It handles the cancellation edge case explicitly.

Source: [message_queue.rs](https://github.com/zed-industries/zed/blob/dc93abce2fa6c0bf349d425310db4884aa953467/crates/agent_ui/src/conversation_view/message_queue.rs)

**Mechanic 2 — review changes as a workspace item.** `crates/agent_ui/src/agent_diff.rs` opens a special multi-buffer diff pane for the thread. Each hunk can be kept or rejected; the pane subscribes to the thread’s action log and updates excerpts as the agent edits. The docs describe an accordion above the composer and a `Review Changes` action.

Why it works: review is not a modal or a separate app; it is a workspace surface tied to the thread. Hunks are the unit of decision. The user can accept/reject part of the agent’s work.

Source: [agent_diff.rs](https://github.com/zed-industries/zed/blob/dc93abce2fa6c0bf349d425310db4884aa953467/crates/agent_ui/src/agent_diff.rs), [agent-panel.md](https://github.com/zed-industries/zed/blob/dc93abce2fa6c0bf349d425310db4884aa953467/docs/src/ai/agent-panel.md)

**Mechanic 3 — thread search.** `conversation_view/thread_search_bar.rs` searches markdown and past-message editors, highlights matches, and navigates next/previous. It debounces streaming updates but handles query edits immediately.

Why it works: long agent threads become navigable. Search is a basic expectation in a work record, and R-Code has none.

**Mechanic 4 — worktree isolation.** `docs/src/ai/parallel-agents.md` describes one thread per project, optional Git worktree isolation, thread history, restore, archive, and “thread switcher” cycling. Worktrees are created detached, so branches are not accidentally shared.

Why it works: parallel agents need isolation without a separate project concept. History/restore makes experimentation safe.

**Mechanic 5 — follow the agent.** The agent panel can “follow” the file the agent touches, and holding Cmd/Ctrl when submitting enables it.

Why it works: it gives the user a sense of presence without requiring them to read every tool call. R-Code could use the same idea for the signal rail (“Following: src/foo.ts”) rather than moving an editor.

**Limitations / what not to copy**

- Zed is an editor first; its agent panel inherits editor primitives (multi-buffers, excerpts, splittable editors). R-Code should not build an editor to get review.
- The queue is powerful but has many states; R-Code needs a simpler visible model (Queued / Steer / Send now) with clear defaults.
- Thread history is tied to worktrees and local project state; R-Code needs a project/session model that works for non-Git directories too.

---

### 2.3 T3 Code — the control plane for durable agent work

T3 Code is the clearest expression of the category R-Code belongs to.

**Mechanic 1 — durable intent and projections.** `docs/internals/overview.md` describes commands, events, projections, command receipts and an outbox effect worker. A command acknowledgement means intent committed, not that the provider finished. Provider turns, checkpoints and diff settling are separate milestones.

Why it works: the UI can show a truthful state (“Accepted”, “Running”, “Checkpointing”, “Settled”) instead of conflating “request sent” with “work done”. It also makes retries idempotent.

**Mechanic 2 — inbox/settled sections.** `Sidebar.logic.ts` defines `pinned | active | working | snoozed | settled`; `resolveSidebarThreadSection` maps state. Working threads cannot be dragged into settled; settling the current thread navigates to the next. Snooze has a wake time and a clock.

Why it works: “done” is a place work goes, not just a status. Dragging to settle is a direct, satisfying way to clear the queue. Snooze handles “not now” without archiving.

Source: [Sidebar.logic.ts](https://github.com/pingdotgg/t3code/blob/1a4a29998be205ad8fbb8dd6eefc2a730f025ca5/apps/web/src/components/Sidebar.logic.ts)

**Mechanic 3 — permission modes.** `docs/user/permission-modes.md` defines Supervised, Auto-accept edits, Auto, Full access. Modes are per-thread, with project/env defaults and managed caps. Provider differences are documented; the UI still shows the mode next to the model.

Why it works: it turns a binary prompt into a policy. The user chooses the level of oversight per task, not per action. It also acknowledges that providers enforce permissions differently.

**Mechanic 4 — turn diffs and checkpoints.** `apps/server/src/checkpointing/CheckpointStore.ts` captures workspace state as hidden Git refs, restores it, and diffs two checkpoints. `docs/user/source-control.md` explains that a turn’s changed files and diff show only the turn’s own work; files brought in by a pull/merge are excluded.

Why it works: the review unit is the turn, not the whole working tree. Checkpoints make revert and per-turn diff possible without polluting the user’s branch.

**Mechanic 5 — composer context records.** `docs/internals/glossary.md` distinguishes context records (typed payload, keyed by `contextId`), context references (inline `t3-context://` links), attachment bindings and the attachment inventory. A record never holds bytes; an attachment ID can change without changing `contextId`.

Why it works: context is durable and referenceable. A prompt can carry a file, image, issue or diff without duplicating content in the transcript; the UI can re-render chips after reload.

**Mechanic 6 — pending approval row.** `TimelinePendingApprovalRow.tsx` renders approvals as a work-log row with an icon, the exact detail, the reason/application, “Waiting for approval”, inline actions, and a popover explaining a full-access override. It distinguishes live vs. gone provider processes.

Why it works: the approval is part of the timeline, not a global banner. It explains what will happen and why.

**Limitations / what not to copy**

- T3 Code’s orchestration is a multi-environment, multi-client system; R-Code is a single local process. Do not import the full command/effect architecture.
- Its thread sections (pinned/active/working/snoozed/settled) are more elaborate than R-Code needs at first; start with Needs you / Working / Done / Idle / Archived.
- Hidden Git refs only work in Git repositories. R-Code must also support plain directories.

---

### 2.4 Jean — the closest technical and product sibling

Jean is a Tauri v2 + Rust + React desktop app for running many CLI agents in worktrees. Its UI already contains many of the pieces R-Code lacks.

**Verified mechanics**

- `AgentInbox.tsx`: notifications from `notify_user` are split into unread/read, with level dots (`action`, `error`, `info`), relative time, and a dialog preview.
- `AgentActivity.tsx`: approvals and changes are separate sections; approvals describe the action in human terms (“Delete worktree X”, “Merge the pull request of Y”), with Approve/Deny and a result state. Changes can be reverted.
- `AgentQuestionCard.tsx`: agent questions use the same question card as chat, with single/multi-select and “submit on select”.
- `AgentsSidebar.tsx`: one status dot per row, most urgent first: attention (pending approvals/waiting), unread, working. This is a compact, effective encoding.
- `CheckpointsTabView`, `ChatSearchBar`, `ContextMentionPopover`, `GitDiffModal`, `FileEditsDiffModal`, `SubSessionPanel`: review, search, mentions, subagents and diff are all first-class.
- Architecture: Tauri shell, Rust backend, React UI, worktrees, session tabs, remote servers. This is close enough to R-Code that its choices are a useful sanity check.

**Limitations**

- Feature surface is very large; the UI risks becoming a control panel for everything. R-Code should be more opinionated.
- React/Tailwind/shadcn visual language is generic; R-Code’s identity is stronger.
- Some patterns (magic commands, GitHub/Linear/Sentry integrations) are out of scope for R-Code’s next phase.

---

### 2.5 diri — the best status model for many agents

diri is a Rust/GPUI desktop app that runs many agent CLIs. Its hardest-won logic is the **status reducer**.

**Verified mechanics**

- `crates/diri-engine/src/status/mod.rs` funnels hooks, screen observations, PTY activity, process exit and ticks into one canonical status. It has explicit authority modes (hooks-primary, screen-primary, process-only), debounce timings, startup grace, blocker arbitration, and subagent isolation.
- `crates/diri-app/src/session_presentation.rs` maps status to attention states: `Working`, `ShellsRunning`, `NeedsInput { destructive }`, `DoneUnseen`, `Hibernated`, `IdleSeen`, `None`. The sidebar shows one mark per row: working animation, warning for needs-input (danger tint if destructive), check for done-unseen, moon for hibernated.
- `blocker_line` replaces the row title with the actual question/permission when known, but keeps the title for generic/secret prompts.
- Rows show a second line under the Activity filter: what the session is doing/left for you, and since when.

Why it works: it distinguishes **waiting on the user** from **working**, **done but unseen**, **shells still running**, and **hibernated**. It also avoids flicker with debounce and startup grace. The destructive tint is a real safety signal.

**Limitations**

- The implementation is terminal-centric and manifest-driven; R-Code has structured tool events, so it can derive status more directly.
- AGPL-3.0: ideas only unless R-Code’s licence is compatible.
- Its sidebar is extremely optimized (cached rows, pre-rasterized frames); R-Code does not need that level of GPUI engineering in a webview.

---

### 2.6 Onlook — visual context as direct manipulation

**Verified mechanics**

- `canvas/overlay/index.tsx` layers hover, click, insert, measurement, text editing, snap guidelines and overlay buttons over a live preview.
- `overlay/elements/rect/click.tsx` renders selection rects with margin/padding labels, resize handles and computed styles.
- `overlay/elements/buttons/index.tsx` places a mini chat/code action directly above the selected element, with animation and viewport-aware positioning.
- `editor-bar/index.tsx` shows a contextual property bar that changes by selection type (text, div, frame).
- The canvas supports zoom/pan, drag-select, frame device sizes and recenter.

Why it works: the visual object is the interface. The user points at what they mean, and the action appears there. This is much faster than describing a selector in text.

**Limitations**

- Onlook is a design editor; R-Code should not become one. The valuable part is **selection as context** and **measurement/annotation**, not CSS editing.
- Its overlay is web-only and coupled to its editor engine; R-Code’s inspector bridge is simpler and should stay simple.
- Multi-select, snapshots and comments need careful performance and accessibility work.

---

### 2.7 GitButler — direct manipulation of change sets

**Verified mechanics**

- Branch and commit cards are drop targets with explicit handlers (`MoveCommitDzHandler`, `ReorderCommitDzHandler`, `StartCommitDzHandler`). The overlay label says what will happen (“Move here”, “Reorder here”, “Start commit”).
- `CommitListItem.svelte` supports selection, multi-select with Cmd/Ctrl and Shift range, drag handles, inline changed files, conflict indicators and a context menu.
- `NewCommitView.svelte` commits into a planned placement (`relativeTo`, `side`) with a branch/stack choice; it handles hooks, rejected changes and analytics.
- The UI is built around a “lane/stack” mental model, with commits as movable objects.

Why it works: it makes a complex state (stacked branches, commit placement) tangible. Dragging a commit is easier than remembering rebase semantics.

**Limitations**

- FSL licence: do not copy code. The interaction model is also opinionated and can be confusing to Git users; R-Code should use direct manipulation only where it is obvious (stage/unstage, include/exclude a file, reorder queue), not for a full virtual-branch system.
- GitButler assumes Git; R-Code supports plain directories.

---

### 2.8 GitHub Desktop — progressive disclosure for Git

**Verified mechanics**

- Changes sidebar combines a commit message box, file list, and diff; line-level selection lets the user stage part of a file.
- `Changes.tsx` separates line selection from commit-in-progress and whitespace settings.
- The app shell is a repository switcher plus a focused repository view; dialogs are used for infrequent, risky operations.
- History and compare are separate modes, not mixed into the working tree.

Why it works: it hides Git’s conceptual depth until needed, then exposes precise controls (line staging) where they matter. The commit flow is a clear sequence.

**Limitations**

- Electron/React legacy and a very form-like UI; not a model for R-Code’s visual identity.
- It is repository-centric, not turn-centric; R-Code should attribute changes to the agent turn.

---

### 2.9 SourceGit — density done deliberately

**Verified mechanics**

- A 49 px icon rail switches between Dashboard, Working Copy, Stashes, etc., with counts and in-progress indicators.
- Working copy is a resizable split: changes list + diff, with filters, stage/unstage, per-file actions, and keyboard hints in tooltips.
- Diff view has first/previous/next/last change navigation, unified/split, block navigation and line counts.
- Multiple focused command palettes exist for files, branches, merges and blame, rather than one undifferentiated list.

Why it works: high information density is paired with strong navigation. The user always knows where they are and how to jump to the next change.

**Limitations**

- Dense to the point of being intimidating for newcomers; R-Code needs a calmer default with progressive disclosure.
- Desktop toolkit look; not transferable visually.

---

### 2.10 Twenty — a written design system as an engineering artifact

Twenty’s `DESIGN.md` is a model for how to keep a redesign coherent:

- It defines values in code (`packages/twenty-ui/design-tokens`), not in a static style guide.
- It states the product’s feel (“calm, dense, keyboard-first workspace”), the four landmarks, colour roles, type scale, 4 px grid, control heights, border ownership, elevation, shapes, motion, iconography, component reuse rules, command menu order, side panel anatomy, settings structure, AI chat rules, states and copy rules.
- Its AI chat rules are directly relevant: tool calls stay out of the answer, collapse into monochrome thinking steps (“Worked for 12s”), results surface as chips; a pending question or approval replaces the composer; hover actions are limited and consistent.

Why it works: it gives every future screen a default. It also resolves conflicts (“code on main is right”; “follow the rule rather than an older screen that breaks it”).

**Limitations**

- AGPL-3.0 and a different product category; do not copy its visual language. Adopt the discipline, not the components.
- Its 13 px root and CRM density are not a universal answer; R-Code needs its own scale.

---

### 2.11 Cline — human-in-the-loop approvals and diff rows

**Verified mechanics**

- Auto-approve settings are a first-class bar above the composer, with a modal listing actions and sub-actions. The bar shows exactly what is auto-approved (“None” when nothing).
- `DiffEditRow.tsx` parses patches into per-file blocks, shows action icons (add/delete/edit), line numbers, streaming auto-scroll with a “follow live” edge, and an “open file” affordance.
- `ChatRow.tsx` is a large switch over message/tool types, with each row knowing its expansion, last-modified state and scroll behavior.
- `TaskHeader` exposes tokens, cost, context window and compaction.

Why it works: the user can see and change the automation policy without leaving the task. Diffs are legible at a glance.

**Limitations**

- The webview is extremely dense and VS Code-themed; the information hierarchy is optimized for a sidebar, not a full app.
- Many row types and special cases; R-Code should start with a smaller, more semantic set.

---

## 3. Additional category evidence

### Linear — context before inventory

Linear’s command menu opens **on the object in front of you**. The first group is about that issue; the menu title carries the issue identifier and title. Backspace with an empty field returns to the workspace. Arrow keys move one active row; focus never leaves the input. Shortcuts are shown on the right; context menus teach them. Peek (Space) previews an item without opening it.

Sources: [Linear command menu teardown](https://www.raphaelsalaja.com/work/command-menu), [Peek docs](https://linear.app/docs/peek), [contextual menus](https://linear.app/blog/invisible-details).

**Takeaway:** R-Code’s palette should open on the current session: “This session” actions first, then go-to, sessions, files, settings. It should not be a flat global list.

### Warp — blocks and context chips

Warp groups every command and output into a **block** that can be copied, searched, filtered, bookmarked, shared and re-run. Blocks can be attached as context to an agent conversation; an error block offers “attach this output”. Agent conversations have prompt queueing, conversation forking, code diffs and interactive review.

Sources: [Blocks](https://docs.warp.dev/terminal/blocks), [Terminal and Agent modes](https://docs.warp.dev/terminal), [Interacting with agents](https://docs.warp.dev/agents/local-agents/interacting-with-agents).

**Takeaway:** R-Code’s timeline should treat a shell command + output as one block object, and the composer should accept “attach this failed command” as a first-class chip.

### Conductor / Paradev / Nimbalyst / Vibe Kanban — workspace per task

The parallel-agent category converges on:

- one workspace/worktree per independent task;
- a sidebar or board that shows working / waiting / done;
- diff review before merge;
- a merge/archive flow;
- setup/run scripts per workspace;
- notifications when an agent needs you.

Sources: [Conductor docs](https://www.conductor.build/docs), [Paradev](https://paradev.com), [Nimbalyst](https://docs.nimbalyst.com), [Vibe Kanban](https://github.com/BloopAI/vibe-kanban).

**Takeaway:** R-Code does not need a kanban board or a cloud. It needs the **status + review + isolation** core of this category, expressed in its own single-user, local-first model.

---

## 4. The mechanics worth taking

The table below is the synthesis. “Take” means the principle, not the implementation; “Improve” is what R-Code can do better.

| # | Mechanic | Where verified | Why it works | R-Code improvement |
|---|---|---|---|---|
| 1 | Attention-first inbox with `needs approval / needs answer / failed / working / done / idle` | OpenCode, diri, T3, Jean | Turns a list into a queue; answers “what needs me?” | Add `unreviewed` and `reviewed` to separate “done” from “accepted”; make review the next action, not a separate page. |
| 2 | Turn as the unit of work, with checkpoint + diff | T3, Zed | Review, revert and attribution become possible | Make the turn summary a first-class UI object with evidence (tests/lint/build), not just files. |
| 3 | Activity grouping by semantic mode (explore/edit/run/event) | OpenCode | Reduces noise without hiding data | Use three groups (Explored / Changed / Ran) and a single “Details” control; keep tool names in the expanded row. |
| 4 | Detail presets | OpenCode | User controls density without losing data | Offer Compact / Standard / Full, persisted per user, with a smart default by state. |
| 5 | Status line + current action + elapsed time | OpenCode, diri, T3 | “Working” alone is not informative | Show the concrete action (“Running tests”, “Editing src/foo.ts”) and a stable lane. |
| 6 | Queue with steer / send now / pause | Zed, T3, Warp | Prevents lost prompts and respects turn boundaries | Persist the queue; show it as editable rows; never clear on stop/failure; “Steer” only when the engine can honor it. |
| 7 | Inline approval with exact effect and scope | T3, Jean, Cline | Users can judge instead of guessing | Add risk, working directory, diff/command preview, scope (once/session/project), and deny-with-instruction. |
| 8 | Permission modes | T3, Cline | Policy per task beats a prompt per action | Offer Supervised / Auto-edit / Full, but make the mode visible and auditable; never silently escalate. |
| 9 | Turn diff / hunk review | Zed, T3, GitButler, GitHub Desktop | Review is the real bottleneck of agent work | Start with file-level turn diff + whole-turn revert; add hunk-level later. |
| 10 | Direct manipulation where state is visual | GitButler, Onlook | Faster than forms for spatial state | Use drag for queue reorder and file include/exclude; not for a full virtual-branch system. |
| 11 | Contextual command palette with nested pages + preview | Linear, OpenCode, Zed | One shortcut becomes the whole app | Context-scoped groups, files/settings/sessions, recents, shortcut hints, preview on highlight. |
| 12 | Keyboard grammar + contextual hints | Linear, SourceGit, Zed | Power users get speed; newcomers learn | G-chords for go-to, single keys in lists, shortcut chips in menus, “?” help. |
| 13 | Tabs + history + recently closed + drafts | OpenCode, Zed, T3 | Context switching is the norm | Session tabs in a workbench bar; back/forward; restore drafts/scroll; “reopen closed session”. |
| 14 | Thread search | Zed, T3 | Long work records need find | Built-in timeline search with match count and next/prev. |
| 15 | Peek/preview without navigation | Linear | Keeps the list context | Space opens a session peek from inbox; arrow keys move; Esc closes. |
| 16 | Blocks as objects | Warp | Commands become reusable context | Treat command+output as a block; “Attach output” on errors; copy/re-run. |
| 17 | Visual selection + measurement | Onlook | Pointing is faster than describing | Studio selection becomes a context chip with element metadata, box, styles and optional screenshot. |
| 18 | Native desktop affordances | macOS/desktop conventions; Tauri | Trust and speed | Native folder picker, notifications, menu, window state, deep links, global shortcut. |
| 19 | Written design system with tokens in code | Twenty | Prevents drift; makes review possible | Add `docs/design` + token lint + component states; no ad-hoc hex/px. |
| 20 | Performance as product | Linear, Zed, T3, diri | Perceived speed is part of quality | Incremental event reducer, virtualization, optimistic composer, measured budgets. |

---

## 5. What to reject

| Pattern | Why it is tempting | Why R-Code should not take it |
|---|---|---|
| Full editor / IDE shell | Zed/Cursor familiarity | R-Code supervises agents; an editor adds enormous scope and pulls focus away from review. |
| Terminal emulator | Agent CLIs need terminals | R-Code has structured tools; a terminal is a separate product and a security surface. |
| Kanban board of tasks | Parallel-agent category | R-Code’s unit is a session/turn, not a ticket; a board adds ceremony for a solo local tool. |
| Full virtual-branch/stack UI | GitButler | Too much Git theory for the core loop; use direct manipulation only for obvious actions. |
| Cloud/remote execution | T3/Conductor | R-Code’s identity is local-first and single-binary; remote is a later, separate decision. |
| Endless configurability | Power users ask for it | Linear’s strength is opinionated defaults; every toggle is a support and testing cost. |
| Decorative animation / glass / gradients | “Modern” | Destroys the carbon/hairline identity and adds no information. |
| Chat bubbles everywhere | Familiar | The work record is not a messaging app; bubbles waste width and flatten hierarchy. |
| Auto-approve everything by default | Speed | Trust is the product; safe defaults and visible policy are the differentiator. |

---

## 6. Assumptions and gaps

- **Assumption:** R-Code’s users are primarily solo developers or small teams running local agents, not enterprises with managed policy. If enterprise arrives, permission modes need a policy layer.
- **Assumption:** Sessions are the right durable unit; “mission” in the schema is not yet a user-facing concept. We use “session” and “turn” and avoid introducing “mission” until it has a distinct job.
- **Gap:** We did not run Zed, T3, Jean or diri interactively at scale; findings are source- and docs-based. Their tests and comments are strong evidence, but real feel should be validated in a prototype.
- **Gap:** Linear is proprietary; its mechanics are inferred from public docs/teardowns, not source.
- **Gap:** We did not benchmark R-Code with a live provider; the real data is imported and read-only. Performance findings are structural (full refetch, no virtualization), not measured frame times.
- **Gap:** GitButler’s FSL and Zed’s GPL/AGPL mean the plan must be implemented from principles, not ported code. Any code reuse needs a licence review.
- **Gap:** Visual design is a proposal, not user-tested. The prototype is the next evidence step.

---

## 7. Research conclusion

The best products in this category are not winning because of a component library. They win because they have a **state model that matches the user’s job**:

- Linear: issue + state + context-scoped commands.
- Zed: thread + queue + turn diff + worktree.
- T3: thread + command/event + checkpoint + settled.
- OpenCode: session + message/part projection + detail presets + inbox.
- diri: session + canonical status + attention.
- Warp: block + conversation + context.
- Onlook: element + selection + overlay action.

R-Code already has the raw material: sessions, messages, parts, tools, permissions, Studio, Git, events. What it lacks is the **product-level state model** that turns those primitives into a supervised work experience. The redesign is therefore primarily an information and interaction architecture change, with a visual system refinement — not a cosmetic reskin.

The next document defines that model.
