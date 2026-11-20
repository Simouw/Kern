# Third-party notices

## OpenCode

R-Code is an independent, compatible implementation. It does not include OpenCode
source code, but its public contracts and data formats were studied from:

- https://github.com/anomalyco/opencode (branch `dev`, commit pinned in `docs/UPSTREAM.md`)
- MIT License, Copyright (c) 2025 opencode

The MIT notice of OpenCode is reproduced here:

```
MIT License

Copyright (c) 2025 opencode

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

No OpenCode logo, wordmark, icon or marketing text is used. "Compatible OpenCode"
describes interoperability only and implies no affiliation.

## Rust and JavaScript dependencies

The Rust dependency tree is pinned in `Cargo.lock`; JavaScript build dependencies are
pinned in `ui/package-lock.json`. Licenses for both are reported by
`cargo deny check licenses` and `npx license-checker` respectively. All dependencies
are used as libraries; none are vendored or modified.

## GPUI desktop interface

The native interface (`crates/rcode-app`) uses:

- **GPUI 0.2.2**, Apache-2.0, Copyright Zed Industries, Inc.
  <https://github.com/zed-industries/zed> (commit studied: `0a514d7`).
  The multiline text editor adapts the structure of GPUI's `examples/input.rs`
  (Apache-2.0); the extension is original. No code from Zed's GPL-3.0 `crates/ui`
  is copied — only measurements and behaviour were studied.
- **Inter** and **JetBrains Mono**, SIL Open Font License 1.1. Licence texts are
  embedded at `crates/rcode-app/assets/fonts/`.
- **xattr 0.2.3**, MIT, vendored at `third_party/xattr` with a one-line Linux
  compatibility fix (`ENOATTR` → `ENODATA`).

Onlook (`721de14`, Apache-2.0) and Cline (`85d1815`, Apache-2.0) were used as
behavioural references; their components were re-implemented in GPUI and no code,
icons or brand assets are copied. GitButler (`df200e8`, FSL-1.1-MIT) and Zed's UI
crate were treated as read-only specifications. See `docs/GPUI_MIGRATION.md`.
