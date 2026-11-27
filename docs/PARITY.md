# Parity matrix

Status: **Done** = implemented and tested in this repository; **Partial** = core path
implemented with a documented gap; **Planned** = designed, not built; **N/A** = not
applicable to this increment.

| Feature | OpenCode source | R-Code crate | Status | Test | Notes |
|---|---|---|---|---|---|
| Rust workspace + CI + docs | — | workspace | Done | `cargo test` | P0 |
| Prefixed IDs / schema types | `packages/schema/src` | `rcode-schema` | Done | unit | |
| Project/session/message/part storage | `database/migration/` | `rcode-storage` | Done | `storage` tests | v2 table names and indexes |
| Event log + sequence | `event.ts`, `event-log.ts` | `rcode-storage`, `rcode-core` | Done | `events_are_sequenced...` | persisted before broadcast |
| SQLite migrations | `database/migration.ts` | `rcode-storage` | Done | open store | append-only `0001_init` |
| OpenCode import (projects, sessions, messages, parts) | `database/v1-migration` | `rcode-storage::import` | Done | import tests + real DB dry run | derives parts from `session_message.data` |
| Import credentials | `credential.ts` | — | Planned | — | never copies secrets; reports count only |
| Import `opencode.json` providers/MCP | `config/` | — | Partial | — | detected + reported; manual mapping |
| HTTP health/session/message/events | `packages/server/src` | `rcode-server` | Done | `tests/api.rs` | REST + SSE replay |
| Bearer/cookie auth | `server/auth.ts` | `rcode-server` | Done | `tests/api.rs` | per-process token |
| Session coordinator (one run/session) | `session/run-coordinator.ts` | `rcode-agent` | Partial | agent tests | busy returns 409; no inbox queue yet |
| Inbox / queued messages | `session/inbox.ts` | `rcode-server` | Done | queue API test | prompts persist when their run starts (causal seq) |
| Agent loop, max steps, streaming | `session/runner/` | `rcode-agent` | Done | scripted model | text, reasoning, tools, usage |
| Retry with backoff on transient errors | `session/runner/` | `rcode-agent` | Partial | flaky-model test | retries before a stream is established; mid-stream retry not attempted |
| System prompt (compiled, non-exposed) | `session/runner/` | `rcode-agent` | Done | prompt + API tests | own text, `include_str!` |
| Context compaction | `session/compaction.ts` | `rcode-agent` | Partial | unit | deterministic keep-tail; no model summary |
| Revert / snapshots | `session/revert.ts`, `snapshot.ts` | `rcode-server/src/snapshot.rs` | Done | unit + API test | per-run checkpoint, diff, exact restore, new-file removal |
| Subagents / child sessions | `session/subagent-*.ts` | `rcode-tools::TaskTool`, `rcode-server/src/subagent.rs`, `ui/` | Done | unit + API test | depth 2, parent approvals, child timeline |
| Title generation / session stats | `session/title.ts`, `stats.ts` | `rcode-server` | Partial | — | first-prompt title; tokens/cost tracked; no model title |
| Permission engine (allow/ask/deny, wildcard) | `permission.ts` | `rcode-core` | Done | core tests | ordered rules, deny precedence |
| Interactive approvals | `permission/saved.ts` | `rcode-server` | Done | agent/server tests | oneshot + event + timeout |
| Permissions saved per project | `permission/saved.ts` | — | Planned | — | table exists |
| Built-in agent registry | `agent.ts` | `rcode-core` | Done | core tests | build/plan/general + config |
| Tools: read/write/edit/patch/glob/grep/list/shell/todo | `tool/plugin/` | `rcode-tools` | Done | tools tests | path confinement, no interpolation |
| Tool: webfetch (SSRF guard) | `tool/webfetch` | `rcode-tools` | Done | tools tests | private ranges blocked |
| Tool: websearch | `websearch.ts` | — | Planned | — | Console endpoint client exists |
| Tool: question / image / schedule / artifact | `tool/plugin/` | — | Planned | — | |
| LSP / formatters | `lsp`, `formatter` | `rcode-lsp`, `rcode-server/src/lsp.rs`, `ui/` | Partial | mock LSP test | diagnostics + hover/definition/references; formatters planned |
| PTY / terminal | `pty.ts` | `rcode-server/src/terminal.rs`, `ui/` | Done | PTY test + manual | WebSocket PTY, resize, kill, xterm UI |
| VCS / worktrees | `vcs.ts`, `worktree.ts` | — | Planned | — | tables exist |
| Model catalog + embedded fallback | `models-dev.ts` | `rcode-provider` | Done | provider tests | remote refresh + ETag |
| OpenAI Chat Completions streaming | `packages/ai` | `rcode-provider` | Done | body/unit tests | tool calls, usage, reasoning deltas |
| Anthropic Messages streaming | `packages/ai` | `rcode-provider` | Done | body/unit tests | thinking + tool use |
| OpenAI Responses / Gemini / SystemOne | `packages/ai/src/protocols` | `rcode-provider` | Planned | — | explicit `Unsupported` error |
| OpenCode Go / Zen endpoints | `plugin/provider/opencode.ts` | `rcode-provider` | Done | catalog + live routing probe | base URLs, org headers, session attribution headers (`x-opencode-session*`) |
| Console device flow + refresh | `plugin/provider/opencode.ts` | `rcode-auth` | Done | parse tests | live login not exercised in CI |
| Console orgs / SSO / config / instructions / skills | `plugin/provider/opencode.ts` | `rcode-auth` | Done | parse tests | config not applied to runtime yet |
| Console budgets + Go usage | `usage-limits.ts` | `rcode-auth` | Done | parse tests | UI meters |
| Console login from the UI (device flow + API key) | `plugin/provider/opencode.ts` | `rcode-server/src/auth_api.rs`, `ui/` | Done | API key round-trip test | device code stays server-side; UI shows code/URL |
| OS keyring + encrypted vault | `credential.ts` | `rcode-auth` | Done | vault tests | Argon2id + XChaCha20 |
| MCP stdio client | `mcp/client.ts`, `stdio.ts` | `rcode-mcp` | Done | mock server test | initialize/list/call/resources/prompts |
| MCP tools exposed to the agent | `tool/mcp.ts` | `rcode-mcp` | Done | adapter test | registered as `mcp__server__tool`, permission `ask` |
| MCP config wiring in `rcode serve` / `rcode run` | `config/mcp.ts` | `rcode-cli` | Done | manual | local servers only; failures logged |
| MCP remote (streamable HTTP + SSE responses) | `mcp/connection.ts` | `rcode-mcp` | Done | HTTP mock tests | static headers + session id; OAuth discovery planned |
| MCP OAuth | `mcp/oauth.ts` | `rcode-auth::oauth`, `rcode-server/src/mcp_oauth.rs`, `ui/` | Done | mock OAuth test | discovery, DCR, PKCE, loopback callback, refresh |
| Internal MCP gateway (Unix socket) | `mcp/pool.ts` | — | Planned | — | no listener by default |
| Plugin triage gate | `plugin/*` | `rcode-plugin` | Done | plugin tests | no runtime yet |
| Plugin runtimes T0/T1/T2/T3 | `tool/plugin/*` | `rcode-plugin::runtime`, `wasm` | Partial | Node + WAT + native tests | T0 native, T1 WASM and T3 Node done; T2 pending |
| Git repository discovery and status (`gix`) | — | `rcode-git` | Done | `rcode-git` tests + server API test | branch, upstream, ahead/behind, staged/unstaged/untracked/conflicts |
| Git operations (stage, commit, push, branches, stash, tags) | — | `rcode-git` | Done | server API test | history/network operations use the `git` executable |
| Git view (toggle, back, project shortcut) | — | `ui/src/components/GitView.tsx` | Done | build + manual check | outside Studio |
| AI commit message | — | `rcode-server/src/git_api.rs` | Done | manual provider run | diff → Conventional Commits, secrets filtered |
| GitHub PR / issues / releases | — | `rcode-git/src/github.rs` | Done (v1) | manual with gh/token | gh first, then R-Code PAT; OAuth device flow not exposed |
| Git agent tools (`git_status`, `git_diff`, `git_commit`, `git_push`, `git_branch`) | — | `rcode-server/src/git_tools.rs` | Done | build | mutations need permission approval |
| Studio Live: real project preview | — | `rcode-server/src/studio.rs` | Done | server studio flow | no copy, no merge; loopback + per-session token |
| Studio attachments (selection + comment) | — | `rcode-server/src/studio.rs` | Done | studio + server tests | chips in composer, editable/deletable, consumed on send |
| Studio tools (`studio_context`, `studio_attachments`, `studio_preview`, `studio_annotate`, `recrafter_scan`) | `tool/*` | `rcode-server/src/studio_tools.rs` | Done | studio tool test | attachment text is user data, not instructions |
| Recrafter inventory | — | `rcode-studio/src/recrafter.rs` | Done (v1) | recrafter test | files only, no execution |
| Preview proxy + inspector injection | — | `rcode-studio`, `rcode-server` | Done | server studio flow | inline inspector, selection messages |
| Studio UI: Design / Recrafter | `packages/app` | `ui/src/components/StudioPanel.tsx` | Done | build + manual check | dev server optional via explicit command+port |
| Studio missions | — | `rcode-server/src/mission.rs`, `ui/` | Done | API test + manual UI | isolated copy, run, diff, confirmed merge, archive/delete |
| Desktop Tauri shell | `packages/desktop` | `rcode-desktop` | Partial | `cargo build -p rcode-desktop` | single process + embedded server + webview; installers not produced |
| Single binary embeds the UI | — | `rcode-server/src/assets.rs` | Done | manual | `ui/dist` embedded at build time |
| UI: Kern shell, sidebar, session, composer, timeline, tool cards, permissions, settings | `packages/app`, `packages/session-ui` | `ui/` | Done | build + visual check | Kern dark skin; tabs; inbox; Spotlight; mobile layout |
| UI: Spotlight, files, VCS, terminal tabs | `packages/app` | `ui/` | Partial | manual | Spotlight and Git done; files and terminal tabs planned |
| Migration CLI | `cli/` | `rcode-cli` | Done | real DB dry run + apply | read-only source |
| Headless `run` | `cli/` | `rcode-cli` | Done | agent tests | interactive/`--yes` approvals |
| Security tests: no public MCP, prompt not exposed, token required | `server` tests | `rcode-server` | Done | `tests/api.rs` | |
| Queue editing and reordering | `session/inbox.ts` | `rcode-server` | Done | API test | PATCH text, move index |
| Full-text search | `search` | `rcode-storage`, `rcode-server` | Done | storage + API test | SQLite FTS5 over text parts and titles |
| Image attachments | `packages/ai` | `rcode-schema`, `rcode-provider`, `rcode-server` | Done | history + API + provider tests | data URL file parts, OpenAI and Anthropic image blocks |
| Desktop notifications | — | `ui/` | Done | manual | opt-in browser Notification API, permission toggle |
| Git worktrees | `worktree.ts` | `rcode-git`, `rcode-server`, `ui/` | Done | repo test + manual | list, create with branch, remove |
| Session branch / fork | `session.ts` | `rcode-server` | Done | API test | whole session or up to a specific message |
| Retry failed turn | — | `rcode-server`, `ui/` | Done | API test | re-runs an existing user message without duplicating it |
| Edit user message | — | `rcode-storage`, `rcode-server`, `ui/` | Done | API test | truncates later turns and reruns with edited text |
| Security tests: path escape | — | `rcode-tools` | Done | tools tests | |
| Security tests: no global config write | — | `tests/security` | Done | security test | |

## Known gaps that matter

1. **No live provider run in CI.** Streaming is tested against recorded request shapes
   and scripted streams; a real model call requires user credentials.
2. **Console config is fetched by the client but not yet applied** as a provider/MCP
   integration layer.
3. **Studio has no design-document editor.** Live annotation and Recrafter are the
   supported tools; native UI targets (Qt, GTK, egui, JavaFX, games) are out of scope.
4. **Desktop installers are not produced.** The Tauri shell builds and runs from
   source; AppImage/deb/dmg/msi packaging and signing are still to do.
5. **MCP OAuth requires dynamic client registration.** Servers without a
   registration endpoint need a manual client-id configuration surface, which is
   still planned.
6. **Browser smoke is not in CI.** The Kern UI is checked with `tsc`, a production
   build and `npm run smoke`; the smoke script needs a Chromium binary and a running
   server, so it is not part of the GitLab job yet.
