# Changelog

All notable changes to Kern are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [1.1.1] — 2026-12-02

In-app project folder browser, unified multi-provider usage & quota tracking, hands-on
guided product tour covering Studio, Git & Inspector directly on live controls, and
repository documentation screenshots.

### Added

- **In-app directory browser** (`GET /api/fs/dirs`, `POST /api/fs/mkdir`,
  `FolderPickerModal`): browse local directories natively inside Kern across both web
  and desktop shells with Quick Places, clickable breadcrumbs, `~` path expansion,
  filter search, hidden-folder toggle, subfolder creation, and Git repository detection.
- **Multi-provider usage dashboard** (`Store::provider_usage`, `GET /api/usage`):
  aggregates local session telemetry per provider and per model alongside concurrent
  live account balances/quotas for OpenCode Console/Go, OpenRouter, and DeepSeek.
- **Hands-on interactive tour upgrade** (`TOURS.core` v4, `TOURS.workbench` v3):
  automatically opens Studio Live Preview (launch config + `Select (⌘I)` / `768`/`390`
  viewports), Git Diffs & AI Commits, and App & Binary Inspector inputs/AI tools/tabs,
  including safe isolated demo canvases when starting with an empty workspace.
- **README screenshots** under `docs/screenshots/` showcasing Obsidian dark theme, Bone
  light theme, Studio Live Preview, Git Diffs, App & Binary Inspector, and Usage.

### Changed

- Refined tour modal/popover spacing, keyboard focus rings, interactive hint scoping
  within spotlight cutouts, and responsive 2×2 KPI layout in **Settings → Usage**.
- Hardened `.github/workflows/release.yml` so Linux and Windows CLI archives still
  upload cleanly even if another platform matrix runner fails to acquire.

## [1.1.0] — 2026-11-30

Full **Kern** rebrand, Antigravity CLI support, Settings overhaul, interactive guided
onboarding tour, built-in internal MCP server bundling REA + UI skills, clearer
direct UI terminology, and multi-OS CLI + desktop releases.

### Added

- Built-in internal MCP (`kern mcp-server`, `/api/mcp/builtin`, and native
  `kern_skills_list` / `kern_skill_load` / `kern_skills_search` tools) bundling REA
  (`reverse-engineer-anything`) and 36 third-party MIT/Apache-2.0 UI engineering skills.
- Native **Antigravity CLI (`agy acp`)** provider integration via stdio JSON-RPC.
- Interactive first-launch welcome and spotlight guided tour (`WelcomeModal`,
  `TourOverlay`) with **Help & Getting Started → Replay guided tour** in Settings.
- Built-in pure-Rust **App & Binary Inspector** powered by `kern-re` and
  `craft-anything-*` (static disassembly/pseudo-C, Electron/ASAR recovery, archive/DB
  inspection, clean-room web study, and proof-gated evidence ledger).

### Changed

- Renamed project, workspace crates (`crates/kern-*`), binary (`kern`), desktop app
  identifier (`ai.kern.desktop`), and remote repositories to **Kern** (`Simouw/Kern`
  & `simolorotor/Kern`), with fallback support for `rcode.json` / `RCODE_*` variables.
- Replaced opaque UI labels and removed third-party Craft/REA brand references inside the
  UI in favor of self-explanatory surface names (**Live Preview**, **App & Binary
  Inspector**, **Activity & Approvals**, **Quick Notes**, **Sandbox Tasks**,
  **Code Diagnostics**), while preserving full attributions in documentation and notices.

### Previous Unreleased Improvements (now included in 1.1.0)

### Changed

- Removed 24 unused direct dependency declarations (including `schemars`,
  `hmac`, `http`, `similar`, and `chrono`/`rand`/`subtle` in the CLI) and disabled
  unused `axum` and `tower-http` features. The resolved package graph shrank from
  994 to 992 unique packages; its build surface shrank more because unused
  features and duplicate direct edges were removed.
- Removed the stale `xattr` patch and the vendored `third_party/xattr` crate; the
  dependency is no longer in the graph.
- Development builds now keep line tables for first-party code and drop dependency
  debuginfo, reducing target size and link time.
- CI uses Rust 1.97, matching the workspace MSRV, instead of the incompatible 1.88
  image.
- The initial UI bundle is about 58% smaller: terminal/xterm, Git, Settings, Studio
  and the RE Workbench are lazy-loaded.
- Inbox rendering batches state, project and queue reads; message timelines group
  parts in one pass.
- Background polling pauses while the window is hidden and SSE reconnects use
  bounded exponential backoff.
- Status glyph animation stops when off screen, hidden or reduced-motion.
- The desktop opens as soon as the embedded server accepts connections instead of
  sleeping a fixed 120 ms.
- The Studio preview inspector is bilingual and follows the application language.
- The language switch is functional again and covers the shell, composer, inbox,
  settings, model picker, Studio, RE Workbench and shared UI.
- Documentation is English, accurate to the Tauri v2 shell, and consolidated;
  superseded French design/prompt archives were removed.
- `tauri.conf.json`, the UI package and the lockfile now report 1.0.1.

### Fixed

- The 1.0.1 notes below no longer claim a GPUI desktop that is not in the tree.

## [1.0.1] — 2026-11-28

Kern 1.0.1 is the Tauri v2 desktop release with the RE Workbench.

### Added

- Kern AI reverse engineering: the `rcode-re` engine, the pure-Rust
  `craft-anything-*` crates, the `re` agent, RE REST routes and the RE Workbench.
- Native/web/archive/database/capture inspection, pseudo-C, xrefs, source maps,
  clean-room web study, evidence and unknowns ledgers, and optional host engines.

### Changed

- The desktop is a Tauri v2 shell around the embedded server.
- The UI is bilingual (English and French) across the shell and shared surfaces.
- Desktop bundles are produced by the Tauri release workflow; signing and
  notarization still require platform secrets.

## [1.0.0] — 2026-11-27

Kern 1.0. All four plugin runtime levels are implemented.

### Added

- T2 QuickJS runtime with a global `handle(inputJson)` contract.
- 64 MiB memory cap, 512 KiB stack cap and a 5-second wall-clock interrupt.
- No filesystem, network, process or environment APIs in T2.
- T2 tool registration as `plugin__<id>__<tool>`.
- QuickJS integration test.
- T0 native, T1 WASM, T2 QuickJS and T3 Node are all selectable through the
  manifest `runtime` field.

### Runtime matrix

| Level | Isolation | I/O |
|---|---|---|
| T0 native | separate process | native process access |
| T1 WASM | hard sandbox | none without host functions |
| T2 QuickJS | embedded JS, capped | none |
| T3 Node | separate process | Node process access |

### Known limitations

- T1 host functions for declared capabilities are not exposed; T1 tools are pure
  compute.
- T0/T3 are process-isolated but not OS-sandboxed.
- Code signing, notarization and auto-update still require external secrets.
- GitLab CI remains blocked by identity verification; GitHub Actions is green.

## [0.13.0] — 2026-11-27

T0 native plugin runtime release. T0 plugins run as native executables behind the
same process-isolated JSON-RPC contract as T3.

### Added

- T0 native executable runtime using the line-delimited JSON-RPC bridge.
- T0 entrypoint and tool registration as `plugin__<id>__<tool>`.
- Triage now requires an entrypoint for T0 and T3.
- Shell-script native plugin integration test.

### Security notes

- T0 is a separate native process, not a dynamically loaded library. This avoids
  unsafe in-process ABIs.
- The child environment is cleared (PATH + RCODE_PLUGIN only), cwd is the
  workspace, and requests are timeout-bounded.
- A malicious native plugin is still a native process with OS access; T0 is not a
  hard sandbox. T1 WASM remains the hard-sandbox path.

### Known limitations

- T2 QuickJS remains.
- T0 host API capabilities are not exposed yet; tools use the JSON-RPC contract.
- v1.0 remains gated on T2.

## [0.12.0] — 2026-11-27

T1 WASM plugin runtime release. WASM plugins are pure sandboxed modules with no
WASI imports.

### Added

- `wasmtime` 51 embedding with cranelift and fuel metering.
- T1 ABI: exported `memory`, `alloc(len) -> ptr`, `handle(ptr, len) -> i64`.
- 50 million fuel units per tool call.
- No WASI imports: no filesystem, network, environment or clock access.
- T1 tool registration as `plugin__<id>__<tool>`.
- WAT integration test proving a real module executes.
- Rust toolchain floor raised to 1.97 for wasmtime.

### Security notes

- T1 is the hard-sandbox path: capabilities are not needed for OS access because
  the guest has no host imports.
- A plugin that needs files/network must be T3 for now or wait for explicit T1
  host functions.

### Known limitations

- T0 native and T2 QuickJS remain.
- T1 host functions for declared capabilities are not exposed yet; T1 tools are
  pure compute.
- v1.0 remains gated on T0 and T2.

## [0.11.1] — 2026-11-26

### Fixed

- Synchronized `ui/package-lock.json` with the xterm dependency range so
  `npm ci` works in CI and in the installer workflow.

## [0.11.0] — 2026-11-26

T3 Node plugin bridge release. This is the first of four plugin runtime levels;
v1.0 waits for T0/T1/T2 as agreed.

### Added

- T3 Node bridge: one child process per plugin, newline-delimited JSON-RPC over
  stdin/stdout.
- Manifest fields: `entrypoint`, `tools` and `hooks`.
- Config `plugins[].manifest` and per-plugin `config`.
- Host `initialize`, `tool`, `hook` and `shutdown` methods.
- Plugin-declared tools registered as `plugin__<id>__<tool>`.
- Capability list passed to the plugin at initialization.
- Cleared child environment (only PATH and RCODE_PLUGIN), workspace cwd,
  stderr logging, 30-second request timeout and kill-on-drop.
- `experimental.t3=true` + portability sheet + `bridgeOptIn` gate.
- `GET /api/plugin` sanitized plugin list.
- Settings → Plugins list.
- Node plugin integration test.

### Security notes

- T3 is process-isolated, not OS-sandboxed. A Node plugin can still access what
  Node itself can access; capabilities are declared and passed to the plugin, but
  direct Node fs/net calls are not intercepted by the host.
- Secrets are not inherited; the child environment is cleared.
- A future T1 WASM runtime is the path to hard capability sandboxing.

### Known limitations

- Only T3 is implemented. T0 native, T1 WASM and T2 QuickJS remain.
- No plugin install/update UI; plugins are configured in `rcode.json`.
- No hook dispatch outside declared tool calls yet.
- v1.0 remains gated on all four runtimes.

## [0.10.0] — 2026-11-26

Distribution release. Tagged builds now produce native desktop installers on all
three platforms.

### Added

- Tauri bundling enabled with AppImage/deb, app/dmg and msi/nsis targets.
- Full Kern icon set: PNG, ICO and ICNS.
- GitHub `release` workflow triggered by `v*` tags.
- Installers are uploaded to the matching GitHub Release.
- Local `scripts/release.sh` remains the Linux headless archive build.

### Changed

- Desktop bundle metadata: category, short and long descriptions.

### Known limitations

- Code signing and notarization require repository secrets and are not configured.
- Auto-update is not configured because it requires a signing key and an update
  endpoint; installers are currently manual downloads.
- Plugin runtime (T0/T1/T2/T3) is still pending.
- GitLab CI remains blocked by identity verification; GitHub Actions is green.

## [0.9.0] — 2026-11-26

Language-server release. Kern can start a language server for a session workspace,
collect diagnostics and expose hover/definition/references queries.

### Added

- `rcode-lsp` crate: stdio LSP client with Content-Length framing.
- Initialize/initialized, didOpen, diagnostics, hover, definition and references.
- Per-session LSP manager with workspace language detection.
- Built-in commands:
  - Rust: `rust-analyzer`;
  - TypeScript/JavaScript: `typescript-language-server --stdio`;
  - Python: `pyright-langserver --stdio`.
- `RCODE_LSP_RUST`, `RCODE_LSP_TYPESCRIPT`, `RCODE_LSP_PYTHON` command overrides.
- LSP APIs: start, stop, diagnostics, hover, definition, references.
- Problems window with severity, message, file, line/column and source.
- Header Problems button.
- Mock language-server integration test.
- LSP process stopped when its session is deleted.

### Changed

- Diagnostics are polled while the Problems window is open.

### Known limitations

- No completion, rename, code actions or formatters yet.
- The Problems list is read-only; jumping to a file location is not implemented.
- No plugin runtime yet.
- GitLab CI jobs remain blocked; GitHub Actions is green.

## [0.8.0] — 2026-11-25

Terminal release. Each session can open an interactive PTY in its real workspace.

### Added

- WebSocket terminal at `/api/session/{id}/terminal`.
- Portable PTY backend with shell, `TERM=xterm-256color`, workspace cwd.
- Binary output frames and JSON input/resize/kill frames.
- PTY resize and process kill on socket close.
- Full-screen xterm.js terminal window with scrollback, fit-to-window and
  JetBrains Mono.
- “Terminal” action in the chat More menu and `Ctrl/Cmd+Shift+T`.
- Read-only sessions are refused.
- PTY command test.
- xterm code-split into its own bundle chunk.

### Changed

- Query-string authentication is also accepted for terminal WebSockets, because
  browsers cannot set an Authorization header on `WebSocket`.
- Security docs updated for the second query-token route.

### Known limitations

- One terminal per WebSocket; reconnecting starts a fresh shell.
- No server-side scrollback replay after reconnect; xterm keeps client scrollback
  while the window is open.
- No LSP or plugin runtime yet.
- GitLab CI jobs remain blocked; GitHub Actions is green.

## [0.7.0] — 2026-11-25

Subagents release. The primary agent can delegate a focused task to a child
session and receive the child's final answer as a tool result.

### Added

- `task` tool with `prompt` and optional `agent` fields.
- Child sessions with `parentId`, persisted title and full event/timeline history.
- Child runs use the parent's approval policy and model/agent selection.
- Maximum subagent depth of 2 and a 12-step child budget.
- Cancellation propagation: cancelling the parent cancels the child.
- Child run tracking in the live-run map, preventing concurrent runs in the same
  child session.
- Sidebar “sub” badge and header “subagent” marker.
- Unit test for delegation/depth and API test for full parent → child → parent flow.

### Known limitations

- Child approval prompts live on the child session; the parent UI links to it but
  does not inline the approval.
- No token budget is enforced beyond the 12-step limit.
- No LSP, terminal or plugin runtime yet.
- GitLab CI jobs remain blocked by account identity verification; GitHub Actions
  is green.

## [0.6.1] — 2026-11-25

### Fixed

- GitHub Actions Windows build now has the required Tauri `icon.ico` and
  `icon.png`.
- The Git API test configures a repository-local identity, so commit tests pass
  on clean CI runners.
- The checkpoint test waits for the model run to finish before reverting, removing
  a race on fast CI machines.
- Added the Kern desktop icon assets.

## [0.6.0] — 2026-11-25

Remote MCP OAuth release. OAuth-protected MCP servers can now be connected from
Settings without copying tokens into config files.

### Added

- OAuth 2.0 discovery from protected-resource metadata.
- Authorization-server metadata discovery with OpenID fallback.
- Dynamic client registration.
- PKCE authorization-code flow with a one-shot loopback callback.
- Token exchange, refresh and expiry handling.
- OAuth tokens stored in the existing encrypted credential vault/keyring.
- Per-server MCP token provider with forced refresh after a 401.
- MCP Settings section: server list, status, Connect/Disconnect.
- `get_config` now redacts MCP headers as well as provider headers.
- Mock OAuth server test for discovery, registration, exchange and refresh.

### Changed

- `register_tools` keeps its old signature; `register_tools_with_auth` is used
  by the CLI and desktop app.
- Remote MCP authorization failures retry once with a refreshed token.

### Known limitations

- Servers that do not expose dynamic client registration still need a manually
  registered client; that configuration surface is not exposed yet.
- The OAuth flow opens a browser; headless CLI authorization is not exposed.
- No subagents, LSP, terminal or plugin runtime yet.
- GitLab CI jobs remain blocked by account identity verification.

## [0.5.1] — 2026-11-25

### Fixed

- Studio missions are reachable on mobile from the Chats header.
- The mission list and detail panes now stack vertically on narrow screens; the
  previous CSS hid the list entirely.

## [0.5.0] — 2026-11-25

Studio missions release. Missions are isolated project copies with an agent
session, a review diff and a confirmed merge.

### Added

- Mission create/list/get/run/diff/merge/archive/delete APIs.
- Isolated workspace copy per mission under the R-Code workspace cache.
- Mission session using the current model and agent, with a prompt.
- Status lifecycle: `ready`, `running`, `review`, `merged`, `archived`.
- Diff with added/modified/deleted files and byte sizes.
- Confirmed merge with a `.rcode-backup/mission-<id>` backup.
- Studio Missions window: list, create, run, diff, merge, archive, delete and
  open the mission chat.
- Mission entry in the chat More menu.
- API test covering isolation, diff, merge and cleanup; another covering a
  mission run in its isolated workspace.

### Changed

- `AppState` carries a configurable mission root, overridable in tests.
- Mission storage exposes get/update/delete.

### Known limitations

- No MCP OAuth, subagents, LSP, terminal or plugin runtime.
- GitLab CI jobs remain blocked by account identity verification.

## [0.4.1] — 2026-11-25

### Fixed

- Revert and diff no longer fail when a run creates a file larger than the
  checkpoint per-file limit. Limits apply while capturing; the deletion pass
  scans the current workspace without them, so newly-created large files are
  removed correctly.
- Added a regression test with a 3 MiB file created after a checkpoint.

## [0.4.0] — 2026-11-25

Workspace safety release. Every run now gets a content-addressed checkpoint and
files can be reviewed and reverted from the chat.

### Added

- Automatic workspace checkpoint before every agent run.
- Content-addressed blobs + JSON manifest for exact file restoration.
- `POST /api/session/{id}/snapshot/diff` to preview added, modified and deleted files.
- `POST /api/session/{id}/revert` to restore files from a checkpoint.
- “Revert files to this checkpoint” action on user turns, with a confirmation
  dialog listing the affected files.
- New files created after the checkpoint are removed on revert.
- Excluded build/cache directories (`.git`, `node_modules`, `target`, `vendor`,
  `dist`, `build`, `out`, caches, virtualenvs, `__pycache__`).
- Safety caps: 20,000 files, 2 MiB per file, 256 MiB total; oversized workspaces
  continue without a checkpoint instead of producing a partial snapshot.

### Changed

- `persist_prompt` now returns the persisted message so the checkpoint can be
  attached to the exact user turn.
- Restores file permissions on Unix.

### Known limitations

- Checkpoints are skipped for workspaces above the safety caps; no partial revert
  is offered in that case.
- Build/cache directories are excluded from checkpoints by design.
- No MCP OAuth, subagents, LSP, terminal, plugin runtime or Studio missions.
- GitLab CI jobs remain blocked by account identity verification.

## [0.3.0] — 2026-11-25

Conversation control release. Every item in this lot is complete and covered by
backend tests.

### Added

- Edit a user message: updates the stored text, removes every message after it,
  and re-runs the turn without duplicating the user message.
- Branch from a specific message: forks the session up to that message sequence.
- Server-side retry: re-runs the selected user message without creating a new one.
- Composer edit mode with a visible "Editing message" banner and cancel action.
- Hover actions on user messages: Edit and Branch from here.
- Retry button on failed turns now uses the server retry route.

### Changed

- `start_run` can now start a run against an already-persisted user message.
- Storage exposes message truncation and text-part replacement primitives.

### Known limitations

- No file snapshot/revert yet.
- No MCP OAuth, subagents, LSP, terminal, plugin runtime or Studio missions.
- GitLab CI jobs remain blocked by account identity verification.

## [0.2.0] — 2026-11-25

Second local developer preview. Adds the notification, search, queue, image and
Git worktree workflows that were deferred from 0.1.0.

### Added

- Native desktop notifications with an opt-in toggle in the notification panel.
- Queue editing (PATCH) and reordering (move) APIs, plus edit/up/down controls
  in the composer queue chips.
- SQLite FTS5 index over message text and session titles, `/api/search`, and
  server-backed Spotlight results with highlighted snippets.
- Image attachments: up to 4 MB per image and 8 MB total, persisted as `file`
  parts and encoded natively for OpenAI Chat Completions and Anthropic Messages.
- Text attachments remain capped at 96 KB per file / 256 KB total.
- Git worktrees: list, create (with a new branch) and remove, exposed in the
  Branches tab.
- Session branching: fork a chat and its history into a new session.
- Retry failed turns from the error row.

### Changed

- The model catalog caps each provider at eight rows with an expand action.
- The notification panel defaults to "All" and offers a desktop-alert toggle.

### Known limitations

- No message text editing, revert/snapshot or per-message branch yet.
- No MCP OAuth, subagents, LSP, terminal, plugin runtime or Studio missions.
- No image attachment for models without vision support; the provider receives
  the image block and may reject it.
- No signed installer or auto-updater; build from source or use the Tauri shell.
- GitLab CI jobs are blocked until the account completes identity verification.

## [0.1.0] — 2026-11-24

First official local developer preview. Kern is the user-facing interface; the
binary remains `rcode`.

### Added

- Rust engine with SQLite event storage, projects, sessions, messages, parts,
  queues, event replay and an event-sourced state/inbox model.
- Agent loop with streaming output, tool calls, approvals, cancellation,
  compaction, retries and configurable agent profiles.
- OpenAI Chat Completions and Anthropic Messages providers, OpenCode Go routing,
  custom providers and a remote model catalog with an embedded fallback.
- Tools: read, write, edit, patch, glob, grep, list, todo, shell, webfetch.
- Path confinement, sensitive-file protection, SSRF guard, permission engine and
  deny-by-default mutation policies.
- OpenCode Console device flow, API-key login, OS keyring or encrypted vault,
  usage meters and organization selection.
- MCP stdio and remote streamable HTTP clients, with tools exposed to the agent.
- Git workspace: status, history, branches, stage/unstage, discard, commit, AI
  commit message, fetch/pull/push, checkout, merge, rebase, stash, tags, abort and
  conflict resolution.
- GitHub pull requests, issues and releases through `gh` or a personal token.
- Studio: live project preview, inspector selections, annotations, attachments
  consumed by chat, Recrafter inventory and a per-preview token.
- Kern UI: dark-only shell, model-logo status avatars, Date/Project sorting,
  chat tabs, timeline, tool groups, queue, inline approvals, notifications,
  Spotlight, model picker with favorites and provider catalog, Settings, Git,
  Studio, mobile tab bar and onboarding.
- Tauri desktop shell with one embedded server and no Node runtime.
- CLI: `serve`, `run`, `models`, `auth`, `migrate`, `doctor`, `usage`, `mcp`.
- 101 Rust tests across 32 suites, including API, provider streaming, permissions,
  security, Git, Studio, MCP and storage.
- CI gates: `cargo fmt`, `cargo clippy -D warnings`, Rust tests, TypeScript
  typecheck and production UI build.

### Changed

- The product UI and desktop title are now **Kern**. The Rust binary, crates and
  local data paths remain `rcode`/`R-Code` for compatibility.
- The query-string session token is accepted only by `/api/event`; all other API
  routes require an Authorization header or the session cookie.
- Sensitive-file protection now covers `.env.*`, `.npmrc`, `.pypirc`, `.netrc`,
  `.git-credentials`, credential files and common private-key extensions.
- Attach-text-file support in the composer; the dead image-attachment button was
  removed for this release.
- The full model catalog is capped and expandable per provider to avoid rendering
  thousands of rows at once.
- GPUI desktop code, assets and migration documentation were removed.

### Known limitations

- No signed installer or auto-updater yet. Build from source or run the Tauri shell.
- No committed browser E2E suite; UI checks are typecheck, production build and
  manual Playwright smoke passes.
- File attachments are text-only (96 KB per file, 256 KB total).
- No message edit/retry/branch, revert/snapshot, subagents, LSP, terminal,
  worktrees, plugin runtime, server-side search or Studio missions.
- MCP OAuth is not implemented; remote MCP works with static headers.
- Console workspace configuration is fetched but not applied to the runtime.
- Mid-stream provider retries are not attempted; compaction is deterministic.
- One live provider run is not exercised in CI because it needs user credentials.
