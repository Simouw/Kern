# Testing

## Commands

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo nextest run --workspace      # optional
cargo deny check                   # optional, needs cargo-deny
cargo audit                        # optional, needs cargo-audit

cd ui && npm install && npm run typecheck && npm run build
```

Browser smoke (needs a running server and a Chromium binary):

```bash
./target/debug/rcode serve --port 4096 --token smoke --offline &
cd ui && npm run smoke
```

Set `KERN_URL` or `CHROMIUM_PATH` to override the defaults. The smoke test checks
the shell, Settings, model picker, Spotlight, Git and page errors.

## Coverage map

| Area | Tests | What it proves |
|---|---|---|
| IDs, permissions, config | `crates/rcode-schema` unit | prefixed sortable IDs, glob precedence, parse/merge |
| Storage | `crates/rcode-storage` unit | session/message/part round-trip, event sequencing, cascade delete, blobs, KV |
| Import | `crates/rcode-storage::import` unit | read-only source, derived parts from v2 message data, read-only sessions |
| Config, permissions, agents | `crates/rcode-core` unit | defaults (ask for mutations), path confinement, agent overrides |
| Providers | `crates/rcode-provider` unit + `tests/streaming.rs` | request shaping, real SSE frames from local mock OpenAI/Anthropic servers, tool-call assembly, usage, cancellation |
| Agent loop | `crates/rcode-agent` unit | tool call → permission → execution → result → next step; denial; read-only refusal |
| Tools | `crates/rcode-tools` unit | read/write/edit/patch/glob/grep, shell timeout/exit, SSRF guard, path escape |
| Auth | `crates/rcode-auth` unit | device token parsing, SSO URL, org selection, Go meters, vault encryption + wrong passphrase |
| Server | `crates/rcode-server/tests/api.rs` | health public, token required, session CRUD, run to idle, read-only adoption, no MCP/prompt routes, queued follow-up runs, fork, search, image parts |
| Studio API | `crates/rcode-server/tests/api.rs`, `studio.rs` | isolated copy, tokenised preview + inspector, selection, annotation, diff, refused/confirmed merge, studio tools |
| Desktop shell | `cargo build -p rcode-desktop` | Tauri v2, embedded server, webview target, no IPC surface |
| MCP | `crates/rcode-mcp` unit | stdio handshake against a mock Python server; streamable HTTP (JSON and SSE responses); explicit 401; tool adapter |
| Studio | `crates/rcode-studio` unit | exclusions, diff, confirmation-gated merge with backup, inspector injection |
| Plugin gate | `crates/rcode-plugin` unit | untriaged rejection, level mismatch, T3 opt-in, forbidden capabilities |
| Search | `rcode-storage`, `tests/api.rs` | FTS5 index, snippet, title fallback |
| Security | `tests/security` | no OpenCode path is ever touched; path/symlink escape refused |

## Not covered by automated tests

- A **live** provider call (needs user credentials). Scripted streams and recorded
  request shapes are used instead.
- A **live** Console device flow (needs a human approving a code). Parsing, refresh
  semantics and URL construction are tested.
- Live MCP SSE/HTTP and OAuth (not implemented).
- Desktop runtime with a real display (the shell compiles; no headless X server here).
- Installer packaging (AppImage/deb/dmg/msi).
- Studio mission workflow (annotations and selection are wired; missions are not).

## Manual checks

### OpenCode Console login

From the UI: **Réglages → Connexion → Connecter** (device code shown, polled by the
server; the device code never reaches the browser). Or from the CLI:

```bash
cargo run -p rcode-cli -- auth login opencode
cargo run -p rcode-cli -- auth list
cargo run -p rcode-cli -- models | grep opencode-go
cargo run -p rcode-cli -- usage
```

### Server + UI

```bash
cargo run -p rcode-cli -- serve --port 4096 --offline
# open the printed URL (contains ?token=...)
```

Expected: the Kern shell renders in English, dark only; the sidebar lists sessions;
a new session shows the timeline; sending a prompt streams parts, tool cards and
inline permission requests; Settings shows models and Console usage; Git and Studio
open as full-screen tools; the mobile tab bar works below 820 px.

### Import against a real OpenCode install

```bash
cargo run -p rcode-cli -- migrate --dry-run
RCODE_DB=/tmp/rcode-import.db cargo run -p rcode-cli -- migrate --apply
```

The source database is opened read-only. Verify with
`git status` / `stat` that OpenCode files are unchanged.

## Test hygiene

- Run Rust tests and the UI build sequentially. `rcode-server` embeds `ui/dist` at
  compile time, so rebuilding the UI while `cargo test` runs can invalidate a
  hashed asset that a doctest is linking.
- No test hits the network.
- No test writes to the real home directory; `tests/security` redirects XDG paths.
- No test reads the user's OpenCode database except the manual migration command.
- Ignored tests are not permitted without a written reason in this file.
