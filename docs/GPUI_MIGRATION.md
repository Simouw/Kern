# GPUI migration — R-Code desktop

**Status:** implementation complete for the core control room; the legacy SolidJS UI remains in
`ui/` and is still served by `rcode serve` / Tauri. The GPUI application is
`crates/rcode-app` (binary `rcode-app`).
**Baseline:** `db95394` plus the working-tree engine changes present at migration time.
**GPUI:** `gpui 0.2.2` from crates.io (Apache-2.0).

![Session](design/assets/gpui/session.png)

---

## 1. What was built

A native desktop client for the existing R-Code engine:

- **Inbox** — attention before inventory. Needs you / working / recently finished, across
  projects, with approvals answered inline.
- **Sessions** — searchable list, project filter, session stage.
- **Session** — header, status, `Conversation / Changes / Preview` surfaces, detail control
  (Compact / Standard / Full), turn ledger, composer, queue, signal rail.
- **Turn ledger** — grouped tool activity, collapsible detail, reasoning rows, errors,
  approval cards lifted to the end of the turn, turn footer with duration, files, delta,
  commands, test evidence, cost and review action.
- **Changes** — worktree status, staged/unstaged files, touched-by-agent files, unified diff.
- **Git** — status, staging, AI commit message, commit, fetch/pull/push, history, branches.
- **Settings** — workspace, layout, keyboard, OpenCode Console device flow, usage meters,
  providers, model catalog, permission policy, about/credits.
- **Command palette** — `Ctrl+K`, grouped commands, sessions and models, keyboard navigation,
  run on `Enter`, `Esc` to dismiss.
- **Preview** — Studio lifecycle, dev-server URL, external browser handoff, explicit native
  boundary.
- **New session / rename / delete / deny-with-instruction dialogs**, toasts, menus.
- **Restores the last session** on launch (and `RCODE_OPEN_SESSION` for deterministic runs).

The engine, storage, providers, tools, MCP, permissions, Git and Studio APIs are untouched.
The GPUI client uses exactly the same HTTP + SSE contract as the web UI.

### Screens

| Inbox | Command palette |
|---|---|
| ![Inbox](design/assets/gpui/inbox.png) | ![Palette](design/assets/gpui/palette.png) |

| Changes / review | Menus |
|---|---|
| ![Changes](design/assets/gpui/changes.png) | ![Menu](design/assets/gpui/session-menu.png) |

---

## 2. Architecture

```
┌──────────────────────────── rcode-app (one process) ────────────────────────────┐
│ main thread: GPUI 0.2.2                                                        │
│   Root (app.rs) ── views/* ── kit/* (theme, editor, primitives)                │
│        │                                                                        │
│        │  Backend (backend/mod.rs)                                              │
│        │    reqwest + bearer token  ───────────────┐                            │
│        │    SSE reader (reconnect/backoff)         │                            │
│        │    tokio Handle, oneshot bridge            │                           │
│        ▼                                            ▼                           │
│  background tokio runtime ────────────────► embedded axum server                │
│                                              (rcode-server, random loopback port)│
│                                              SQLite · agent · tools · Git · Studio│
└─────────────────────────────────────────────────────────────────────────────────┘
```

- **No engine rewrite.** `server.rs` boots the same store/engine/MCP/Studio wiring as
  `rcode-desktop`, binds `127.0.0.1:0`, and generates a per-process token.
- **Threading.** GPUI owns the main thread. Requests run on a dedicated multi-thread tokio
  runtime; results cross back through `oneshot`; the UI applies them inside
  `Entity::update`. SSE is parsed on tokio and forwarded over an unbounded channel.
- **State.** One `Root` entity owns workspace data, the open session, timeline, queue,
  overlays and preferences. Views are pure functions of that state.
- **Persistence.** `~/.config/rcode/gpui-ui.json` stores layout, detail level, last
  session, model and agent. User data remains in SQLite and the credential vault.
- **Assets.** A build script embeds fonts and SVG icons through a generated `AssetSource`
  table (`assets.rs`), so the binary is self-contained.

### Crate layout

```
crates/rcode-app/
  src/main.rs            window, fonts, keymap
  src/server.rs          embedded engine + HTTP server
  src/backend/{mod,dto}.rs   transport + wire types (camelCase contract)
  src/app.rs             state, actions, event pump, shell render
  src/theme.rs           design tokens
  src/persistence.rs     UI preferences
  src/kit/               editor (multiline, IME) + primitives
  src/views/             chrome, context, inbox, session, timeline, composer,
                         signal, palette, menu, dialog, review, git, settings,
                         preview, format
  assets/fonts|icons|…   embedded, licensed assets
```

### Editor

`kit/editor.rs` is the only substantial piece derived from existing code. It adapts the
structure of GPUI's `examples/input.rs` (Apache-2.0): the `Element` +
`EntityInputHandler` protocol for a text field. The published framework ships no text
widget. Extensions written here: wrapped multiline shaping (`shape_text`), paragraph
mapping, vertical cursor movement, scrolling, selection quads across wrapped rows,
auto-growing composer, submit/escape events, and focus/IME plumbing.

---

## 3. Design foundation

R-Code's identity is preserved: carbon surfaces, warm white, one mustard signal,
hairlines, editorial display type, technical micro-labels. Tokens live in
`src/theme.rs` and match `docs/design/05-design-system.md`.

| Group | Values |
|---|---|
| Surfaces | `#0e0f10` canvas · `#121314` side · `#18191b` surface · `#1f2123` hover · `#282a2d` active · `#0b0c0d` inset |
| Hairlines | `#34373a` / `#26282b` / `#1d1f21` |
| Text | `#f2f1ed` / `#b9bab7` / `#818482` / `#5f6261` |
| Signal | `#ddb867` accent · `#74d39c` success · `#e8b975` warning · `#ff7b76` danger · `#f1f0ea` solid |
| Layout | rail 64 · context 296 · signal 304 · header 60 · tabs 38 |
| Controls | 28 / 32 / 36 px · radius 4 / 6 / 8 / 10 · 4 px spacing base |
| Type | Inter (UI) · Inter Display (titles) · JetBrains Mono (IDs, metrics, code) |

Responsive rules: below 1320 px the signal rail becomes an overlay; below 1024 px the
context panel becomes an overlay, so the stage never collapses below a readable measure.

---

## 4. Reference research and component inventory

Clones (read-only research, outside this repository):

| Project | Commit | Licence | Reuse class |
|---|---|---|---|
| Zed | `0a514d7ef59c6357878a244fdf8365d03c504767` | GPL-3.0 overall; **gpui Apache-2.0**; `crates/ui` GPL-3.0 | gpui: **direct dependency**. `crates/ui`: **specification only, no code** (GPL incompatible with MIT) |
| Onlook | `721de14a519d603cea05faebfe669af853b0a59e` | Apache-2.0 (icons/brand excluded) | mechanics + metrics, re-implemented |
| GitButler | `df200e87422b58ce1028c95376fed113a0296262` | FSL-1.1-MIT (source-available, non-compete) | **specification only, no code** |
| Cline | `85d1815386dc592d20de42125aac4e64cca61f36` | Apache-2.0 | mechanics re-implemented |

| Component | Source | Reuse | Where in R-Code |
|---|---|---|---|
| GPU renderer, windowing, text shaping, focus, actions | Zed `gpui` 0.2.2 (Apache-2.0) | **Direct dependency** | entire app |
| Text field protocol (`Element` + `EntityInputHandler`, UTF-16 conversion, IME) | Zed `gpui/examples/input.rs` (Apache-2.0) | **Adapted** | `kit/editor.rs` + multiline extension |
| Button geometry/states: heights 22/28/32, 8 px padding, 4 px gap, 4 px radius, subtle/outlined/filled derivation | Zed `crates/ui` (GPL) | native reconstruction | `kit::Button` (28/32/36, radius 6 — R-Code ramp) |
| Icon sizes 12/14/16/48, square 20 px icon buttons | Zed `crates/ui` | native reconstruction | `kit::icon`, `IconButton` |
| Context menu: min width 200, elevation, 6 px list padding, 20–24 px rows, `snap_to_window` 8 px, keyboard actions | Zed `crates/ui` | native reconstruction | `views/menu.rs` (248 px, 28 px rows) |
| Tab bar: 32 px bar, 31 px tab, active bottom seam, muted→text colour | Zed `crates/ui` | native reconstruction | session surface tabs (38 px R-Code ramp) |
| Modal: header/body/footer rhythm, focus restore, backdrop wash | Zed `crates/ui` | native reconstruction | `views/dialog.rs` |
| Tooltip: 500 ms delay, 8 px padding, elevated surface | Zed gpui + `crates/ui` | native reconstruction | `kit::TooltipText` |
| Scrollbar: 6 px, 4 px track, 25 px min thumb, fade | Zed `crates/ui` | not reconstructed (GPUI paints none; overlay scrollbars are a pending item) | — |
| Approval card: product-authored risk sentence above the command; primary first, secondary full-width; decision latch | Cline `BUTTON_CONFIGS`, `ActionButtons` (Apache-2.0) | native reconstruction | `views/timeline.rs::approval_card` |
| Pending approvals lifted out of transcript order | Onlook `ToolCalls.tsx` (Apache-2.0) | native reconstruction | approval rendered after the last turn |
| Tool rows: one-line verb + target + status, detail full width, chevron on hover, failure dimmed | Onlook `ToolRow`/`ink` (Apache-2.0) | native reconstruction | `views/timeline.rs` groups |
| Activity grouping by intent (explore / edit / run) and present-participle summaries | Cline tool groups (Apache-2.0) | native reconstruction | `build_rows`, `group_label` |
| Cost pill, context meter, subagent-style status glyphs | Cline task header / subagent rows (Apache-2.0) | native reconstruction | signal rail |
| Command palette: top-centred overlay, grouped results, keyboard selection, run on Enter | Linear (observed) | native reconstruction | `views/palette.rs` |
| Dense rows, hairline separators, selected-row fill, right-aligned tabular numbers | Linear (observed) + GitButler rows (FSL, spec only) | native reconstruction | context lists, sessions table |
| Commit panel density, staged/unstaged split, branch glyphs | GitButler (FSL, spec only) | native reconstruction | `views/git.rs` |
| Lane/column queue visualisation | GitButler `MultiStackView` (FSL) | **rejected** (no virtualisation, wrong shape for a prompt queue); replaced by a compact queue strip above the composer | `views/composer.rs` |
| Selection overlay, 32 px orb → 280 px composer, box-model shading | Onlook (Apache-2.0) | **not applicable** without an embeddable preview surface; the preview boundary is documented below | — |
| `corner-shape: superellipse`, blurred glass, translucent gradients | Onlook | **rejected** (no CSS; conflicts with R-Code's flat hairline identity) | — |
| VS Code theme variables, codicon metrics | Cline | **rejected** (would import an editor theme R-Code does not own) | — |

Exact values implemented (source of truth: `src/theme.rs`, `src/kit`, `src/views`):

- Rail 64, panel widths 296/304, header 60, surface tabs 38, session rows 56, inbox rows 44.
- Buttons 28/32/36 high, 8/10/12 padding, 6 radius, 6 gap.
- Palette 620×520 max, top offset 86, 38 px result rows, 52 px query row.
- Menus 248 wide, 28 px rows, 4 px inner padding, radius 8, 8 px window snap (logical).
- Diff: 12 px mono, 19 px line height, 44 px line-number gutter, `+`/`-`/`@@` inks.
- Motion: 900 ms linear spinner; short entrances; no decorative loops.

---

## 5. Functional coverage

| Capability | GPUI app | Notes |
|---|---|---|
| List / open sessions, project filter, search | ✅ | search filters title + directory |
| Create session (directory / known project) | ✅ | dialog, model + agent carried |
| Rename / delete session | ✅ | menus + confirmation |
| Read-only imported sessions | ✅ | badge + Adopt action |
| Send prompt, streaming transcript | ✅ | SSE message/part deltas |
| Queue while busy, send-now, delete | ✅ | queue strip + signal rail |
| Interrupt | ✅ | `Ctrl+.` / Stop |
| Approvals allow / deny / deny-with-instruction | ✅ | inline card, menu action |
| Model / agent selection | ✅ | composer menus, settings catalog |
| Detail levels Compact/Standard/Full | ✅ | expands tool groups |
| Changes review + mark reviewed | ✅ | worktree diff |
| Git status/stage/unstage/commit/AI message/fetch/pull/push/history/branches | ✅ | Git screen |
| Settings: layout, shortcuts, models, permissions | ✅ | |
| OpenCode Console device flow, usage meters, logout | ✅ | keyring/vault unchanged |
| Studio start/stop, open preview URL | ✅ | browser handoff |
| Command palette | ✅ | commands, sessions, models |
| Session restore / window layout persistence | ✅ | `gpui-ui.json` |
| Studio attachments, annotations, selection sync | ❌ | API untouched; available in the web UI |
| GitHub PRs / issues / releases | ❌ | API untouched; available in the web UI |
| Project creation beyond session directories | ⚠️ | projects are listed and used; a dedicated project manager is pending |
| MCP configuration UI | ❌ | CLI/config file; untouched |
| Embedded browser preview | ❌ | deliberate: see §7 |
| Multi-window, drag-and-drop, undo/redo | ❌ | not in this increment |

---

## 6. Validation

Environment: Arch Linux, Hyprland/Wayland, NVIDIA + AMD hybrid GPU, 1920×1080. Screenshots
captured with `grim`; interaction driven with `ydotool` on a dedicated workspace.

Tested:

- Launch with embedded server; boot data (inbox, sessions, projects, models, providers,
  agents, config, usage, auth).
- Restore a 102-message imported session; turn ledger; markdown headings/bullets/code;
  autoscroll; signal statistics; composer.
- Palette open/close, query, keyboard movement, Enter.
- Changes surface, file selection, empty worktree state, mark-reviewed.
- New-session dialog, project menu, session menu, approval card, toasts.
- Window controls (pointer-only activation), focus handoff to composer.
- Keyboard: palette, navigation (`Ctrl+1..5`), panels (`Ctrl+B/J`), stop (`Ctrl+.`),
  send (`Ctrl+Enter`), PageUp/PageDown.
- `cargo test -p rcode-app` — 7 unit tests (formatting, turn assembly, tool grouping,
  diff statistics).
- Build with the workspace (`cargo build -p rcode-app`, release not exercised).

Observed and fixed during validation:

- `cmd-*` bindings are Super on Linux; switched to `secondary-*` (Ctrl) and platform-aware
  labels.
- Contractive flex row collapsed the stage on narrow tile widths; replaced with absolute
  panel slots plus overlay breakpoints.
- Keyboard `Enter` could activate a focused window control; controls now use pointer
  down only.
- Startup restore raced the session list; restore is deferred until sessions load.
- GPUI 0.2.2 damage tracking can leave stale glyphs after programmatic scroll in this
  software-rendered environment; `window.refresh()` clears them (used after autoscroll).

Known visual caveats:

- Screenshots in this document are real captures, not mockups; a few were taken during
  compositor resizes and show transient clipping. They are not pixel-diffed against the
  references.
- GPUI 0.2.2 paints no scrollbars. Scroll works with wheel/trackpad and PageUp/PageDown;
  an overlay scrollbar is the next fidelity item.
- No screen-reader semantics: 0.2.2 lacks ARIA/role APIs. Keyboard paths exist.

---

## 7. Deliberate deviations and remaining limitations

1. **No embedded browser.** GPUI has no web engine. Studio's dev server is started and
   opened in the system browser; the preview URL and lifecycle stay in-app. Shipping a
   second Chromium would violate the "one native process" constraint of this migration.
   Consequence: Onlook's in-page selection/box-model overlay could not be reproduced
   natively. This is the single largest deviation from the reference corpus.
2. **Markdown is structural, not inline-styled.** Headings, lists, quotes and fenced code
   blocks are rendered with distinct typography; bold/italic/inline code markers are
   stripped rather than styled, because GPUI 0.2.2's styled text cannot mix families or
   weights inside a wrapped paragraph.
3. **No transcript virtualisation.** Variable-height turns are rendered in a scroll column.
   Long sessions work (102 messages tested) but a 1000-turn session will cost frames.
   `list`/`uniform_list` are available for a future fixed-height row model.
4. **Editor scope.** Multiline input supports selection, IME, clipboard, Home/End,
   Up/Down, wrapping and auto-grow. No undo/redo stack, word-jump, or syntax highlighting.
5. **English UI.** The web client's French translations were not ported; the copy follows
   the same terse voice.
6. **No code from GPL/FSL projects.** Zed's `crates/ui` and GitButler were read as
   specifications only. Onlook/Cline code was read but rewritten for GPUI; their icons,
   brand assets and themes are not used.
7. **`xattr` patch.** `zed-async-tar` (via `gpui_http_client`) references macOS-only
   `libc::ENOATTR` on Linux. `third_party/xattr` maps it to `ENODATA`; nothing else changes.
8. **Platform support.** Verified on Linux/Wayland only. The GPUI API surface used is
   cross-platform, but Windows/macOS builds are untested; fonts are embedded, so they do
   not depend on system installations.

---

## 8. Licensing and provenance

| Item | Licence | Use |
|---|---|---|
| R-Code | MIT | this application |
| GPUI 0.2.2 | Apache-2.0 | dependency |
| `examples/input.rs` structure | Apache-2.0 | adapted with attribution (see `kit/editor.rs`) |
| Inter (static TTFs) | SIL OFL 1.1 | embedded; licence in `assets/fonts/Inter-OFL.txt` |
| JetBrains Mono (static TTFs) | SIL OFL 1.1 | embedded; licence in `assets/fonts/JetBrainsMono-OFL.txt` |
| Icons | R-Code's own path set (MIT) | `assets/icons/*.svg` |
| `xattr` 0.2.3 | MIT | vendored one-line Linux fix |
| Zed `crates/ui` | GPL-3.0 | **not copied**; measurements only |
| GitButler | FSL-1.1-MIT | **not copied**; behaviour described |
| Onlook / Cline | Apache-2.0 | mechanics re-implemented; no code or assets copied |

Fonts and licence texts are embedded under `crates/rcode-app/assets/fonts/`; the build
script embeds them into the binary.

---

## 9. Build and run

```bash
cargo build -p rcode-app
./target/debug/rcode-app

# deterministic screenshots / demo: open a known session
RCODE_OPEN_SESSION=ses_xxx ./target/debug/rcode-app
```

The app starts its own engine and server; no `rcode serve` is required. `RCODE_DB`
overrides the database path, as in the CLI. Closing the window stops the process.

The legacy surfaces remain available:

```bash
cargo build -p rcode-cli
./target/debug/rcode serve --port 4096 --open   # SolidJS web UI, all API-only screens
cargo build -p rcode-desktop                    # Tauri shell
```
