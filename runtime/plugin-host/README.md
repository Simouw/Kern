# Node plugin host (T3)

The T3 bridge is implemented as a process-isolated, line-delimited JSON-RPC host.
No Node process is started unless all of these are true:

- the global profile enables T3 (`experimental.t3 = true`);
- the plugin opts in with `bridgeOptIn: true`;
- the plugin manifest passes the portability triage and declares a Node entrypoint;
- a `node` executable is available on the host.

The Node runtime is **not bundled** in this repository. Packaging a pinned Node
runtime, if desired, is a distribution decision made at build time; it is never
downloaded at runtime.

Contract:

- one process per plugin, JSON-RPC over stdin/stdout, never a shell;
- no credentials, no system prompt, no database, no keyring;
- deny-by-default capabilities (`fs:read:<path>`, `net:<host>`, `exec:<binary>`);
- timeouts, process-group kill and crash isolation;
- the child environment is cleared except `PATH` and `RCODE_PLUGIN`.

See `docs/PLUGIN_PORTABILITY.md` for the triage rules.
