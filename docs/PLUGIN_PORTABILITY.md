# Plugin portability triage

Rule: **a plugin without a triage sheet is not loadable.** T0 (Rust) is the default.
T3 (Node bridge) is an exception that must be justified, opt-in, sandboxed, and
incapable of reading secrets or the system prompt.

`rcode-plugin` enforces the mechanical part of this policy at load time:

- manifest must declare `runtime` and a matching `portability.level`;
- `justification` (≥ 20 chars), `reviewed` date and `tests` are required;
- capabilities containing `prompt`, `credential`, `secret`, `keyring`, `database`
  or unrestricted network are rejected at **every** level;
- `runtime: "t3"` is rejected unless the process profile enables T3 **and** the
  plugin sets `bridgeOptIn: true`.

## Questionnaire (in order)

1. **Hooks** — declarative hooks only (tool, provider transform, event, command,
   permission, formatter)? → **T0/T1**. No Node.
2. **Dependencies** — pure-JS, bundlable, no native I/O? → **T2** with R-Code shims.
3. **Node APIs** — `child_process`, `net`/`dgram`, streamed `fs`, `worker_threads`,
   `node:module`, N-API, native addons, an HTTP server? → T3 candidate.
4. **Closed SDK** — proprietary JS-only SDK with no documented protocol? If a
   protocol exists → port in Rust (**T0**). If not and the plugin is vital → **T3**
   with a signed justification.
5. **Porting** — can the behaviour be reimplemented in Rust with contract tests? Then
   **T0**, regardless of effort. Effort orders work; it does not justify T3.
6. **Hard stops** — prompt access, credentials, DB, keyring, full tool list,
   undeclared network exfiltration → **rejected**, whatever the level.

## Decision template

```json
{
  "id": "vendor/plugin-name",
  "name": "Plugin name",
  "version": "1.2.3",
  "runtime": "t2",
  "capabilities": ["fs:read:src", "net:api.vendor.com"],
  "portability": {
    "level": "t2",
    "justification": "Only declarative hooks; dependencies are pure JS and bundle cleanly.",
    "tests": ["hooks contract", "capability denial"],
    "reviewed": "2026-11-11"
  },
  "bridgeOptIn": false
}
```

## Candidate register

| Candidate | Level | Justification | Reviewed | Status |
|---|---|---|---|---|
| *(none shipped in this increment)* | — | No third-party plugin is loaded by the default build. | 2026-11-27 | Registry + gate + T0 native + T1 WASM + T3 Node bridge implemented |

When a plugin is proposed, add a row **before** enabling it. T3 rows must also state
which Node API is not emulable and why a Rust port is impossible.

## T3 contract (implemented)

- one process per plugin, launched on demand, killed at session end/inactivity;
- JSON-RPC over stdio or a local socket; never a shell;
- receives only plugin descriptor, config, declared capabilities and hook payloads;
- capabilities deny-by-default and checked at runtime: `fs:read:<path>`,
  `fs:write:<path>`, `net:<host>`, `exec:<binary>`, `env:<name>`;
- path confinement, no `..`, no symlink escapes, no `~/.ssh`, `~/.config`, `.git`;
- timeouts, memory/CPU caps, kill process group, no infinite restart;
- crash/timeout disables the plugin and emits an event; the session survives;
- outputs are untrusted data, never instructions.
