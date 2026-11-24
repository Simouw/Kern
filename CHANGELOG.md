# Changelog

All notable changes to Kern are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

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
- 100 Rust tests across 32 suites, including API, provider streaming, permissions,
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
