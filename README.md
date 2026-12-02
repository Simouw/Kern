# Kern

**Version 1.1.1 — local-first coding agent.** See [`CHANGELOG.md`](CHANGELOG.md)
for release notes, or download prebuilt binaries on
[GitLab Releases](https://gitlab.com/simolorotor/Kern/-/releases) and
[GitHub Releases](https://github.com/Simouw/Kern/releases).

Kern is a local-first coding agent built in Rust. It reads, edits, and verifies code
directly in your workspace. The engine, providers, SQLite storage, built-in tools,
internal MCP & skills server, external MCP client, and HTTP/SSE server are all written
in Rust. The desktop application is a Tauri v2 shell around the same embedded server
and SolidJS interface in `ui/` — with no Electron, Bun, or Node runtime in shipped builds.

The developer environment and all repository documentation are English. The
application itself is bilingual: **English and French** are both supported, and the
language can be changed in **Settings → Appearance**.

![Kern Workbench](docs/screenshots/workbench.png)

> **Status:** engine, storage, HTTP server, OpenAI Chat Completions, Anthropic
> Messages, Antigravity CLI (`agy acp`), tools, Console/Go auth, built-in MCP
> (`kern-skills` built-in skill library), stdio/HTTP MCP client,
> Live Preview, Git Diffs & Commits, App & Binary Inspector, message queue,
> interactive onboarding tour, desktop shell, and multi-OS release builds are
> implemented and tested. `kern` remains fully usable headless. See
> [`docs/PARITY.md`](docs/PARITY.md).

## Contents

- [Quick start](#quick-start)
- [Releases](#releases)
- [Desktop build](#desktop-build)
- [Providers and OpenCode Console / Go](#providers-and-opencode-console--go)
- [Usage](#usage)
- [Studio](#studio)
- [Git](#git)
- [Reverse engineering](#reverse-engineering)
- [Security and limits](#security-and-limits)
- [Repository layout](#repository-layout)
- [Development](#development)
- [Internationalization](#internationalization)
- [Documentation](#documentation)
- [License](#license)

## Quick start

Requirements:

- Rust **1.97+** (`rustup` recommended).
- A C compiler and `pkg-config`.
- Node.js 22 and npm **only to build the UI**.
- On Linux, Tauri also needs `libwebkit2gtk-4.1-dev`, `libappindicator3-dev`,
  `librsvg2-dev` and `patchelf`.

```bash
git clone https://gitlab.com/simolorotor/Kern && cd Kern

# Build the UI once so the server can embed it.
cd ui && npm ci && npm run build && cd ..

# Headless binary
cargo build --release -p kern-cli
./target/release/kern doctor
./target/release/kern serve --port 4096 --open
```

`kern serve` prints a URL containing `?token=…`. The token is generated per process
and can be fixed with `--token` or `KERN_TOKEN`. The server
only listens on `127.0.0.1` unless `--allow-remote` is passed explicitly.

Without a built UI, the server still exposes the API and a minimal landing page.

## Releases

Prebuilt desktop installers (`.AppImage`, `.deb`, `.msi`, `-setup.exe`, and `.dmg` when Apple runners are available) plus standalone `kern` CLI archives (`.tar.gz`, `.zip`, `.sha256`) are published for every tagged version on:

- **[GitLab Releases](https://gitlab.com/simolorotor/Kern/-/releases)** (`v1.1.1` latest)
- **[GitHub Releases](https://github.com/Simouw/Kern/releases)** (`v1.1.1` latest)

## Desktop build

```bash
cargo build -p kern-desktop
./target/debug/kern-desktop
```

The desktop shell starts the embedded server on a random loopback port and opens a
Tauri webview on it. One process owns the engine, storage and UI; no Node, Bun,
or Electron subprocess is involved. The release workflow in
[`.github/workflows/release.yml`](.github/workflows/release.yml) builds AppImage,
deb, dmg, msi and NSIS bundles; published bundles must be signed with the platform
secrets before distribution.

The desktop and the browser client use the same UI and API. Studio previews open in
a sandboxed iframe; external links are opened by the OS browser.

## Providers and OpenCode Console / Go

### Console connection (device flow)

```bash
kern auth login opencode
kern auth list
kern models | grep opencode-go
kern usage
kern mcp
```

The same flow is available in **Settings → Connection** (device flow or API key).
The device code stays on the server.

The flow uses `POST {server}/auth/device/code`, token polling with refresh rotation,
`GET /api/user`, `/api/orgs`, workspace configuration, instructions and skills, web
search, budgets and Go usage meters (`/zen/go/v1/usage`).

Tokens are stored in the OS keyring. If no keyring is available:

```bash
export KERN_VAULT_PASSPHRASE='a long and unique passphrase'
```

The fallback is an Argon2id + XChaCha20-Poly1305 vault written with `0600`
permissions at `~/.config/kern/vault.bin`. Tokens are never written to SQLite,
logs or error messages.

### API keys

```bash
OPENCODE_API_KEY=sk-... kern auth login opencode --api-key
# Or for a standard provider:
OPENAI_API_KEY=... ANTHROPIC_API_KEY=... kern models
```

Providers resolve from the embedded catalog
(`crates/kern-provider/data/models.json`) and refresh from
`https://models.opencode.ai`. If that catalog is reduced or unavailable, Kern merges
the public **models.dev** catalog. `--offline` or `KERN_CATALOG_OFFLINE=1` disables
network access.

**Settings → Providers** stores a key per provider, refreshes the catalog and adds a
custom provider (base URL, protocol, models). The composer model picker searches the
whole catalog rather than a fixed list.

## Usage

### Headless

```bash
kern run "explain this project structure" --dir ~/code/app
kern run "fix the failing test" --model opencode-go/deepseek-v4.1-flash
kern run "update the README" --yes   # approve permissions (CI only)
```

Without `--yes`, every sensitive action asks for confirmation in the terminal.

### Server and UI

Open the URL printed by `kern serve`. The interface is a local control room: global
rail, inbox (needs attention, working, to review), session tabs, chat stage and a
signal rail. The timeline groups agent activity into turns (exploration, changes,
commands, reasoning), permissions are inline with their scope, and changes open in a
review surface. Studio is a split preview or full-screen tool. The composer supports
a queue, a command palette (`Ctrl/⌘ K`), settings, providers and Console usage.

In **Settings → Permissions**, “never ask” executes sensitive actions without
confirmation; `deny` rules, workspace confinement and sensitive-file protection
remain active.

![Multi-provider Usage Dashboard](docs/screenshots/usage.png)

### Session API

- `POST /api/session` creates a session;
- `PATCH /api/session/{id}` renames, archives or restores it;
- `GET /api/session?archived=true` lists archived sessions;
- `POST /api/session/{id}/message` sends a prompt and starts a run;
- `GET /api/session/{id}/event-cursor` returns the current event cursor;
- `GET /api/event?sessionID=…&after=…` streams events with replay;
- `POST /api/session/{id}/interrupt` cancels a run;
- `POST /api/session/{id}/permission/{permissionID}` answers `allow` or `deny`.

Only one run is active per session. Prompts sent during a run are persisted in the
inbox when their run starts and executed in order. New session titles are generated
from the first prompt with the free `beam-free` model when it is available.

## Studio

Studio is the session tool dock, opened with **Studio** (`Ctrl/⌘ ⇧ D`). It works on
the **real project** (no copy, no merge):

- **Design (Live)**: loopback preview with a per-session token; selectable element
  inspection, reload, open in a secondary tab. A selection and comment become a chat
  attachment shown as a composer chip, editable and removable.
- **Recrafter**: read-only inventory (framework, scripts, routes, components,
  assets) without executing the project.
- Agent tools: `studio_context`, `studio_attachments`, `studio_preview`,
  `studio_annotate`, `recrafter_scan`.

An optional dev-server command and port run behind the HTTP proxy. The preview
inspector is bilingual and follows the application language.

![Kern Studio Live App Preview](docs/screenshots/studio.png)

Details and limits: [`docs/STUDIO.md`](docs/STUDIO.md).

## Git

A full-screen Git surface outside Studio, opened from a session header or from the
Git shortcut next to a project.

- `gix` status: branch, upstream, ahead/behind, staged/unstaged/untracked,
  conflicts, operation in progress;
- diff, stage/unstage, confirmed discard;
- commit, amend, **AI message** (free model) then commit and push;
- fetch, pull (`ff-only`/merge/rebase), push (no force without confirmation);
- branches (checkout/create/merge/rebase/delete), stash, tags, abort, conflicts;
- GitHub PRs, issues and releases through `gh` when installed and authenticated,
  otherwise a Kern token (`GITHUB_TOKEN`/`GH_TOKEN` fallback);
- agent tools: `git_status`, `git_diff`, `git_commit`, `git_push`, `git_branch`.

`gix` provides the model, status and revisions; operations it does not expose yet go
through the `git` executable. Details: [`docs/GIT.md`](docs/GIT.md).

![Kern Integrated Git View](docs/screenshots/git.png)

## Internal MCP & Built-in Skills

Kern ships an internal MCP server (`kern mcp-server`) enabled automatically in every
agent session via `kern_skills_list`, `kern_skill_load`, and `kern_skills_search`.
Its compiled-in library embeds reverse-engineering workflows (`kern_skill_load(skill="rea")`)
alongside UI/UX design, layout, typography, accessibility, animation, and web guidance
references inside `crates/kern-skills/`.

## Reverse engineering

The App & Binary Inspector and the `re` agent use the pure-Rust `kern-re` engine:

- native binaries (ELF, PE, Mach-O, DOS), disassembly, pseudo-C, xrefs and call paths;
- Electron/ASAR, JavaScript/TypeScript, sourcemaps, HAR, PCAP, Android APK, SQLite,
  archives, firmware and WebAssembly formats;
- clean-room web study, evidence IDs, an unknowns ledger and rebuild plans;
- optional host-engine orchestration (`ghidra`, `jadx`, `frida`, `gdb`, `rizin`,
  `objdump`, `tshark`, `chromium`) when installed.

The inspector separates **Public Web Only** (Clean Room external behavior) from
**Full Inspection** (Deep binary & bundle analysis). See [`docs/REVERSE_ENGINEERING.md`](docs/REVERSE_ENGINEERING.md).

![Kern App & Binary Inspector](docs/screenshots/inspector.png)

## Security and limits

- No public MCP endpoint; no external access to tools.
- The system prompt is compiled and is not exposed by any route, event, export or log.
- Path confinement; symlinks outside the workspace and `.env`/key files are refused.
- `webfetch` blocks loopback, private and link-local networks (SSRF protection).
- No telemetry. No session sharing.
- No automatic merge. No quota, SSO or payment bypass.
- No Node, Bun, or Electron subprocess in the engine.
- Plugins without a portability triage sheet are refused; the Node bridge (T3) is
  disabled unless both the global switch and the plugin opt-in are set.

Details: [`docs/THREAT_MODEL.md`](docs/THREAT_MODEL.md) and
[`docs/SECURITY.md`](docs/SECURITY.md).

## Repository layout

```
crates/
  kern-schema/      serializable types, events, config, permissions
  kern-core/        config, paths, event bus, agents, permissions
  kern-storage/     SQLite, migrations, blobs, legacy DB import
  kern-auth/        keyring/vault, device flow, orgs, config, usage
  kern-provider/    catalog, OpenAI/Anthropic adapters, streaming
  kern-agent/       loop, system prompt, history, compaction
  kern-skills/      bundled internal MCP skill library
  kern-tools/       read/write/edit/patch/glob/grep/list/shell/todo/webfetch/skills
  kern-mcp/         internal MCP stdio server + stdio/HTTP MCP client
  kern-plugin/      registry, portability triage, T0/T1/T2/T3 runtimes
  kern-studio/      live preview, inspector, project structure scan
  kern-re/          Kern RE engine: inspection, evidence, studies, tools
  kern-git/         gix status, git operations, GitHub
  kern-lsp/         minimal language-server client
  kern-server/      axum REST/SSE, auth, replay, embedded assets
  kern-cli/         `kern` binary
  kern-desktop/     Tauri v2 desktop shell
  re/               pure-Rust format, disassembly, and JS analysis crates
ui/                 SolidJS + Vite interface (embedded in the binary)
docs/               architecture, decisions, security, parity and operations
tests/security/     security regression tests
runtime/plugin-host/ reserved T3 Node host documentation (not shipped)
```

See [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) for data flow, concurrency and
storage details.

## Development

```bash
scripts/check.sh          # UI typecheck + i18n parity + build, then fmt/clippy/tests
scripts/dev.sh --port 4096
cargo test --workspace
```

Run the UI build before Rust tests: `kern-server` embeds `ui/dist` at compile time.
`scripts/check.sh` enforces this order.

### Performance notes

- The initial bundle excludes the terminal, Git view, Settings, Studio, RE Workbench
  and xterm; they load on first use.
- The inbox uses batched SQLite reads rather than per-session queries.
- Message timelines group parts in one pass.
- Background polling pauses while the window is hidden; the event stream reconnects
  with bounded exponential backoff.
- Decorative status animation stops when reduced motion is selected or the element is
  off screen.

## Internationalization

- English and French dictionaries live in `ui/src/i18n.ts`.
- The current language is stored in `localStorage` under `kern.lang` and exposed as
  a Solid signal (`lang` / `setLang` in `ui/src/kern/store.ts`).
- Settings → Appearance switches the language and updates the document language.
- Dates, relative times and the Studio inspector follow the selected language.
- New user-facing strings must be added to **both** dictionaries and referenced via
  `t("key")`; hardcoded user-facing English or French is not accepted.
- `cd ui && npm run check:i18n` verifies that both dictionaries have the same keys
  and no duplicate entries.

![Kern Bone Light Theme](docs/screenshots/workbench-bone.png)

## Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [Design system](docs/DESIGN.md)
- [Reverse engineering](docs/REVERSE_ENGINEERING.md)
- [Architecture decisions](docs/DECISIONS.md)
- [Parity matrix](docs/PARITY.md)
- [Testing](docs/TESTING.md)
- [Security invariants](docs/SECURITY.md) and [threat model](docs/THREAT_MODEL.md)
- [Studio](docs/STUDIO.md), [Git](docs/GIT.md), [migration](docs/MIGRATION.md)
- [Contributing](CONTRIBUTING.md) and [security policy](SECURITY.md)
- [Plugin portability](docs/PLUGIN_PORTABILITY.md)

## License

MIT License — see [`LICENSE`](LICENSE). Required copyright notices for bundled
libraries, icons, fonts, and embedded skill references are retained in
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).
