# R-Code — Product Experience Redesign

**Status:** research complete, plan proposed, **P0 + core P1 implemented**; P2/P3 remain staged.  
**Scope:** interface, interaction model, information architecture, design system, and the engine/API work required to make it real.  
**Baseline:** R-Code HEAD `db95394` (13 Nov 2026) plus the uncommitted UI/Git/Studio changes present in the working tree at audit time; Rust workspace + SolidJS webview, optionally hosted in Tauri.

---

## The one-page thesis

R-Code is not a chat window with code attached. It is a **local control room for coding agents**.

Today the product has a strong engine, a distinctive carbon/warm-white/mustard identity, and an ambitious surface area: sessions, streaming timelines, permissions, Studio preview, Git and GitHub. But the experience is organised like a chat application: one current session, one flat transcript, a hidden inspector, and no answer to the question that matters most when agents do the work:

> **What needs me now?**

The redesign turns the session into a **supervised unit of work** and the app into an **attention-first control room**:

- **Inbox before inventory.** The default view is a cross-project queue of what needs a decision: approvals, questions, failures, finished turns to review. Working and idle sessions are secondary.
- **A turn is the unit of work.** Every prompt produces a turn with a summary, changed files, commands, verification evidence, cost, and a review action. Review is part of the loop, not a separate Git screen.
- **Quiet chrome, loud work.** A narrow global rail, a contextual list, one stable work stage, and one optional signal rail. The transcript, the diff, and the preview share the same stage instead of competing panels.
- **Progressive disclosure of agent activity.** Tools collapse into human summaries (“Explored 6 files · ran 3 commands”), file edits become change cards, reasoning becomes a one-line thought, and detail is a user choice.
- **Approvals are negotiations, not modal interruptions.** The exact command or path, its risk, its scope, and a way to deny with instruction live inline; keyboard decisions are first-class.
- **Context is physical.** Files, selections, diffs, failed commands and preview elements become chips in a context tray that shows what the agent will see before sending.
- **Native where it counts.** A real folder picker, real notifications, real window/menu behaviour, not a browser page in a frame.
- **Reversible by default.** Queued messages survive, turns can be reviewed and reverted, drafts and scroll position persist, and no action silently discards work.

The visual language stays R-Code’s: carbon, warm white, one mustard signal, hairlines, oversized editorial type on the threshold screens, technical micro-labels everywhere the work happens. We are not turning R-Code into Linear, Zed, or an IDE. We are taking the mechanics that make those products feel inevitable and applying them to a different job: **directing and supervising agents**.

### The proposed direction

| Inbox: attention before inventory | Session: the turn ledger |
|---|---|
| ![Proposed inbox](design/assets/prototype-inbox.png) | ![Proposed session](design/assets/prototype-session.png) |

| Review: turn-attributed changes | Preview: visual context |
|---|---|
| ![Proposed review](design/assets/prototype-review.png) | ![Proposed preview](design/assets/prototype-preview.png) |

These are static prototype frames, not production screenshots. Open [`design/prototype/index.html`](design/prototype/index.html) for the interactive version.

---

## What was done

1. **Read the product and the code.** All UI components and styles, the HTTP/SSE API, session/run/queue/permission paths, storage schema, Studio preview, Git integration, Tauri shell, and the parity/decision docs.
2. **Ran R-Code against a copy of real imported OpenCode data.** Captured the current Home, Sessions, Session, Info, Studio, Git, Settings, Palette, and mobile states. Screenshots are in [`design/assets`](design/assets).
3. **Cloned and inspected 11 reference repositories** at their current commits, including OpenCode’s new app, Zed’s agent UI, T3 Code, Jean, diri, Onlook, GitButler, GitHub Desktop, SourceGit, Twenty and Cline. Read source, not screenshots.
4. **Researched the category beyond the brief**: Conductor, Paradev, Nimbalyst, Vibe Kanban, Warp, Linear, Raycast-style command menus, and the current parallel-agent desktop wave.
5. **Extracted mechanics, not aesthetics**, and wrote down where each reference is weak or wrong for R-Code.
6. **Built an isolated, dependency-free prototype** of the proposed control room (Inbox, Session, Review, Palette, mobile) for critique and usability testing. It does not touch `ui/src`.

---

## The documents

| Document | What it answers |
|---|---|
| [01 — Current state](design/01-current-state.md) | What R-Code does today, how it is built, and where the experience breaks. Evidence and screenshots. |
| [02 — Research](design/02-research.md) | Which products were studied, what was verified in source, the mechanics worth taking, and their limits. |
| [03 — Vision](design/03-vision.md) | The product idea, mental model, principles, personas and anti-goals. |
| [04 — Experience architecture](design/04-experience-architecture.md) | Navigation, inbox, session, turn model, timeline, composer, approvals, queue, review, preview, Git, settings, keyboard, mobile. |
| [05 — Design system](design/05-design-system.md) | Tokens, type, colour, geometry, density, components, motion, sound, copy, accessibility, responsive rules. |
| [06 — Technical strategy](design/06-technical-strategy.md) | How to build it in this codebase: state, events, status, queue, permissions, checkpoints, APIs, desktop, performance, security, testing. |
| [07 — Roadmap](design/07-roadmap.md) | A realistic sequence, dependencies, effort, risk, quick wins, and what not to build. |
| [08 — Validation](design/08-validation.md) | Hypotheses, task benchmarks, usability tests, acceptance criteria, accessibility and performance gates. |
| [09 — Decisions](design/09-decisions.md) | Consequential bets, alternatives rejected, open questions and reversal costs. |
| [10 — Implementation report](design/10-implementation-report.md) | What shipped, verification, deviations and the next slice. |
| [Prototype](design/prototype/index.html) | A clickable static prototype of the proposed Inbox, Session, Review, Palette and mobile states. |

---

## The five changes that matter most

1. **An Inbox that is the home.** Status becomes durable and first-class: `needs_approval`, `needs_answer`, `failed`, `working`, `done_unseen`, `idle`. The app opens on what needs a person.
2. **A session stage with surfaces.** Conversation, Review and Preview are peers in one stable stage; the signal rail holds context, queue, model and permissions. No more hidden info rack, no more Studio squeezing the chat.
3. **A turn ledger instead of a transcript.** Group activity, summarise turns, show changed files and verification, and make “Review changes” the natural next action.
4. **A composer that carries context and control.** Context chips, permission mode, queue/steer, exact stop, and draft persistence. Approval cards replace the floating permission bar.
5. **A desktop-native, keyboard-first shell.** Rail + contextual panel + stage; tabs and back/forward; command palette as the nervous system; native picker and notifications; native menu and window state.

---

## What this plan deliberately does not do

- It does not add a code editor, LSP, terminal emulator, or full design tool. R-Code supervises agents; it is not an IDE.
- It does not clone Linear’s or Zed’s visual language. It keeps R-Code’s editorial carbon identity.
- It does not add a cloud service, accounts, telemetry-by-default, or collaborative multiplayer.
- It does not replace Git. It makes the agent’s work reviewable before it becomes a Git operation.
- It does not hide complexity behind a single “magic” button. It sequences complexity so the common path is short and the deep path is legible.

---

## Reading order

If you have ten minutes: this page, then [03 — Vision](design/03-vision.md), then [07 — Roadmap](design/07-roadmap.md).  
If you are reviewing the design: [04 — Experience architecture](design/04-experience-architecture.md) and [05 — Design system](design/05-design-system.md), with the prototype open.  
If you are implementing: [06 — Technical strategy](design/06-technical-strategy.md) first, then the roadmap and validation gates.

> **Evidence note.** Throughout the documents, “verified” means the behaviour was read in the referenced source at the pinned commit. “Observed” means it was seen in a running app or public documentation. “Inferred” means it is a design judgement, not a claim about the reference product.
