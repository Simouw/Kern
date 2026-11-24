# 01 — Current state

Baseline: R-Code HEAD `db95394`, 13 November 2026, plus the uncommitted UI/Git/Studio changes present in the working tree at audit time. Screenshots were captured from a local server running against a copy of imported OpenCode data (120 sessions, 19,401 messages, 36,192 parts), so the states reflect real volume, not an empty demo.

> **Privacy note:** the screenshots below come from a local copy of imported data. They contain environment-specific paths and session titles. Replace them with sanitized fixtures before publishing this document outside the project.

---

## 1. What R-Code is

R-Code is a **local coding-agent application written in Rust**, compatible with OpenCode v2 contracts. It reads, modifies and verifies code in a real workspace. The engine, providers, storage, tools, MCP client and HTTP server are Rust; the interface is a SolidJS webview compiled at build time and embedded in the binary. A Tauri shell wraps the same server and webview for desktop.

The product’s stated philosophy is local-first and legible:

- one engine binary, no JavaScript runtime in the agent;
- credentials in the OS keyring or an encrypted vault, never in SQLite or logs;
- loopback-only HTTP with a per-process token;
- durable events before broadcast, with replay and gap-free reconnects;
- every sensitive action passes through a permission engine;
- Studio serves the real project with an inspector; selections and comments become chat attachments;
- Git and GitHub are first-class, not an afterthought.

The README describes the current state as: engine, storage, server, providers, tools, MCP, Studio, Git, message queue, web UI and Tauri shell implemented; plugin runtimes, MCP OAuth, Studio missions and desktop installers still to do.

**This is a credible foundation.** The redesign should not discard it.

---

## 2. Architecture in one page

```mermaid
flowchart LR
  UI["SolidJS UI\n(ui/src)"] -->|REST + SSE| SRV["rcode-server\naxum"]
  SRV --> AG["rcode-agent\nrun loop"]
  SRV --> ST["rcode-storage\nSQLite"]
  SRV --> AUTH["rcode-auth\nkeyring / vault"]
  SRV --> CAT["rcode-provider\ncatalog + adapters"]
  AG --> TOOLS["rcode-tools\nfs, shell, web"]
  AG --> MCP["rcode-mcp\nstdio / HTTP"]
  AG --> BUS["EventBus\ndurable + broadcast"]
  BUS --> ST
  SRV --> STUDIO["rcode-studio\npreview + inspector"]
  SRV --> GIT["rcode-git / GitHub"]
  DESK["rcode-desktop\nTauri webview"] --> SRV
```

Key invariants and constraints:

| Area | Current reality | UX consequence |
|---|---|---|
| Runtime | One `rcode` process; UI embedded at build time | Fast local start, no Node/Electron; but UI changes require a Rust build unless `--ui` is used. |
| API | REST + SSE (`/api/event`), replay with `after=<seq>` | Durable timelines; but the UI refetches the whole timeline on most events. |
| Concurrency | One active run per session; prompts queue in memory | Parallel sessions are possible; there is no cross-session supervision model. |
| Status | In-memory `busy` map + pending permission + queue count | Status disappears on restart; no unread/done/attention model. |
| Storage | `session_v2`, `session_message`, `session_part`, `event`, `blob`, `permission`, `worktree`, `mission`, `session_inbox` | Several tables are designed but unused; no checkpoint/status tables. |
| Permissions | `allow / ask / deny`, wildcard rules, path confinement; replies are `allow/deny` only | Safe defaults, but no scoped “always allow”, no risk explanation, no audit UI. |
| Studio | Separate loopback preview server with injected inspector | Good isolation; the UI treats it as a squeezed side panel with one selection. |
| Desktop | Tauri v2, one window, no native menu/dialog/notification plugins | A web app in a frame; “open folder” is a text prompt. |
| UI | SolidJS, no router, one `view` signal, one `current` session | No tabs, no back/forward, no deep-link history, no multi-session workspace. |

---

## 3. The current experience map

### 3.1 Entry and unlock

`TokenGate` asks for the per-process session token. It is visually coherent and appropriately quiet. In the desktop shell the token is already in the URL, so this screen should almost never appear; in the browser it is a real friction point. The settings screen also exposes a “session token” field, which mixes a security primitive into general preferences.

**Good:** clear, local, no account required.  
**Friction:** token handling is visible product surface; there is no “open in desktop” path from the browser.

### 3.2 Home

![Current Home](assets/current-home.png)

The Home screen is a large editorial statement (“Écrire du code, sans détour.”), a quick-start composer, recent sessions, and a project grid below the fold.

**What works**

- The identity is immediately legible: carbon, warm white, mustard, oversized display, technical labels.
- The quick-start composer is the right primary action and supports project/model selection and suggestions.
- Recent sessions and projects are both present.

**What creates friction**

| Observation | Evidence | Impact |
|---|---|---|
| The hero consumes ~300 px before any work is visible. | Home header + display; screenshot at 1440×1000 shows “Vos projets” off-screen. | Returning users scroll past a marketing statement to resume work. |
| There is no “what needs me” area. | Home only has Recent and Projects; no status or approvals. | A user running several sessions cannot see which one is blocked. |
| Recent sessions are visually undifferentiated: same title style, folder, relative time. | `SessionItem` renders title, project, model (non-compact), time. | Hard to tell working, failed, done, or waiting. |
| Project cards are secondary and only 8 are shown; no Git status or active-session count. | `Home.tsx` project grid. | Projects feel like a directory, not workspaces with live state. |
| “Session sans titre” repeats for imported sessions. | Real data shows many untitled sessions. | The list becomes noise; the title-generation path only runs for new prompts. |
| Quick-start suggestions are long, fixed French strings. | `home.suggestion1..4`. | They dominate the composer and do not adapt to the selected project. |

### 3.3 Sidebar and navigation

The sidebar is a 278 px panel with brand, “Nouvelle session”, Chats/Projects tabs, search, project selector, favourites, 10 recent sessions, “Toutes les sessions”, and footer links for Providers, Settings and Home.

**What works**

- The Chats/Projects split is understandable.
- Project scoping is explicit and useful.
- Search is always visible with a keyboard hint.

**What creates friction**

| Observation | Evidence | Impact |
|---|---|---|
| Navigation is duplicated: Home, Providers and Settings are footer buttons; Home is also the brand; sessions are both in the sidebar and a full page. | `Sidebar.tsx` footer; `App.tsx` view switch. | Users must learn which “home” is which; the footer competes with the session list. |
| Only 10 recent sessions are shown, filtered to the selected project. | `Sidebar.tsx` `recentSessions` slice(0,10). | Parallel work across projects disappears from view. |
| Favourites are filtered by the current project. | `favoriteSessions` filter. | A favourite is not stable across projects. |
| No status, unread, working or waiting indicator. | `SessionItem` has no status prop. | The sidebar cannot answer “which one needs me?”. |
| Row actions are hidden behind hover + a “more” menu; the star is always visible. | `SessionItem.tsx`. | The most common actions (open, review, archive) are not keyboard- or scan-friendly. |
| The entire sidebar is one scroll area with sections; there is no inbox/working/done grouping. | `side-scroll`. | At 20+ sessions it becomes a flat archive. |
| The collapsed state is a narrow strip with the same full-size content. | `.sidebar-collapsed` CSS. | It saves space but does not become a useful icon rail. |

### 3.4 Sessions page

![Current Sessions](assets/current-sessions.png)

The Sessions page is a dense list with search, All/Favorites/Archived filters, project and sort selects, date groups, and per-row model/token stats.

**What works**

- Search and grouping are real; sorting is useful.
- Date groups give a sense of history.
- The page scales better than the sidebar.

**What creates friction**

| Observation | Evidence | Impact |
|---|---|---|
| Filters are about ownership (all/favorites/archived), not state (needs you/working/done). | `SessionsView.tsx` filter type. | The page cannot be used as a work queue. |
| Token counts and model names are the most prominent metadata; status is absent. | `.sessions-row-stats`. | The eye lands on vanity metrics instead of action. |
| No bulk actions, no multi-select, no keyboard row navigation. | Row is a `SessionItem` plus stats. | Cleaning up 100 sessions is one-by-one. |
| Archived sessions load only when the filter is opened; no count until then. | `loadArchived` effect. | The archive feels like a separate, slower product. |
| “Session sans titre” repeats without a secondary identifier (first prompt, branch, project path). | Real data. | Hard to recognise work. |

### 3.5 Session workspace

![Current Session](assets/current-session.png)

The session stage has a header (breadcrumb, title, star, status badge, read-only badge, Studio, Git, Info, More), an optional read-only banner, the timeline, a permission bar, and the composer.

**What works**

- The header contains the right primitives: project, model, agent, status, actions.
- The composer is compact and familiar; model favourites are a nice touch.
- Tool calls and diffs are visible; reasoning is available behind a disclosure.
- The “Adopt” path for imported sessions is explicit.

**What creates friction**

| Observation | Evidence | Impact |
|---|---|---|
| Every assistant message is labelled “R-CODE”, even when it is only a tool call. | `Timeline.tsx` `message-head` maps role to `session.agent`. | The transcript reads as a wall of identical headers; the agent’s actual voice is buried. |
| Tool calls are uniform cards, one per call, with no grouping. | `ToolCard`. | A 20-step exploration becomes 20 boxes and 20 “OUTPUT” disclosures. |
| There is no turn boundary or turn summary. | Timeline renders messages, not turns. | Users cannot see “what happened in this request” or review it as a unit. |
| Reasoning is collapsed into a `details` labelled “RAISONNEMENT”. | `PartView`. | The most useful “why” is hidden and visually heavy when opened. |
| No changed-files summary, no per-turn diff, no verification evidence. | No such part type is rendered; `Patch`/`Snapshot` are only a step-meta line. | Review requires leaving the session for Git, with no attribution to the turn. |
| The timeline refetches the whole session on nearly every event, debounced 140 ms. | `App.tsx` `scheduleTimelineRefresh`; events `message/part`. | Streaming and long sessions become expensive and visually unstable. |
| All parts render at once; no virtualization or `content-visibility`. | `<For each={props.items}>` and nested parts. | A 5,000-part session is slow and memory-heavy. |
| Markdown is split only on triple backticks; no lists, links, emphasis, tables or syntax highlighting. | `TextBlock`. | Agent explanations look like plain text; code is unhighlighted. |
| 26 px gap between every message, plus per-part margins. | `.timeline` gap. | Long sessions require excessive scrolling; density is low where it matters. |
| `aria-live="polite"` wraps the entire timeline. | `Timeline.tsx`. | Screen readers may announce large regions on every streaming update. |
| “EN COURS” / “PRÊT” status is a badge in the header; there is no elapsed time or current action. | Header status. | “Working” does not say what is happening or for how long. |

The Info rack makes the context problem visible:

![Current Session with Info](assets/current-session-info.png)

- The context meter shows **100%** while “TOTAL 10.8M” and “200K CTX” are shown together. The code computes `tokens.input + tokens.output` cumulatively and divides by the model context limit (`SessionView.tsx`), so it is not the current context occupancy. This is misleading in exactly the place where trust matters.
- The rack exposes the raw session ID, token counters and shortcuts, but not the current turn, queue, changed files, or pending approval. It is a debug panel, not a decision panel.
- The rack is hidden below 1180 px, so the information disappears entirely on smaller windows.

### 3.6 Composer and queue

**What works**

- Enter sends, Shift+Enter adds a line, the textarea grows.
- Model favourites and a full model picker are available.
- A stop button appears while busy; the hint changes to queueing.

**What creates friction**

| Observation | Evidence | Impact |
|---|---|---|
| The queue is a count and a hint, not a list. | `queued` boolean; `session.queuedHint`. | Users cannot see, edit, reorder, cancel or steer what they queued. |
| `interrupt` clears the queue. | `api.rs` `interrupt` removes the queue. | “Stop” silently discards follow-up work. |
| A failed run clears the queue. | `start_run` completion path. | Work is lost on provider errors. |
| The button still says “Envoyer” when it will queue. | `Composer.tsx` `send-btn` label. | The consequence of the action is not visible. |
| No context chips beyond Studio attachments. | `Composer` accepts `attachments` only. | Files, selections, failed commands and diffs cannot be attached deliberately. |
| No permission mode. | Permissions are global config only. | Every shell command interrupts, even in a trusted session. |
| No draft persistence or per-session composer state. | Text is component-local. | Switching sessions loses typed work. |
| The composer is visually a raised card with a shadow and a blur-ish header. | `.composer`, `.session-head`. | It reads slightly more “SaaS card” than the flat console identity. |

### 3.7 Permissions

The permission bar appears above the composer with a title, pattern, and Allow/Deny.

![Current Session with Permission (structure)](assets/current-session.png)

**What works**

- It is inline, not a modal.
- It names the permission and the resource.
- Deny is available and visually secondary to Allow.

**What creates friction**

| Observation | Evidence | Impact |
|---|---|---|
| The exact tool input is not shown, only `title` and `pattern`. | `PermissionRequest` type; `permission-bar`. | “shell · npm test” is not enough to judge a destructive command. |
| No risk classification, no diff preview, no working directory, no timeout. | `PermissionAsked` fields. | Users approve blind or deny everything. |
| Allow is a single button; no “allow once / this session / this project”. | `reply_permission` accepts only allow/deny. | The same prompt returns forever, training users to click Allow. |
| `allow_always` is accepted but not persisted. | `reply_permission` treats it as allow. | A misleading API surface. |
| The request times out after 300 s with no countdown. | `ServerApprover` timeout. | The UI can sit on a dead request. |
| There is no “deny with instruction”. | Only allow/deny. | The user cannot redirect the agent from the decision. |

### 3.8 Studio

![Current Studio](assets/current-studio.png)

**What works**

- The preview is served from a real loopback server with a per-session token.
- The inspector bridge can select elements and post a minimal selection.
- Comments and selections become attachments consumed by the next prompt.
- Focus mode and “hide chat” exist.

**What creates friction**

| Observation | Evidence | Impact |
|---|---|---|
| Studio is a side panel that takes 43% of the stage; the chat is squeezed and its title truncates. | `.stage.studio-open` grid; screenshot. | Preview and conversation compete instead of composing. |
| The empty state says “Aperçu” while the tab says “Design · annotations”. | `StudioPanel`. | The concept is unclear: preview, design, or annotation? |
| Only one selection at a time; no multi-select, measurement, viewport presets, console or network. | `StudioPanel` selection state. | Visual context is thin compared with the effort of starting a preview. |
| The start flow requires a command and port in an “advanced” disclosure if auto-detection fails. | `studio.start`. | First use is fragile. |
| The preview is an iframe with `allow-scripts allow-same-origin`; it is a separate loopback origin, but the inspector bridge and API proxy are powerful. | `StudioPanel` sandbox; `studio.rs` proxy. | The trust boundary needs to be documented and kept narrow. |
| No screenshot or DOM snapshot attached to the prompt. | Attachments are text + selection. | The agent often needs to see the rendered result. |

### 3.9 Git and GitHub

![Current Git, non-repository](assets/current-git-empty.png)

**What works**

- The Git surface is unusually complete for a coding-agent app: status, history, branches, stage/unstage, commit, push/pull/fetch, stash, tags, abort, PRs, issues, releases, AI commit message.
- Mutations are explicit and confirm destructive actions.
- It uses `gix` for status and the `git` executable for network/history, a sensible split.

**What creates friction**

| Observation | Evidence | Impact |
|---|---|---|
| Opening Git on a non-repository produces a full-page error with a huge empty field and a branch label “detached”. | Screenshot; `GitView.tsx`. | It looks broken rather than explaining “not a repository” and offering the nearest repo. |
| Git is a separate view, not connected to the session or turn that produced the changes. | `openGit(path)` from session header. | Users must reconstruct which session changed what. |
| The changes view is form-like: commit box, staged list, unstaged list, diff; no keyboard navigation, no partial staging, no hunk actions. | `GitView.tsx`. | Review is slower than in GitHub Desktop/SourceGit/GitButler. |
| `window.confirm` is used for destructive actions. | `GitView.tsx`. | Inconsistent with the custom dialog language; not keyboard/accessible. |
| PR/issues/releases are lists with inline links, not a review workspace. | `GitView.tsx`. | The GitHub integration feels bolted on. |
| No worktree management, even though the table and architecture anticipate it. | `rcode-git` has no create/remove worktree. | Parallel sessions cannot be isolated. |

### 3.10 Settings

![Current Settings](assets/current-settings.png)

**What works**

- Clear sections: General, Providers, Connection, Usage.
- Device flow for OpenCode Console is implemented; the code never leaves the server.
- Provider keys and custom providers are supported.
- Language switch and usage meters exist.

**What creates friction**

| Observation | Evidence | Impact |
|---|---|---|
| The session token is a general setting. | `Settings.tsx` token field. | Security plumbing is presented as a preference. |
| Sections are sparse: three fields and a lot of empty space. | Screenshot. | The page feels unfinished and gives no guidance. |
| No appearance/density/motion/notification/keyboard settings. | `SettingsSection` type. | Users cannot tune the interface to their work. |
| Provider setup is a long list of 200+ providers with inline key fields; no recommended path or health check. | `Settings.tsx`. | Onboarding is a search problem, not a guided flow. |
| “Providers” appears in both the sidebar footer and settings; “Connexion” and “Usage” are separate. | Sidebar + Settings. | The mental model is fragmented. |
| No “check installation” / diagnostics surface, though `rcode doctor` exists. | CLI only. | Desktop users cannot self-diagnose. |

### 3.11 Command palette

![Current Palette](assets/current-palette.png)

**What works**

- `Ctrl/⌘ K` opens from anywhere.
- Actions, sessions and projects are grouped.
- Arrow keys, Enter and Escape work; current session is marked.

**What creates friction**

| Observation | Evidence | Impact |
|---|---|---|
| It is a flat action list plus sessions/projects; no files, settings, models or context actions. | `CommandPalette.tsx`. | It cannot replace navigation or menus. |
| No fuzzy-match highlighting; `matches` is a subsequence check with no score. | `lib.ts`. | Results are not ranked by quality; typing feels imprecise. |
| No recents/frecency, no nested pages, no preview. | Palette. | Every command is one step; complex actions still require the mouse. |
| Actions do not show their shortcuts. | Rows have no `hint` for keys. | The palette does not teach the keyboard model. |
| No “this session” context group. | Actions are global. | On a session, the most likely actions are not first. |

### 3.12 Mobile

![Current Mobile Home](assets/current-mobile-home.png)

**What works**

- The sidebar becomes a drawer; a mobilebar exposes menu, search and new session.
- The home stacks cleanly; the composer spans the width.
- The model picker becomes a bottom sheet.

**What creates friction**

| Observation | Evidence | Impact |
|---|---|---|
| No bottom navigation; switching between Inbox/Sessions/Projects requires the drawer. | Mobilebar. | The app feels like a compressed desktop, not a mobile control surface. |
| The mobilebar title is the only context; no status/queue. | `.mobilebar-title`. | A running session is invisible when the drawer is closed. |
| Studio stacks 43/57 and the preview becomes a short strip. | Media query. | Visual review on a phone is impractical. |
| Review/diff surfaces do not exist, so mobile cannot supervise a turn. | No review UI. | The phone can start work but not finish it. |

---

## 4. Cross-cutting problems

### 4.1 The product has no model of attention

This is the root issue. The engine knows whether a run is active (`runs` map), whether a permission is pending, and how many prompts are queued. The UI knows `busy`, `permission`, `queued`. But there is no durable, first-class answer to:

- Which sessions are waiting on me?
- Which finished while I was away?
- Which failed?
- Which did I already review?
- How long has each been in this state?

Without that, every other surface is a list of sessions rather than a work queue.

### 4.2 The transcript is not a work record

The current timeline is a faithful event stream: messages and parts. It is not a **work record**: it does not group activity, mark turns, attribute changes, record verification, or support review. The user must read the stream and then open Git to understand the result. This is the biggest gap between R-Code and the best agent tools.

### 4.3 The UI state is too coarse

- One `view` signal and one `current` session.
- One full timeline array, refetched on events.
- One `busy` boolean, one `queued` boolean, one `permission` object.
- No unread, no drafts, no tabs, no history, no per-session scroll.

This makes continuity impossible and forces every new feature into the same single-session screen.

### 4.4 The visual identity is strong but under-applied

The carbon/warm-white/mustard system is distinctive. But:

- The body references `"Inter"` and code references `"JetBrains Mono"` without loading either. On Linux the fallback can be DejaVu, which weakens the editorial feel and changes metrics.
- English and French are mixed: “Studio”, “Git”, “Providers”, “CHATS”, “PROJETS”, “DÉTAILS”, “EN FILE”. Some labels are sentence case, others uppercase, some are nouns in English inside French sentences.
- Shadows, backdrop blur and raised cards appear in a system whose DNA is flat hairlines.
- The display face is used on Home and empty states; inside the session, hierarchy collapses to 10–14 px text with little contrast between roles.
- The info rack uses 9–10 px labels and faint text at the edge of legibility.

### 4.5 Performance and scale are not designed

- The full timeline is refetched on `message.created`, `part.created`, `part.updated`, `message.updated`, with a 140 ms debounce.
- The whole timeline is rendered; no virtualization.
- The model picker filters up to 500 models and renders them in groups.
- Code blocks are not highlighted; markdown is minimal.
- SSE reconnect is a fixed 1.2 s retry with no backoff or visibility pause.
- Event payloads carry full parts; streaming text updates repeat large strings.

At 36k parts the current data set is already beyond what a flat DOM wants to handle.

### 4.6 Accessibility and input

Positive: focus-visible outlines, focus trapping in dialogs, keyboard navigation in the action menu and palette, `aria-pressed` on favourites, labels on most icon buttons, reduced-motion media queries.

Gaps:

- 9–10 px micro-labels are below comfortable reading size, especially at 100% zoom.
- Status is often colour + dot only; no text in the collapsed sidebar.
- The whole timeline is an `aria-live` region; streaming updates can be noisy.
- Toasts disappear on a timer with no pause-on-hover/focus.
- `window.confirm` is used in Git.
- No skip link, no landmark navigation, no documented keyboard map.
- The mobile touch targets for row actions are small; hover-only actions are inaccessible on touch.
- No high-contrast or light theme; focus is mustard, which can be low-contrast on mustard-filled controls without a dark ring.

### 4.7 Trust and security surface

R-Code is unusually security-conscious for a local app. The redesign must not weaken that. Current issues to address:

- The session token lives in `localStorage` and can appear in the URL; the settings screen exposes it.
- No CSP is configured for the app webview.
- The preview proxy can carry the app token for R-Code’s own preview; keep that exception narrow and documented.
- Permission requests do not show the exact input or risk.
- “Allow always” is accepted but not persisted, which is worse than not offering it.
- Session archive/delete and Git destructive actions are not consistently confirmed or undoable.

---

## 5. What already works and must be preserved

| Strength | Why it matters | Keep / evolve |
|---|---|---|
| Local-first, single binary | Differentiator versus cloud agent tools; trust. | Keep; make it visible in the UI (“Local”, connection status). |
| Durable event log + replay | Crash-safe timelines, reconnect. | Keep; build incremental client state on it. |
| Rust engine and provider abstraction | Performance and portability. | Keep; add status/checkpoint/queue features at the right layer. |
| Permission engine with path confinement | Safety. | Keep; make decisions legible and scoped. |
| Comprehensive Git/GitHub | Users can finish work without another tool. | Keep; integrate with turns and review. |
| Studio preview + inspector | Visual context for frontend work. | Keep; promote to a peer surface and deepen. |
| Model picker with favourites/recents | Power-user ergonomics. | Keep; add provider health and recommendations. |
| Carbon/warm-white/mustard identity | Distinctive, not generic. | Keep; tighten discipline and typography. |
| Reduced-motion support | Accessibility. | Keep; extend to all motion. |
| i18n structure | French/English. | Keep; fix parity and copy. |

---

## 6. Severity ranking

| Severity | Problem | Why |
|---|---|---|
| **Critical** | No attention/inbox model | The product cannot be used to supervise more than one session. |
| **Critical** | No turn-level review/checkpoints | Agent work cannot be trusted or safely accepted. |
| **Critical** | Queue is invisible and destroyed on stop/failure | Users lose work; “stop” is unsafe. |
| **High** | Flat, ungrouped timeline with full refetch | Long sessions are unreadable and slow. |
| **High** | Single-session navigation, no tabs/history/drafts | Context switching loses work. |
| **High** | Permissions lack input/risk/scope | Users approve blind or deny everything. |
| **High** | Studio is a squeezed side panel | Visual context is underused. |
| **High** | Desktop is a webview without native affordances | “Open folder” as a text prompt is a first-run failure. |
| **Medium** | Inconsistent type/copy/colour discipline | Perceived quality is below the engine’s quality. |
| **Medium** | Settings exposes token and lacks guidance | Trust and onboarding. |
| **Medium** | Git is disconnected and error states are poor | Review and completion are slower than they should be. |
| **Medium** | Accessibility gaps | Excludes users and weakens keyboard-first claims. |
| **Low** | Mobile lacks bottom nav/review | Important but secondary to desktop supervision. |

---

## 7. The five questions the redesign must answer

1. **When I open R-Code, what needs me?** → Inbox with durable attention states.
2. **What is this session doing, and what did it just do?** → Status line + turn ledger + activity groups.
3. **What exactly will I approve?** → Inline approval with input, risk, scope, and deny-with-instruction.
4. **What changed, and is it any good?** → Turn change set, diff review, verification evidence, revert.
5. **How do I get back to where I was?** → Tabs, history, drafts, scroll restore, recents, command palette.

The rest of this plan answers them.
