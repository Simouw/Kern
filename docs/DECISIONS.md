# Architecture decisions

Status legend: **Accepted** (implemented), **Planned** (decided, not yet built).

## ADR-001 — Rust workspace, one engine binary

**Accepted.** The engine, HTTP server, storage, providers, tools, MCP client and
Studio are Rust crates in a Cargo workspace. The only non-Rust artefacts are the
webview UI (SolidJS, build-time only) and the optional T3 plugin host (not enabled).

Consequences: no agent loop, prompt, credential or tool path can be reimplemented
in JavaScript by accident; packaging is a single binary plus embedded assets.

## ADR-002 — SQLite via `rusqlite` with explicit migrations

**Accepted.** Chosen over `sqlx` because:

- the storage layer is synchronous and small; an async SQL pool adds a runtime and
  compile-time cost without improving local throughput;
- bundled SQLite guarantees a consistent version on every platform;
- migrations are plain SQL applied in a transaction, easy to audit against the
  reference schema.

Trade-off: storage calls block briefly. They are sub-millisecond local operations;
the server never holds the mutex across an `await`. Revisit if profiling shows
contention from streaming part updates.

## ADR-003 — Tauri v2 for desktop

**Accepted (shell built, packaging pending).** `rcode-desktop` embeds the same axum
server on a random loopback port and loads it in a Tauri webview. No Electron, no Bun,
no separate Node runtime. The webview is pointed at `http://127.0.0.1:<port>/?token=…`;
the UI is embedded in the `rcode` binary at build time. Installer generation
(AppImage/deb/dmg/msi) is the remaining P7 work.

## ADR-004 — No JavaScript runtime in the engine

**Accepted.** The UI may use SolidJS at build time; the shipped engine contains no
JS engine, no Node, no Bun and no subprocess `opencode`. The system prompt is compiled
into `rcode-agent` with `include_str!`.

Consequences: Code Mode and JS plugins (T2) are not part of this increment; they
require an embedded JS engine and a capability sandbox (see ADR-005).

## ADR-005 — Portability-first plugins, Node bridge last

**Accepted policy; registry only in this increment.** Every plugin manifest must
carry a portability sheet (`runtime`, `level`, `justification`, `reviewed`, `tests`).
`rcode-plugin` refuses to load a plugin without one, refuses a level mismatch, refuses
forbidden capabilities, and refuses T3 unless both the global switch and per-plugin
opt-in are set. No plugin runtime (Rust dylib, WASM, embedded JS, Node bridge) is
wired yet.

## ADR-006 — Capability isolation

**Accepted.** There is no public MCP endpoint. In-process tools are the default
transport; any future gateway must use a Unix socket with a per-session 256-bit token
and peer credential checks (design in `docs/THREAT_MODEL.md`). The HTTP server binds
loopback by default and requires a per-process token on every `/api/*` route.

## ADR-007 — Per-process server token, not passwords

**Accepted.** `rcode serve` generates a 256-bit token, accepts it as a bearer header,
an `x-rcode-token` header, a `SameSite=Strict` cookie, or a `token` query parameter for
EventSource. Comparisons are constant-time. A password flow is deferred until remote
access is supported; there is no remote access today.

## ADR-008 — Durable events before broadcast

**Accepted.** Events are appended to `event` with a monotonic per-aggregate `seq`
inside a transaction, then broadcast on a `tokio::sync::broadcast` channel. SSE clients
replay with `?after=<seq>`. This gives crash-safe timelines and gap-free reconnects.

## ADR-009 — OpenCode compatibility without impersonation

**Accepted.** Console requests use `User-Agent: R-Code/<version> (OpenCode-compatible)`
and the public `opencode-cli` client id. Tokens are never scraped from another process
or database. Quotas, SSO and rate limits are respected, not bypassed.

## ADR-010 — Native GPUI desktop, no WebView (supersedes ADR-003)

**Accepted in 1.0.1.** `rcode-desktop` is a native Rust + GPUI application. The
embedded axum server remains the single engine boundary, started on a random loopback
port inside the desktop process. The window renders every surface — rail, sessions,
tabs, transcript, approval cards, composer, inspector, Studio, Git, Workspace,
Settings, palette, dialogs and animations — with GPUI primitives. No HTML, CSS,
JavaScript, Tauri or WebView is loaded by the desktop process.

Consequences: the desktop does not depend on webkit; a GPU-capable display is required.
The historical SolidJS client in `ui/` remains available only to the headless HTTP
server. Studio previews stay in the user's browser because Kern must not embed a
WebView; the desktop shows the real preview URL, server source, status and attachments.
