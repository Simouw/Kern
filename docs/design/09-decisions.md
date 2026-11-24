# 09 — Decisions and open questions

A redesign is a chain of bets. This page records the consequential ones, the alternatives rejected, and how expensive they are to reverse. It is intended to be updated as evidence arrives.

---

## 1. Decision log

| # | Decision | Alternative considered | Why this one | Reversal cost |
|---|---|---|---|---|
| D1 | **Inbox is the home** | Home hero + recent sessions | The product’s core job is supervision; a catalogue does not answer “what needs me?”. | Low — the Sessions page still exists; the default can change. |
| D2 | **Rail + context + stage + signal** | Single 280 px sidebar + chat | Four zones give each object one job and let the stage stay stable; the current sidebar duplicates navigation and hides status. | Medium — shell refactor, but no data model change. |
| D3 | **Session tabs + history** | One current session | Parallel work and context switching are the norm; losing a draft/scroll is unacceptable. | Medium — navigation store and persistence. |
| D4 | **Turn ledger** | Flat message/part stream | Review and comprehension need a unit. The turn is the smallest object that has intent, work, result and evidence. | Medium — needs turn derivation, then server records. |
| D5 | **No chat bubbles** | Familiar messaging bubbles | The work record needs width, alignment and density; bubbles flatten hierarchy and waste space. | Low — visual only. |
| D6 | **Three detail presets** | Per-tool toggles only, or one global “compact” | A small coherent set solves density without a configuration matrix; local expansion remains. | Low. |
| D7 | **Inline approvals, not modals** | Modal dialog per permission | Keeps context, supports deny-with-instruction, avoids interrupting the transcript. | Low. |
| D8 | **Risk-dependent default focus** | Always focus “Allow” | Destructive commands should require a deliberate choice; low-risk commands should be fast. | Low, but safety review required. |
| D9 | **Queue is durable and visible** | In-memory count, cleared on stop | Losing queued work is a trust failure; the queue is part of the conversation. | Medium — storage/API/run-loop changes. |
| D10 | **Turn checkpoints for tool edits; Git fallback for shell** | Git-only checkpoints; full workspace snapshots | Works in plain directories, avoids huge snapshots, and is honest about shell changes. | Medium–high — schema and capture hooks. |
| D11 | **Preview as context capture, not a design editor** | Full Onlook-style visual editor | R-Code supervises agents; CSS editing is a different product with a huge scope. | Low — adding editing later is possible but would be a product shift. |
| D12 | **Native Tauri affordances** | Web-only shell | Folder picker, notifications, menus and window state are basic desktop expectations. | Low–medium — plugins/capabilities. |
| D13 | **Keep carbon/warm-white/mustard** | New visual identity | The identity is distinctive and already coherent; the problem is structure, not brand. | High — would invalidate assets and recognition. |
| D14 | **Bundle Inter + JetBrains Mono** | System stack only; new display face | The CSS already declares them; cross-platform metrics and the editorial voice need them. One family avoids fragmentation. | Low. |
| D15 | **No code editor / terminal** | IDE-like surface | Focus and scope; the structured tool model is the advantage. | High — would change the product category. |
| D16 | **Seven attention states** | Just busy/idle | The user needs to distinguish waiting-on-you, working, failed, done, reviewed, idle, archived. More states would be noise. | Low — additive. |
| D17 | **Review is a session surface, Git is a project surface** | One combined “changes” app | Review is turn-scoped; Git is repository-scoped. Combining them confuses the unit. | Medium — IA and entry points. |
| D18 | **Responsive web first, no native mobile app** | Native iOS/Android | The supervision loop must prove itself before a second client; the webview already supports responsive. | Low — a native client can follow. |
| D19 | **Local-first, no account** | Cloud sync/accounts | Trust and differentiation; remote is a separate decision. | High — architecture and business model. |
| D20 | **No autoplay sound** | Audio feedback on every event | Shared spaces and accessibility; sound is opt-in and sparse. | Low. |

---

## 2. Bets that need evidence

| Bet | What would falsify it | How to test |
|---|---|---|
| Users want an inbox more than a session list | They ignore the inbox and go straight to Sessions; triage is slower. | T1/T9, interview, instrumentation. |
| Turn summaries are enough to decide what to review | Users still open the full transcript to understand the turn. | T3, time-to-answer, eye tracking if available. |
| Inline approvals are safer than modals | Users miss approvals or approve without reading. | T2, risk accuracy, confidence. |
| Deny-with-instruction is used and useful | Users deny and then type a separate message anyway. | Instrumentation + interview. |
| Three detail presets are sufficient | Users constantly switch or ask for per-tool controls. | Preference logs, interviews. |
| The signal rail is useful, not noise | Users collapse it immediately and never reopen. | Panel state logs, interviews. |
| Preview selection reduces clarification loops | It adds setup cost and users still describe issues in text. | T7, prompt counts, interviews. |
| Native folder picker changes first-run success | Users still type paths or fail to find the picker. | T8/first-run task, setup completion. |
| The four-zone shell fits 1280 px | The stage feels cramped; users hide panels. | Layout tests, panel state logs, SUS. |

---

## 3. Open questions

1. **Turn vs run vocabulary.** Is “Turn” clear in English and French (“Tour”)? Does it collide with “turn” in conversation? A glossary and a quick comprehension test will decide.
2. **Review semantics.** Does “reviewed” mean “I read it” or “I accept it”? The current plan treats it as “I made a decision”; the UI must make that explicit and undoable.
3. **Checkpoint scope.** Should a checkpoint capture the whole workspace or only files the agent touched? Whole-workspace is safer but expensive; touched files are honest but can miss shell changes.
4. **Steering.** Can the engine support boundary steering without provider-specific behavior? If not, ship “Send now” first and hide “Steer”.
5. **Preview screenshots.** Is a reliable screenshot possible without a headless browser? If not, is element metadata enough? Do not ship a broken capture.
6. **Worktrees.** Do users understand them, or do they need a simpler “isolated copy” concept? Test with non-Git users.
7. **Notifications.** How noisy is “done” across many sessions? Default to needs-you only, with done opt-in.
8. **Density.** Is 13–14 px body with 10 px micro-labels comfortable at 100% on a 1440 laptop? Test at 125%/150% scaling.
9. **Color.** Is mustard focus distinguishable enough on the off-white primary? Test contrast and focus visibility, especially for low vision.
10. **Light theme.** Does the identity survive a paper theme, or is dark-only a feature? Defer until the core loop is validated.
11. **Mobile review.** Is a unified diff usable on a phone, or should mobile only triage and hand off to desktop?
12. **Data retention.** How long should checkpoints and reviewed turns be kept? Local disk is finite; default retention must be explicit.

---

## 4. Reversal playbook

If a bet fails:

- **Inbox:** make Sessions the default; keep status badges in the session list. The data model remains useful.
- **Four-zone shell:** collapse the context panel into the rail and use the palette/tabs; the stage and signal rail can remain.
- **Turn ledger:** add a “raw transcript” toggle that renders the old flat stream; the data is still messages/parts.
- **Checkpoints:** disable capture and fall back to Git-only review; keep the turn summary/evidence.
- **Preview surface:** return Studio to a side panel; the context chips still work.
- **Tabs:** fall back to a single session with a strong switcher; drafts/scroll still persist.

The architecture is designed so most reversals are UI-level, except checkpoints and durable status/queue, which are additive and can be feature-flagged.

---

## 5. Review checklist for future decisions

Before adding a new surface, setting or interaction, answer:

1. Which loop does it serve: orient, direct, or certify?
2. What does it replace or simplify? If nothing, why add it?
3. What is the default, and what does the user see before configuring anything?
4. What happens on failure, offline, empty, and first run?
5. Is it keyboard reachable and screen-reader legible?
6. Does it preserve work and context?
7. Does it strengthen the carbon/warm-white editorial identity, or dilute it?
8. What is the reversal cost if the bet is wrong?
