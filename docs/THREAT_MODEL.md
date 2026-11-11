# Threat model

## Assets

| Asset | Where it lives | Impact if disclosed |
|---|---|---|
| Provider API keys, OAuth tokens | OS keyring or encrypted vault | Unauthorized spend, account takeover |
| System prompt | compiled into `rcode` | Loss of product/security instruction integrity |
| Tool registry / MCP tools | in-process runtime | Unauthorized machine actions |
| Source code / workspace files | user filesystem | Code and secret disclosure |
| Session history | SQLite (`rcode.db`) | Conversation and path disclosure |
| Preview page + DOM snapshots | Studio cache | XSS/iframe escape if rendered unsafely |
| Session token | process memory, printed once | Local API access |

## Adversaries

1. A malicious repository (prompt injection in README, code comments, test output).
2. A malicious or compromised MCP server (tool descriptions/results as instructions).
3. Arbitrary web content fetched by `webfetch`.
4. A compromised dependency (crate supply chain).
5. A local user or another process on the machine.
6. Another AI agent/tool installed by the user (OpenCode, Claude, Cursor).

## Surfaces and mitigations

| Surface | Threat | Mitigation | Test |
|---|---|---|---|
| Local HTTP API | Unauthorized control | 256-bit per-process token; constant-time compare; loopback default; `--allow-remote` required otherwise | `tests/api.rs` |
| SSE `/api/event` | Token leak via URL logs | Query token accepted only because EventSource cannot set headers; documented local-only; cookie/header preferred | server auth tests |
| System prompt | Exfiltration via API/event/export | compiled with `include_str!`; no route returns it; not logged; timeline and config tested | `no_public_mcp_or_prompt_routes`, prompt assertions |
| Tools | Path escape, symlink, sensitive files | canonicalize + workspace prefix check; `..` rejected; `.env`, keys, `~/.ssh`, `.git/config` blocked; write resolver checks nearest existing ancestor | `path_confinement_*`, `tools_reject_escapes...` |
| `shell` | Command injection | no interpolation into a shell string by other tools; explicit shell only here; timeout; process-group kill; output cap | `shell` tests |
| `webfetch` | SSRF | http/https only; DNS resolution checked; loopback/private/link-local blocked; 1 MiB cap; redirect limit | `blocks_private_and_non_http_targets` |
| Agent input | Prompt injection from files/tools/MCP | system prompt states tool output is data; MCP descriptions prefixed "untrusted"; no auto-approval of MCP tools; permissions deny by default for mutations | prompt test, permission tests |
| Credentials | Plaintext at rest | metadata in SQLite, secret in keyring (or Argon2id+XChaCha20 vault, 0600); `Debug` redacts; never logged | vault tests, manager tests |
| Import | Writing to OpenCode data | source opened `SQLITE_OPEN_READ_ONLY`; credentials never copied | import tests |
| Plugins | Capability escape | triage gate; forbidden capability strings; T3 double opt-in; runtimes not wired | plugin tests |
| Preview (Studio) | XSS / Tauri escape | preview served with token, intended for sandboxed iframe; inspector reads DOM only; no Tauri APIs injected | injection unit test |
| MCP server (external) | Malicious server | treated as untrusted; stdout capped by protocol loop; no shell; kill on drop; explicit unsupported errors | mock server tests |
| SQLite | SQL injection | all statements parameterized | code review |
| Dependencies | Supply chain | pinned `Cargo.lock`; `cargo deny` / `cargo audit` in CI | CI |

## Residual risks (accepted for now)

- Local processes running as the same user can read process memory or the SQLite
  file. OS user isolation is the boundary; this is normal for a local coding agent.
- The session token is printed to the terminal and can appear in shell history.
- T2/T1 plugin sandboxes and Code Mode do not exist yet, so they cannot be attacked
  or relied upon.
- A future internal MCP gateway is **not** implemented; there is no socket to attack.
  When added: per-session 256-bit token, peer UID/GID checks, rotation on resume,
  scope filtering, no unauthenticated discovery.
- Console `client_id` acceptance is controlled by the server. If the public
  `opencode-cli` id is refused, `RCODE_CONSOLE_CLIENT_ID` is the documented escape
  hatch; no token scraping.

## Review triggers

Any change to: auth middleware, tool execution, path resolution, provider
credentials, plugin runtime, preview proxy, or import code requires updating this
document and its tests in the same commit.
