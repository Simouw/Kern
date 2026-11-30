# Architecture

Kern is a local-first coding agent. A single Rust process owns the engine, the
SQLite database and the HTTP/SSE server. The desktop application is a Tauri v2
window pointed at that server; the browser client uses the same interface. The
only non-Rust runtime code is the SolidJS UI, built at compile time and embedded in
the server binary.

## Process model

- **Headless:** `kern serve` runs the axum server and serves the embedded UI.
- **Desktop:** `kern-desktop` starts the same server on a random loopback port,
  injects a per-process token, then opens a Tauri webview at
  `http://127.0.0.1:<port>/?token=…`.
- **One engine per process.** There is no Electron, Bun, Node or `opencode`
  subprocess on the critical path. Optional T3 plugins may run in a separate,
  explicitly enabled process; nothing else leaves the Rust process.
- **No remote surface by default.** The listener binds loopback unless
  `--allow-remote` is passed. Every `/api/*` route requires the per-process token.

## Crate graph

```
kern-schema ── types, events, config, permissions
   ▲
kern-storage ── SQLite, migrations, blobs, OpenCode import
   ▲
kern-core ── paths, config, event bus, agents, permission engine
   ▲
kern-provider ── catalog + OpenAI/Anthropic streaming adapters
kern-tools ── built-in tools and workspace confinement
kern-mcp ── MCP client, OAuth, tool adapter
kern-plugin ── triage + T0/T1/T2/T3 runtimes
kern-studio ── preview proxy, inspector, Recrafter
kern-re ── RE engine (uses the craft-anything-* crates)
kern-git ── gix status, git operations, GitHub
kern-lsp ── language-server client
kern-agent ── run loop, prompt, history, compaction
kern-server ── axum REST/SSE, auth, embedded assets
kern-cli ── `kern` binary
kern-desktop ── Tauri shell
```

Dependencies point downward; the server composes the engine and exposes it. The
UI never owns agent logic, credentials or the system prompt.

## Run lifecycle

1. `POST /api/session/{id}/message` validates the prompt and resolves the model
   and agent.
2. If the session is idle, `start_run` registers a cancellation token and spawns a
   run. If it is busy, the prompt is persisted in the inbox and queued.
3. `kern-agent` builds the context, appends the user message, calls the provider
   stream and executes tool calls through the permission engine.
4. Every durable change is appended to the event log inside a transaction before
   it is broadcast. SSE clients replay from a cursor and then follow the live
   broadcast channel.
5. On completion the session state is updated (`done`, `failed`, `needs_approval`,
   etc.) and the next queued prompt starts.

Only one run is active per session. Queue entries are persisted when their run
starts so message sequence numbers remain causally ordered.

## Storage

SQLite is accessed through a single `rusqlite::Connection` behind a mutex. The
schema uses WAL, foreign keys and a five-second busy timeout. Keys tables:

- `project`, `project_directory`, `session_v2`, `session_message`, `session_part`;
- `session_state`, `session_inbox`;
- `event` (monotonic per-aggregate sequence);
- `credential` metadata only (secrets live in the keyring/vault);
- `studio_mission`, `sticky_note`, `blob`, `kv`;
- FTS5 indexes for message text and titles.

Large list endpoints batch their reads: the inbox loads states, projects and queue
counts in constant queries, and timelines group parts by message before
serialization. Storage calls are local and short; network and process work is
spawned with `tokio::task::spawn_blocking`.

## Security boundaries

- Path resolution goes through `kern-core::PermissionEngine`; symlinks outside the
  workspace, traversal and sensitive files are refused.
- `webfetch` rejects loopback, private and link-local addresses.
- The process token is compared in constant time and accepted from the
  `Authorization` header, `x-kern-token`, a `SameSite=Strict` cookie, or the query
  string only for the SSE/terminal routes.
- Studio preview servers bind loopback, require a separate per-session token, and
  inject a data-only inspector script.
- No endpoint returns the compiled system prompt. No public MCP listener exists.

## Interface

The UI is SolidJS with Vite. `KernApp` chooses the mobile or desktop shell;
`HulyShell` owns the desktop rail, navigator, chat, dock and overlays. State lives
in signals in `ui/src/kern/store.ts`; network access is centralized in
`ui/src/api.ts`.

Startup is intentionally small:

- terminal/xterm, Git, Settings, Studio and the RE Workbench are lazy-loaded;
- the initial bundle contains the shell and the chat surface only;
- asset files are embedded in the server binary at build time.

The interface supports English and French. The active language is a signal backed
by `localStorage`; `t()` reads that signal so every translated surface re-renders
when it changes. The Studio inspector receives the language through the preview
URL and renders its own labels in the same language.

## Events and reconnection

`EventBus` appends to SQLite, then sends on a `tokio::sync::broadcast` channel of
1024 entries. SSE handlers replay up to 1000 durable events after the client
cursor, then forward live events. A lagged client receives a warning and is
expected to reconnect with its cursor. The UI reconnects with exponential backoff
capped at 15 seconds.

## Build and release

- `ui/dist` is embedded by `kern-server/build.rs` when present.
- `cargo test` and `clippy` must run after the UI build; the test guide documents
  the Vite hash invalidation hazard.
- The release profile uses thin LTO, one codegen unit and stripped symbols.
- The development profile keeps line tables for first-party code and drops
  dependency debug info to reduce target size and link time.
- Desktop bundles are produced by the Tauri release workflow. Signing and
  notarization require external secrets.

## Failure behavior

- Provider streams fail loudly; retries happen before a stream is established.
- A missing keyring falls back to the encrypted vault, or to an in-memory backend
  for the desktop session with a warning.
- A missing UI build leaves the API available and serves a minimal landing page.
- A missing `git` executable disables operations that `gix` does not implement;
  status and diffs still work.
