# Testing

## Commands

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo nextest run --workspace      # optional
cargo deny check                   # optional, needs cargo-deny
cargo audit                        # optional, needs cargo-audit

cd ui && npm install && npm run typecheck && npm run check:i18n && npm run build
```

Browser smoke (needs a running server and a Chromium binary):

```bash
./target/debug/kern serve --port 4096 --token smoke --offline &
cd ui && npm run smoke
```

Set `KERN_URL` or `CHROMIUM_PATH` to override the defaults. The smoke test checks
the shell, Settings, model picker, Spotlight, Git and page errors.

## Coverage map

| Area | Tests | What it proves |
|---|---|---|
| IDs, permissions, config | `crates/kern-schema` unit | prefixed sortable IDs, glob precedence, parse/merge |
| Storage | `crates/kern-storage` unit | session/message/part round-trip, event sequencing, cascade delete, blobs, KV |
| Import | `crates/kern-storage::import` unit | read-only source, derived parts from v2 message data, read-only sessions |
| Config, permissions, agents | `crates/kern-core` unit | defaults (ask for mutations), path confinement, agent overrides |
| Providers | `crates/kern-provider` unit + `tests/streaming.rs` | request shaping, real SSE frames from local mock OpenAI/Anthropic servers, tool-call assembly, usage, cancellation |
| Agent loop | `crates/kern-agent` unit | tool call → permission → execution → result → next step; denial; read-only refusal |
| Tools | `crates/kern-tools` unit | read/write/edit/patch/glob/grep, shell timeout/exit, SSRF guard, path escape |
| Auth | `crates/kern-auth` unit | device token parsing, SSO URL, org selection, Go meters, vault encryption + wrong passphrase |
| Server | `crates/kern-server/tests/api.rs` | health public, token required, session CRUD, run to idle, read-only adoption, no MCP/prompt routes, queued follow-up runs, fork, search, image parts |
| Studio API | `crates/kern-server/tests/api.rs`, `studio.rs` | isolated copy, tokenised preview + inspector, selection, annotation, diff, refused/confirmed merge, studio tools |
| Desktop shell | `cargo build -p kern-desktop` | Tauri v2, embedded server, webview target, no arbitrary IPC surface |
| MCP | `crates/kern-mcp` unit | stdio handshake against a mock Python server; streamable HTTP (JSON and SSE responses); explicit 401; tool adapter |
| Studio | `crates/kern-studio` unit | exclusions, diff, confirmation-gated merge with backup, inspector injection |
| Plugin gate | `crates/kern-plugin` unit | untriaged rejection, level mismatch, T3 opt-in, forbidden capabilities |
| Search | `kern-storage`, `tests/api.rs` | FTS5 index, snippet, title fallback |
| Security | `tests/security` | no OpenCode path is ever touched; path/symlink escape refused |
| Localization | `ui/scripts/check-i18n.mjs`, `ui/scripts/ui-smoke.mjs` | English/French dictionaries stay in sync; the switch updates the document language |

## Not covered by automated tests

- A **live** provider call (needs user credentials). Scripted streams and recorded
  request shapes are used instead.
- A **live** Console device flow (needs a human approving a code). Parsing, refresh
  semantics and URL construction are tested.
- Live MCP OAuth against a real provider (discovery, DCR, PKCE and callback are
  covered by mock tests).
- Automated desktop runtime checks with a real display; the Tauri shell is compiled
  and launched manually.
- Signed installer packaging. The Tauri workflow builds AppImage/deb/dmg/msi/NSIS
  bundles; signing and notarization require platform secrets.

## Manual checks

### OpenCode Console login

From the UI: **Settings → Connection → Connect** (the device code is shown and
polled by the server; it never reaches the browser). Or from the CLI:

```bash
cargo run -p kern-cli -- auth login opencode
cargo run -p kern-cli -- auth list
cargo run -p kern-cli -- models | grep opencode-go
cargo run -p kern-cli -- usage
```

### Server + UI

```bash
cargo run -p kern-cli -- serve --port 4096 --offline
# open the printed URL (contains ?token=...)
```

Expected: the Kern shell renders in the selected language; the sidebar lists sessions;
a new session shows the timeline; sending a prompt streams parts, tool cards and
inline permission requests; Settings shows models and Console usage; Git and Studio
open as full-screen tools; the mobile tab bar works below 820 px.

### Import against a real OpenCode install

```bash
cargo run -p kern-cli -- migrate --dry-run
KERN_DB=/tmp/rcode-import.db cargo run -p kern-cli -- migrate --apply
```

The source database is opened read-only. Verify with
`git status` / `stat` that OpenCode files are unchanged.

## Ignored tests

These are deliberate process/resource-limit checks, not skipped coverage. Run them
explicitly in a constrained process (128 MiB address space and/or a wall-clock
timeout), never in the default parallel suite:

- `crates/re/formats/tests/dotnet_signature_type_handles.rs` — recursive type-spec
  baseline needs a process timeout.
- `crates/re/formats/tests/dart_string_pool_limits.rs` — two memory-regression
  checks.
- `crates/re/formats/tests/dex_payload_budgets.rs` — memory-regression check.
- `crates/re/formats/tests/java_attribute_names.rs` — four memory-limit checks.
- `crates/re/formats/tests/pe_table_text_limits.rs` — two address-space checks;
  set `MALLOC_ARENA_MAX=1` on Linux/glibc.

## Localization checks

- `cd ui && npm run typecheck` catches missing keys because `Key` is derived from
  the French dictionary.
- Both dictionaries must have the same key set. Keep additions paired in `fr` and
  `en`; `Key` is derived from the French block and `npm run typecheck` fails when
  a caller references a missing key.
- Manually switch **Settings → Appearance → Language** to Français, reload and
  verify the shell, composer, inbox, model picker, Studio inspector and RE Workbench
  labels. Dates must use French formatting.

## Test hygiene

- Run the UI build before Rust tests. `kern-server` embeds `ui/dist` at compile
  time, so rebuilding the UI while `cargo test` runs can invalidate a hashed asset
  that the build script is linking. `scripts/check.sh` enforces the order.
- No test hits the network.
- No test writes to the real home directory; `tests/security` redirects XDG paths.
- No test reads the user's OpenCode database except the manual migration command.
- Ignored tests are not permitted without a written reason in this file.
