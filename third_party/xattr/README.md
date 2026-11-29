# xattr 0.2.3 (patched)

`zed-async-tar` (via `gpui_http_client`) depends on `xattr 0.2.3`, which refers to
`libc::ENOATTR`. `libc` removed that symbol on Linux in 0.2.190, while `wasmtime`
requires libc 0.2.190+. This local copy maps `ENOATTR` to `ENODATA` on Linux (the
same value the kernel uses) and leaves macOS/BSD behaviour unchanged.

Only `src/sys/mod.rs` differs from the crates.io release.
