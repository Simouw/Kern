# 07 — Roadmap

The roadmap is ordered by **user risk removed per unit of engineering**, not by visual novelty. Each phase ships a usable experience and leaves the product in a coherent state.

**Assumption:** one to two engineers plus design/QA support. Person-weeks are estimates for that shape; double them for a single engineer without design support. Estimates include tests and documentation, not just code.

---

## 1. Priority logic

| Priority | Why |
|---|---|
| **P0 — Truth and hygiene** | The current UI can mislead (context meter), lose work (queue cleared on stop/failure), or expose security plumbing (session token in settings). Fix these before adding surface. |
| **P1 — Attention and continuity** | The product cannot supervise multiple sessions without status, inbox, tabs, drafts and persisted queue. This is the core of the redesign. |
| **P2 — Review and trust** | Agent work is not trustworthy without turn-level changes, evidence and revert. This is the second half of the product promise. |
| **P3 — Visual context and isolation** | Preview and worktrees deepen the product for frontend and parallel work, but depend on P1/P2. |
| **P4 — Craft and scale** | Keyboard grammar, palette depth, motion/sound, mobile, performance hardening. Important, but not before the model is right. |

---

## 2. Phases

### P0 — Truth and hygiene (2–3 weeks)

**Outcome:** the current product stops lying and stops losing work; the visual system stops drifting.

| Work | Detail | Effort | Risk |
|---|---|---:|---|
| Font + token foundation | Bundle Inter Variable + JetBrains Mono; consolidate `styles.css`/`revamp.css` into `tokens.css` + `base.css`; remove phantom font references. | 3–4 d | Low |
| Context meter fix | Compute current context from the latest step/turn, not cumulative tokens; label “context used” vs “session total”; show compaction threshold. | 1–2 d | Low |
| Queue safety | Stop no longer clears the queue; failure no longer clears it; show queued count + a read-only queue list; persist in memory until restart first, DB next phase. | 3–4 d | Medium |
| Settings hygiene | Remove session token from General; add “Connection” status; replace raw provider wall with recommended paths + search; add diagnostics. | 3–4 d | Low |
| Language/copy | Remove mixed English/French; define vocabulary; add key-parity test; fix “Envoyer” vs “Queue”; use “Session/Tour/Relire”. | 2–3 d | Low |
| Dialog/toast | Replace `window.confirm`; pause toast timers on hover/focus; errors persist. | 1–2 d | Low |
| Never-ask permission mode | Persisted global toggle in Settings; `Ask` becomes `Allow`; `Deny` and path/sensitive-file protection still apply. | 2–3 d | Low |
| Native folder picker | Tauri dialog plugin; fallback to text input in browser; remember recent folders. | 2–3 d | Medium |
| Bug fixes from audit | Non-repo Git empty state; Studio terminology; untitled session labels; focus on session open; error banner specificity. | 3–4 d | Low |

**Exit criteria**

- Stopping or failing a run never discards queued messages.
- The context meter reflects actual context occupancy and never shows a false 100%.
- No session token field in General settings.
- Two locales have identical keys and no mixed-language labels.
- “Open project” uses a native picker on desktop.
- No `window.confirm` in product flows.

**Why first:** these are trust bugs. They also establish the tokens and primitives the rest of the redesign needs.

---

### P1 — Attention and continuity (4–6 weeks)

**Outcome:** R-Code opens as a control room; a user can run and switch between several sessions without losing work.

| Work | Detail | Effort | Depends on |
|---|---|---:|---|
| Shell v1 | Rail + context panel + stage + signal rail; responsive collapse; resizable panels; persisted widths. | 6–8 d | Tokens |
| Inbox v1 (client-derived) | Status from `busy/permission/queue` + last message; sections Needs you / Working / Done / Idle; inline actions for approvals and review. | 5–6 d | Shell, event reducer |
| Event reducer | Normalized session store; apply `message/part/permission/session` events in place; stop full timeline refetch; gap detection; backoff. | 6–8 d | None |
| Status model v1 (server) | `session_state` table, migration, update points, `GET /api/inbox`, `read/reviewed` endpoints; boot reconciliation. | 6–8 d | Event reducer, schema |
| Tabs + history + drafts + scroll | Open sessions, close/reopen, back/forward, persist drafts/scroll/panel state; deep links. | 5–6 d | Shell |
| Queue v2 (persisted) | `session_inbox` store, list/edit/remove/send-now, stop/failure behavior; UI rows above composer. | 5–6 d | Status, API |
| Turn ledger v1 | Derive turns from user messages; group activity (explore/edit/run/events); thought rows; turn summary; detail presets. | 7–9 d | Event reducer |
| Approval card v1 | Exact command/path, risk label, scope menu, deny; inline in timeline/composer; keyboard Y/N. | 4–5 d | Permissions metadata |
| Native notifications | Needs-you/done/failed when backgrounded; badge; click focuses session. | 3–4 d | Status |
| Accessibility pass | Focus order, tab semantics, scoped live regions, toast timing, contrast, 44 px mobile targets. | 3–4 d | Shell |

**Exit criteria**

- Inbox correctly reflects needs-you/working/done/idle across 20 sessions and survives restart.
- Switching between 5 sessions preserves draft, scroll, queue and surface.
- A queued message survives stop, failure, navigation and restart.
- A 1,000-part session opens without a full refetch loop and remains interactive.
- Approval shows the exact command/path and risk; deny is possible.
- Native notification opens the right session.

**Why this phase:** it delivers the core promise (“what needs me?”) and removes the single-session limitation. It is the largest UX shift and the highest-risk phase; ship behind a flag if needed.

---

### P2 — Review and trust (5–7 weeks)

**Outcome:** every turn is attributable, reviewable and reversible; the user can accept agent work with confidence.

| Work | Detail | Effort | Depends on |
|---|---|---:|---|
| Turn records + API | `turn` table, `turn.started/completed` events, summaries, tokens/cost/outcome. | 5–6 d | Status, reducer |
| Checkpoints for tool edits | `checkpoint`/`checkpoint_file` + `blob`; pre/post image capture in the run loop for write/edit/patch; retention/GC. | 8–10 d | Turn records |
| Shell change attribution | Git snapshot before/after for shell; explicit “not covered” for non-Git; no fake coverage. | 5–7 d | Checkpoints, Git |
| Changes surface v1 | File tree + unified diff + stats + evidence; entry from turn summary/header; read-only first. | 7–9 d | Turn API, diff |
| Whole-turn revert | Restore pre-images; confirm; refuse if workspace changed; toast undo. | 4–5 d | Checkpoints |
| Evidence | Tool metadata (`exit`, `duration`, `kind`), evidence chips, failures always visible. | 3–4 d | Tool schema |
| Review comments | Gutter comments, threads, “Send review to agent” as a follow-up turn with chips. | 5–6 d | Changes surface |
| Review state | Mark reviewed, unreviewed count, inbox “to review”, reviewed section. | 2–3 d | Turn API |
| Keyboard/menu integration | `Ctrl/⌘ Shift E`, J/K, `[`/`]`, `V`, `C`, `Ctrl/⌘ Enter`. | 2–3 d | Changes surface |
| Git handoff | “Open in Git” scoped to changed files; turn summary link. | 2–3 d | Changes |

**Exit criteria**

- A completed turn shows changed files, evidence, duration and cost in one summary.
- Review opens in one action and shows only the turn’s changes.
- Whole-turn revert restores the pre-turn state for tool-edited files, or clearly refuses.
- The UI never labels a turn “tests passed” without a matching command and exit 0.
- Review comments can be sent back as a new turn with file/line chips.
- Unreviewed turns are visible in the inbox and rail.

**Why this phase:** review is the bottleneck of agent work. Without it, the inbox just tells the user that unverified work is waiting.

---

### P3 — Visual context and isolation (4–6 weeks)

**Outcome:** frontend work gets precise visual context; parallel work can be isolated without collisions.

| Work | Detail | Effort | Depends on |
|---|---|---:|---|
| Preview surface | Promote Studio to a session surface; viewport presets; toolbar; stable stage; empty/error states. | 5–6 d | Shell |
| Multi-select + measurement | Inspector bridge sends arrays + box/margin/padding; overlay; chips. | 5–6 d | Preview |
| Element inspector | Tag/role/name/box/key styles/contrast; attach to prompt. | 4–5 d | Multi-select |
| Console/network capture | Bounded errors/failures as chips; attach to prompt. | 4–6 d | Preview |
| Screenshot spike | Evaluate Tauri capture vs DOM snapshot vs user attach; ship only with a reliable fallback. | 3–5 d | Preview |
| Worktrees | `rcode-git` create/list/remove; session creation; cleanup; UI. | 7–9 d | Review (for meaningful isolation) |
| Git surface redesign | Error states, keyboard, partial staging, turn attribution, dialogs. | 6–8 d | Review |
| Hunk-level review | Reverse patch per hunk with hash guard; line comments. | 6–8 d | Whole-turn revert |

**Exit criteria**

- A user can select multiple elements, see measurements, attach them, and send a prompt in under 30 seconds.
- Preview errors are actionable and attachable.
- Worktree creation/removal is safe; uncommitted changes are never silently discarded.
- Git on a non-repo is a calm empty state with a next action.
- Hunk revert either succeeds safely or refuses with a reason.

---

### P4 — Craft and scale (3–4 weeks)

**Outcome:** the product feels inevitable at speed and on small screens.

| Work | Detail | Effort |
|---|---|---:|
| Command palette v2 | Modes, nested pages, preview, frecency, settings search, shortcut hints. | 5–6 d |
| Keyboard grammar | G-chords, list keys, `?` sheet, conflict detection, settings reference. | 4–5 d |
| Motion pass | Entrances, working loop, reduced motion, no layout jumps. | 3–4 d |
| Mobile shell | Bottom nav, sheets, unified diff, approval sheet, preview full-screen. | 6–8 d |
| Performance hardening | Virtualized timeline at >200 rows; streaming frame budget; bundle budget; memory. | 6–8 d |
| Sound (opt-in) | Three cues, volume, mute; off by default. | 2–3 d |
| Visual QA | Full checklist, screenshots at 320–1440, axe, contrast. | 3–4 d |
| Documentation | Design system, shortcuts, architecture, runbook. | 3–4 d |

---

## 3. Critical path

```mermaid
flowchart LR
  P0[P0 Truth & hygiene] --> SHELL[Shell v1]
  P0 --> EV[Event reducer]
  EV --> STATUS[Status + inbox API]
  SHELL --> TABS[Tabs/history/drafts]
  STATUS --> INBOX[Inbox v1]
  STATUS --> QUEUE[Persisted queue]
  EV --> TL[Turn ledger]
  STATUS --> TURN[Turn records]
  TURN --> CP[Checkpoints]
  CP --> CHANGES[Changes surface]
  CHANGES --> REVERT[Whole-turn revert]
  CHANGES --> REVIEW[Review comments]
  SHELL --> PREVIEW[Preview surface]
  PREVIEW --> VIS[Multi-select/measurement]
  CHANGES --> GIT[Git redesign]
  CP --> WT[Worktrees]
  TABS --> PALETTE[Palette v2]
  REVIEW --> MOBILE[Mobile]
```

The critical path is **event reducer → status/inbox → turn records → checkpoints → changes**. If any of these slips, review slips. Do not start hunk-level review or worktrees before whole-turn review is stable.

---

## 4. Quick wins (first 10 working days)

These are small, low-risk, and immediately visible:

1. Bundle fonts; remove phantom `Inter`/`JetBrains Mono` references.
2. Fix the context meter to current context; separate “session total”.
3. Stop clearing the queue; add a read-only queue list.
4. Replace `Envoyer` with `Envoyer`/`Mettre en file` based on state.
5. Remove the session token from General settings; add connection status.
6. Replace `window.confirm` in Git with the app dialog.
7. Pause toast timers on hover/focus; keep errors until dismissed.
8. Add a native folder picker in the desktop shell.
9. Make the non-repo Git state a calm empty state with “Choose folder / Initialize”.
10. Add status labels/age to session rows (even client-derived) and a “Needs you” filter.
11. Add `Ctrl/⌘ Shift E` to open changes (once the surface exists) and `Ctrl/⌘ F` find.
12. Fix the “Session sans titre” fallback to show the first prompt line.

---

## 5. What not to build (for now)

| Not now | Why |
|---|---|
| Code editor / LSP / inline completions | Different product; huge scope. |
| Terminal emulator / PTY | Security and scope; structured tools are the advantage. |
| Full design editor (CSS/property editing) | Studio is context capture, not a second editor. |
| Kanban board / task manager | The session/turn model is enough; a board adds ceremony. |
| Cloud/remote execution | Local-first identity; a separate product decision. |
| Multi-user collaboration | No server auth model for it; adds complexity. |
| Plugin runtime / marketplace | The plugin gate exists; runtime is a later platform bet. |
| Full virtual-branch Git UI | Too much Git theory; use direct manipulation only for obvious actions. |
| Custom themes / skinning | One strong identity; light theme later if validated. |
| Mobile native apps | Responsive web first; native later only if the supervision loop proves valuable on a phone. |

---

## 6. Effort summary

| Phase | Estimate | Main risk | User-visible outcome |
|---|---:|---|---|
| P0 | 2–3 weeks | Low | Trustworthy baseline; faster, consistent UI. |
| P1 | 4–6 weeks | High (state model) | Inbox, status, tabs, queue, turn ledger. |
| P2 | 5–7 weeks | High (checkpoints) | Review, evidence, revert. |
| P3 | 4–6 weeks | Medium (preview security, worktrees) | Visual context, isolation, Git. |
| P4 | 3–4 weeks | Medium (performance, mobile) | Craft, speed, small screens. |
| **Total** | **18–26 weeks** | | A complete supervised-agent experience. |

This is not a two-week reskin. The engine work (status, queue, checkpoints, permissions) is roughly half the effort. That is the honest cost of the product promise.

---

## 7. If you only have four weeks

Ship P0 and the first half of P1:

- fix trust bugs;
- bundle fonts/tokens;
- event reducer (stop full refetch);
- rail + stage shell;
- client-derived status + a Needs you filter;
- tabs + drafts + scroll;
- read-only queue list + no clearing;
- approval card with exact command/risk (no scopes yet).

This will already make R-Code feel like a different, more trustworthy product. Do not start review until turn records/checkpoints are funded; a fake “review” that cannot revert is worse than no review.

---

## 8. Decision gates

Before moving from P1 to P2:

- Inbox precision/recall: does it show the right sessions? False “needs you” is worse than a missing badge.
- Event reducer: no full refetch, no missed events on reconnect, 10k parts interactive.
- Queue: zero lost messages across stop/failure/restart in tests.
- Approval: users can explain what they are approving in a usability test.

Before moving from P2 to P3:

- Turn diff is accurate for tool edits; shell attribution is honest.
- Revert is safe and refuses when the workspace changed.
- Review comments round-trip into a new turn.
- Evidence never lies.

Before shipping P3:

- Preview cannot access the app token; the security review signs off.
- Worktree cleanup never discards uncommitted work.
- Screenshot has a reliable fallback.

Before shipping P4:

- Performance budgets met on a 2020-class laptop.
- Accessibility audit passes.
- Visual QA passes at 320/390/768/1024/1440.
- No regression in the core loop.
