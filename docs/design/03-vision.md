# 03 — Vision

## 1. The product in one sentence

**R-Code is a local control room for coding agents: it turns a workspace into a queue of supervised turns, each with its own context, evidence, and review.**

The engine does the work. The interface does three things:

1. **Orient** — show what needs a person, what is running, and what is ready to review.
2. **Direct** — let the user shape a turn with precise context, policy, and intent.
3. **Certify** — make the result legible enough to accept, revise, or reject.

Everything else is secondary.

---

## 2. The experience promise

> **Open R-Code and know, in one glance, what needs you. Open a session and understand what the agent is doing and what it changed. Approve only what you understand. Review every change before it lands. Never lose a queued thought.**

This promise implies measurable qualities:

- **Legible agency:** the user can always tell who is acting, on what, and with what permission.
- **Calm density:** the screen is quiet until something needs attention; then the signal is unmistakable.
- **Continuity:** sessions, tabs, drafts, scroll, queue and review survive navigation and restarts.
- **Reversibility:** review, revert, cancel and deny are real, not decorative.
- **Local trust:** the user knows what stays on the machine and what leaves it.

---

## 3. The mental model

```
Project
  └── Session (a durable line of work)
        └── Turn (one prompt → one agent run → one result)
              ├── Context (what the agent was given)
              ├── Activity (what it did)
              ├── Changes (what it changed)
              ├── Evidence (what proves it works)
              └── Decision (accept / revise / reject)
```

### Project

A real directory, optionally a Git repository. Projects are workspaces, not folders: they have active sessions, a branch, a working-tree state, and a history.

### Session

A durable conversation and work history. A session can be:

- **draft** — created but no first message sent;
- **working** — an agent run is active;
- **needs you** — an approval, question, or failure requires a person;
- **done** — the last turn finished and has not been reviewed;
- **reviewed** — the user has accepted or consciously left the result;
- **idle** — no active work, nothing new;
- **archived** — intentionally out of the way.

A session belongs to one project and one directory. Optional future: a session can run in a worktree, but that is still the same project.

### Turn

The unit of work and review. A turn starts with a user message (plus context) and ends when the agent stops, is interrupted, or fails. It contains:

- the **intent** (the prompt and chips);
- the **activity** (thoughts, tools, commands, subagents);
- the **change set** (files added/modified/deleted with stats);
- the **evidence** (commands run, exit codes, tests/lint/build results, duration, cost);
- the **outcome** (completed, cancelled, failed);
- the **decision** (unreviewed, reviewed, reverted, committed).

This is the most important object in the redesign. If the turn is legible, the product works.

### Change set

The files and hunks attributable to the turn. It is not the whole Git working tree. It can be reviewed, reverted, and sent back to the agent with comments.

### Evidence

Not prose. Commands, exit codes, test summaries, lint/build results, screenshots, preview status, and the exact files touched. Evidence is what lets a user trust the result faster.

---

## 4. Principles

### 4.1 Attention before inventory

The app should open on what needs a decision, not on a catalogue of everything. Inventory is available, but it is not the default.

**Design consequence:** Inbox is the home when there is active work; a project/session browser is one step away. The rail badge counts items that need a person, not all sessions.

### 4.2 One loud object per screen

Each screen has one dominant object: the inbox queue, the turn ledger, the diff, the preview, or the command palette. Everything else is support.

**Design consequence:** no equal card grids, no dashboard of eight widgets, no competing side panels. The stage is stable; the support rail is quiet.

### 4.3 State is a spatial constant

Waiting, working, needs-you, done and error should occupy the same stage rectangle. The interface should not jump when state changes.

**Design consequence:** a fixed session header, a stable status lane, a composer dock that reserves its height, and an inspector that does not resize the stage.

### 4.4 Progressive disclosure, not hidden work

The default view is compact, but every hidden thing is one obvious action away. “Details” is a control, not a mystery.

**Design consequence:** activity groups, file cards, thought rows, and tool output all have a visible expansion affordance and keyboard access. A detail preset is remembered.

### 4.5 Approval is a negotiation

A permission request is a moment of trust. The user needs the exact effect, the risk, the scope, and a way to redirect.

**Design consequence:** inline approval cards with command/path/diff, risk, working directory, scope choices, deny-with-instruction, and a timeout. No modal that hides the conversation.

### 4.6 Context is physical

The prompt is not just text. It is text plus a tray of objects: files, selections, diffs, errors, preview elements, prior turns.

**Design consequence:** chips with type icons, a token estimate, remove/reorder, and a clear “what the agent will see” summary. Context survives drafts and reloads.

### 4.7 Reversible by default

Every destructive or expensive action has a recovery path: stop keeps the queue, failure keeps the queue, review can revert, archive can restore, closed tabs can reopen, drafts persist.

**Design consequence:** no silent clears; undo in toasts; “revert turn” in the turn summary; “reopen closed” in the palette.

### 4.8 Keyboard first, mouse perfect

Every core action is reachable from the keyboard, and every keyboard action has a visible mouse path. Shortcuts are learned through menus, tooltips and the palette.

**Design consequence:** a command registry with scopes, a `?` shortcut sheet, shortcut chips in menus, J/K navigation, Y/N approvals, G-chords for go-to, and no keyboard trap.

### 4.9 Native where it counts

The desktop app should use the operating system for the things the operating system does better: file pickers, notifications, menus, window state, deep links, global shortcuts.

**Design consequence:** a Tauri shell with a small, audited set of native commands; the web build degrades gracefully.

### 4.10 Local by default, transparent by design

The user should be able to see what is local, what is sent to a provider, and what a permission will do. No hidden network calls, no silent auto-approval, no telemetry without consent.

**Design consequence:** a connection/provider status in the rail, a “Local” signal, a data-flow note in provider settings, and an audit trail of permission decisions.

### 4.11 Density is a spectrum

Some users want a quiet reading view; some want every command and token. The product should offer a small number of coherent densities, not a thousand toggles.

**Design consequence:** three timeline detail levels and one global density preference. Defaults are opinionated; advanced controls are behind “Detail”.

### 4.12 Copy is interface

Names, labels, errors and empty states are part of the interaction. Inconsistent language makes a precise tool feel unreliable.

**Design consequence:** one vocabulary (Project, Session, Turn, Review, Inbox, Preview), consistent French/English, sentence case for sentences, uppercase only for micro-labels, specific errors.

---

## 5. Who it is for

### 5.1 The solo builder (primary)

Runs 2–5 agents a day on one or two repositories. Wants to delegate a task, come back, and review the result. Cares about speed, local files, and not losing work.

**Jobs to be done**

- “Start a task without ceremony.”
- “See which agent is stuck or waiting on me.”
- “Understand what changed without reading 200 tool calls.”
- “Approve a command confidently.”
- “Get back to the exact session and scroll position I left.”

**Success looks like:** time from opening the app to the next useful action under 5 seconds; one clear place for approvals; review in under two minutes for a normal turn.

### 5.2 The tech lead / reviewer (secondary)

Runs several sessions across projects, reviews more than they write. Wants an inbox, status, evidence, and a way to send work back with comments.

**Jobs to be done**

- “Triage what needs me across projects.”
- “See what the agent claims versus what it proved.”
- “Review a turn and leave a precise comment.”
- “Archive or merge completed work quickly.”

**Success looks like:** inbox triage of 10 sessions in under 3 minutes; no context lost when switching; review comments attach to the right file/hunk.

### 5.3 The frontend/design engineer (Studio)

Uses the live preview to point at visual problems. Wants selection, measurement, screenshots, console errors, and a precise attachment.

**Jobs to be done**

- “Show the agent exactly which element is wrong.”
- “Attach the visual context, not a vague description.”
- “Iterate without leaving the session.”

**Success looks like:** select → comment → attach → send in under 20 seconds; the agent receives element metadata and a screenshot when available.

### 5.4 The newcomer

Has a repo and an API key. Needs a guided path to the first useful result.

**Jobs to be done**

- “Open my project without typing a path.”
- “Connect a provider and know it works.”
- “Understand what the agent will do and what it is allowed to do.”
- “See the first result and know how to accept it.”

**Success looks like:** first session started in under 60 seconds; zero terminal commands; the first approval is understandable without docs.

---

## 6. What it should feel like

**Physically:** a studio desk at night. Carbon surfaces, warm white text, one mustard lamp. Paper-like labels, hairlines, a large quiet field. The work sits in the light; the controls recede.

**Temporally:** fast and settled. Menus appear in 120 ms. Rows enter with a short fade and 4 px lift. The only continuous motion is the working indicator. Nothing bounces, glows, or celebrates.

**Socially:** calm and direct. The agent is a collaborator, not a mascot. The interface says “Waiting for your approval” and “Changed 4 files”, not “Oops!” or “Great job!”.

**Emotionally:** in control. The user should feel that they can leave, come back, and still understand what happened; that nothing is hidden; that a mistake is recoverable.

---

## 7. Anti-goals

| Anti-goal | Why |
|---|---|
| A generic modern dashboard | Equal cards, gradients and widgets erase the identity and the hierarchy. |
| An IDE clone | R-Code is not for manual editing; an editor would dominate the product and the roadmap. |
| A chat app with bubbles | The work record needs width, alignment and grouping, not messaging metaphors. |
| A feature museum | Every feature must earn its place in the attention/direct/review loop. |
| A glassy/neon “AI” aesthetic | It signals novelty, not trust; it conflicts with the carbon identity. |
| Autonomous-by-default | Trust is the product; approvals and evidence must stay visible. |
| A config surface for everything | Opinionated defaults, a few coherent choices. |
| A cloud account | Local-first is the differentiator; remote is a separate product decision. |
| Gamification | Streaks, confetti and scores are irrelevant to the job. |

---

## 8. What “better than the references” means here

We cannot claim superiority without evidence. We can state the hypotheses the design is built to test:

1. **Better orientation than a chat-first agent app:** an inbox with durable attention states and review status reduces time-to-next-action.
2. **Better comprehension than a flat transcript:** turn grouping + evidence + detail presets reduce reading time and missed failures.
3. **Better trust than a binary approval:** exact effect + risk + scope + deny-with-instruction reduce blind approvals and repeated prompts.
4. **Better review than a separate Git app:** turn-attributed change sets reduce the time to decide and the risk of accepting unrelated changes.
5. **Better continuity than a single-session view:** tabs, drafts, scroll restore and persisted queue reduce lost work.
6. **Better visual context than a text-only prompt:** element selection + measurement + preview evidence reduce clarification loops for frontend work.
7. **Better desktop feel than a web page in a frame:** native pickers, notifications, menus and window state reduce first-run friction.

Each hypothesis has a validation method in [08 — Validation](08-validation.md).

---

## 9. The design contract

If a proposed change does not do at least one of the following, it is probably not part of this redesign:

- reduce the time to know what needs a person;
- reduce the time to understand a turn;
- reduce the time or risk of a decision;
- preserve context or work that would otherwise be lost;
- make a complex capability legible without hiding it;
- strengthen the carbon/warm-white editorial identity.

This contract is the tie-breaker for scope.
