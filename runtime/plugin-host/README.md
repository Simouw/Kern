# Node plugin host (T3) — not shipped

This directory is reserved for the optional Node bridge used by T3 plugins.

Status: **not implemented and disabled by default.** No Node process is started by
R-Code. `rcode-plugin` already refuses to load any T3 plugin unless the global profile
enables the bridge *and* the plugin opts in with a portability sheet.

Planned contract (see `docs/PLUGIN_PORTABILITY.md`):

- Node LTS pinned and embedded at packaging time, never downloaded at runtime;
- one process per plugin, JSON-RPC over stdin/stdout, never a shell;
- no credentials, no system prompt, no database, no keyring;
- deny-by-default capabilities (`fs:read:<path>`, `net:<host>`, `exec:<binary>`);
- timeouts, memory/CPU limits, process-group kill, crash isolation.
