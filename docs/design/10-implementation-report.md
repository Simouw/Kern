# 10 — Implementation report

Status: **P0 and the core of P1 shipped; parts of P2/P3 are in place; the rest is intentionally pending.** Production UI was changed for the first time in this step, after the plan was complete.

---

## 1. What shipped

### 1.1 Backend — durable attention

- Added `SessionState` to `rcode-schema` and a `0002_session_state` migration with a backfill for existing sessions.
- Added store methods for `session_state` and persisted queue entries in `session_inbox`.
- Added APIs:
  - `GET /api/inbox`
  - `POST /api/session/:id/read`
  - `POST /api/session/:id/reviewed`
  - `GET /api/session/:id/queue`
  - `DELETE /api/session/:id/queue/:queueID`
  - `POST /api/session/:id/queue/:queueID/resume`
- `GET /api/session/:id/state` now includes the durable state.
- Run lifecycle updates status:
  - start → `working`
  - permission requested → `needs_approval`
  - permission answered → `working`
  - success → `done` + unread
  - failure → `failed` + unread
  - stop → `done` with `last_outcome=stopped`
  - review → `reviewed`
  - archive → `archived`
  - imported read-only → `read_only`
- Queue safety:
  - queue entries are persisted when queued;
  - **stop and failure no longer clear the queue**;
  - queued entries can be removed or resumed;
  - a successful run still drains the next entry as before.
- Removed the duplicate `/api/provider` route found during the audit.
- Added an integration test for inbox `done → reviewed`.

### 1.2 UI — the control-room shell

- Replaced the single-session `App` shell with:
  - a **64 px rail** (Inbox, Sessions, Projects, Search, Settings, connection);
  - a **context panel** (views, projects, open sessions, recent);
  - a **stage** with session tabs and surface tabs;
  - a **signal rail** (status, turn, context, queue, session).
- Added `control.css` with the new shell, inbox, cockpit, ledger, approval, review, signal and responsive styles.
- Added the new components:
  - `Rail.tsx`
  - `ContextPanel.tsx`
  - `InboxView.tsx`
  - `Cockpit.tsx`
  - `TurnLedger.tsx`
  - `SignalRail.tsx`
  - `ReviewView.tsx`
  - `PreviewView.tsx`
- Added `SessionState`, `InboxEntry`, `QueueEntry` and API methods to `api.ts`.

### 1.3 Inbox

- Sections: Needs you, Working, To review, Quiet.
- Filters: Needs you / Working / To review / All.
- Cards show title, project, current action or pending title, age, queued count.
- Inline actions:
  - Allow once / Deny for approvals (using the pending permission id);
  - Answer / Inspect / Open;
  - Review / Mark reviewed for completed turns.
- Empty state is specific and offers “New session”.

### 1.4 Session cockpit

- Session header with project/model/agent crumbs, editable title, status, Review, Preview, Git, More.
- Surface tabs: Conversation / Changes / Preview.
- Detail presets: Compact / Standard / Full.
- Turn ledger:
  - user turn label and prompt;
  - activity groups (Explored / Changed / Ran / Used tools);
  - thought rows;
  - prose with code blocks;
  - inline errors;
  - turn summary with outcome, duration, files, evidence and Review.
- Approval card:
  - exact pattern/command;
  - permission kind and heuristic risk;
  - context;
  - Allow once / Deny / Deny & tell agent with a note input.
- Queue dock above the composer with remove/send actions; queue also lives in the signal rail.
- Composer label changes to `Queue` while busy.

### 1.5 Review

- New `ReviewView` with:
  - last-turn file list derived from edit/write/patch tool calls;
  - per-file diff output where available;
  - evidence list from shell commands;
  - “Open in Git” and “Mark reviewed”;
  - explicit “no diff captured” where tool output has no patch.
- The review is **honest about its current scope**: it is a last-turn, tool-derived view, not yet a checkpoint-backed hunk review.

### 1.6 Preview

- Studio is now a full stage surface (`PreviewView`) instead of a squeezed side panel.
- It reuses the existing sandboxed preview, inspector and attachment flow.
- Context and signal rails are hidden on Preview to give the canvas width.

### 1.7 Navigation and continuity

- Open session tabs, tab close, new tab, persisted tab IDs.
- Context panel open/close (`Ctrl/⌘ B`) and signal rail (`Ctrl/⌘ \`).
- Deep links `?session=` still work.
- Mobile bottom navigation and responsive layout below 820 px.
- Rail/action focus rings and aria labels.

### 1.8 Permission mode: “Never ask”

- Added a persisted global setting, `neverAskPermissions`.
- Settings → Autorisations has a monitored/full-access toggle with a warning and the safety facts.
- The setting is enforced for new runs:
  - a policy decision of `ask` becomes `allow`;
  - **`deny` still wins**;
  - workspace path confinement, sensitive-file protection and explicit deny rules still apply.
- The session header shows `FULL ACCESS` and the signal rail shows the active mode.
- `rcode run` reads the same setting from the config.
- Added an agent test proving an `ask` write executes without a prompt when enabled.

### 1.9 P0 hygiene

- Removed the session token field from General Settings.
- Composer label reflects queue behavior.
- Added i18n keys for queue/review/preview.
- Bundled Inter and JetBrains Mono as Latin-subset WOFF2 files; removed the phantom font references.
- Fixed the missing icon names (`inbox`, `diff`, `shield`, `question`, `file`, `arrow-left`).
- Added the Tauri dialog plugin and global API so desktop “Open project” uses a native folder picker; browser falls back to the text prompt.
- Fixed the old duplicated provider route.

---

## 2. Verification

Run in this workspace:

```bash
cargo check --workspace
cargo test -p rcode-storage -p rcode-server
cargo test -p rcode-agent
cargo build -p rcode-cli
cd ui && npx tsc --noEmit && npm run build
cargo check -p rcode-desktop
```

Results:

- `cargo check --workspace`: passes.
- `cargo test -p rcode-storage -p rcode-server`: 12 API tests + 6 storage tests pass, including the new inbox `done → reviewed` test.
- `cargo test -p rcode-agent`: 11 tests pass, including `never_ask_allows_ask_tools_without_a_prompt`.
- `cargo build -p rcode-cli`: passes.
- `npx tsc --noEmit`: clean.
- `npm run build`: passes; JS 208 KB (59 KB gzip), CSS 116 KB (18.6 KB gzip).
- `cargo check -p rcode-desktop`: passes with `tauri-plugin-dialog`.

Manual checks against a copy of imported data:

- Inbox renders 141 sessions and correctly filters to a `done` session.
- Mark reviewed moves the session to `reviewed` and clears unread.
- Queue entries persist and appear in both the signal rail and queue dock.
- Settings → Autorisations toggles “Never ask”, persists `neverAskPermissions`, shows the warning, and the session header shows `FULL ACCESS`.
- Session tabs, context panel collapse, signal rail, detail presets, approval card, review and preview surfaces render.

Screenshots: `docs/design/assets/implementation-*.png`.

---

## 3. Deviations from the plan

| Planned | Shipped | Why |
|---|---|---|
| Checkpoint-backed turn diff | Last-turn tool-derived diff | Checkpoints require pre/post file capture and a new schema; scoped for P2. The current view never claims more than it has. |
| Hunk-level revert | Whole file list + “Open in Git” | Needs checkpoints and hash-guarded reverse patches. |
| Queue steering at a boundary | Queue + Send now / resume; no `steer` execution | The engine has no boundary hook yet; `steer` is persisted but not executed. The UI does not expose a misleading Steer action except the badge in the prototype. |
| Context chips in the composer | Queue and approval are wired; composer context chips not yet | The composer still uses the existing attachment/Studio flow. The chip tray is a P1 remainder. |
| Native notifications | Not implemented | Requires `tauri-plugin-notification` and a notification policy; next slice. |
| Bundled fonts | Bundled Inter + JetBrains Mono WOFF2 | Self-hosted Latin subsets; no network font request. |
| Full provider/settings redesign | Token field removed; rest retained | Provider onboarding is a larger flow; the shell had priority. |
| Worktrees | Not implemented | Depends on review/turn attribution being stable. |
| Preview multi-select/measurement/screenshot | Existing single-selection inspector | The surface is promoted, but the inspector depth remains P3. |

---

## 4. Known gaps / next slice

1. **Fonts.** Bundle Inter Variable + JetBrains Mono; the current fallback undermines the intended typography.
2. **Composer context chips.** Files, selections, failed commands and diffs as chips; `@` mentions.
3. **Queue execution.** Steering at a step boundary, or remove the badge and keep Send now.
4. **Checkpoints.** Pre/post images for write/edit/patch; per-turn diff; whole-turn revert; then hunk review.
5. **Turn records.** Server-side `turn.started/completed` so summaries and evidence do not depend on client derivation.
6. **Command palette depth.** Files/settings/modes, nested pages, frecency; current palette has session actions but is still close to the old one.
7. **Settings.** Real appearance/density/notifications/keyboard/permissions sections; provider onboarding.
8. **Native notifications + window state + menu.**
9. **Session status in `SessionsView`** (the full list still uses the old row).
10. **Visual QA.** A few old components (Settings, Git) still inherit pre-redesign spacing and need the new tokens.

---

## 5. Files changed (high level)

**Engine / server**

- `crates/rcode-schema/src/session.rs`, `lib.rs`
- `crates/rcode-storage/src/migrations.rs`, `lib.rs`
- `crates/rcode-server/src/api.rs`, `lib.rs`, `tests/api.rs`
- `crates/rcode-desktop/src/main.rs`, `Cargo.toml`, `tauri.conf.json`, `capabilities/default.json`

**UI**

- `ui/src/App.tsx` (new shell)
- `ui/src/api.ts`
- `ui/src/i18n.ts`
- `ui/src/index.tsx`
- `ui/src/control.css` (new)
- `ui/src/components/Rail.tsx`, `ContextPanel.tsx`, `InboxView.tsx`, `Cockpit.tsx`, `TurnLedger.tsx`, `SignalRail.tsx`, `ReviewView.tsx`, `PreviewView.tsx` (new)
- `ui/src/components/Composer.tsx`, `Settings.tsx`, `CommandPalette.tsx`, `icons.tsx` (edits)

**Docs**

- `docs/REDESIGN.md`
- `docs/design/*`
- `docs/design/prototype/*`
- `docs/design/assets/*`

---

## 6. Recommended next move

Do **one focused P2 slice** before adding more surface:

1. server-side turn records (`turn.started/completed`);
2. pre/post file checkpoints for `write`/`edit`/`patch`;
3. turn diff + whole-turn revert;
4. then hunk-level review and line comments.

That closes the trust loop the inbox now opens. Adding more inbox or preview polish before review exists would make the product better at *finding* work but not at *certifying* it.
