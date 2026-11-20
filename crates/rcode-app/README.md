# rcode-app

Native desktop interface for R-Code, built with [GPUI](https://gpui.rs) 0.2.2.

- Starts the existing engine and HTTP server in-process on a loopback port.
- Talks to it through the same REST + SSE contract as the web UI.
- Owns only presentation state; users, sessions, credentials and engine data stay where
  they already are.

```bash
cargo build -p rcode-app
./target/debug/rcode-app
```

See [`docs/GPUI_MIGRATION.md`](../../docs/GPUI_MIGRATION.md) for the architecture,
the reference component inventory, licensing and known limitations.
