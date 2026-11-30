# Third-party notices

## OpenCode

Kern is an independent, compatible implementation. It does not include OpenCode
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

## Interface icons — Lucide

The interface uses SVG path data generated from `lucide-static`.

- **Lucide**, ISC License, Copyright (c) Lucide Icons and Contributors.
- Full license text: [`ui/src/assets/licenses/lucide-ISC.txt`](ui/src/assets/licenses/lucide-ISC.txt).

## Provider and model marks — LobeHub Icons

Provider and model logos are generated from `@lobehub/icons-static-svg`.

- **LobeHub Icons**, MIT License, Copyright (c) 2023 LobeHub.
- Full license text: [`ui/src/assets/licenses/lobehub-MIT.txt`](ui/src/assets/licenses/lobehub-MIT.txt).
- Brand marks are trademarks of their respective owners and are used only to identify a provider or model.

## Tauri — Apache License 2.0 / MIT

The desktop shell uses [Tauri v2](https://tauri.app), licensed under Apache-2.0 or
MIT. The webview engine is provided by the operating system.

## Craft Anything — MIT OR Apache-2.0

The reverse-engineering engine uses the `craft-anything-*` crates (Copyright (c) 2026
ArtCraft Team and contributors), dual-licensed under MIT or Apache-2.0. Their
license and notice files ship in `crates/re/`.

## Built-in MCP Skills — MIT / Apache-2.0

Kern's internal MCP server (`crates/kern-skills/`) bundles third-party methodology
and UI engineering skills in markdown form for on-demand offline reference:

- **REA (`reverse-engineer-anything`)** — MIT License (methodology reference for evidence-backed reverse engineering workflows; optional host integration via `rea-agents`).
- **Impeccable** (`pbakaus/impeccable`) — Apache-2.0 License.
- **Apple Design Skill** (`dickwu/apple-design-skill`) — MIT License; guideline summaries reference Apple Inc.'s public Human Interface Guidelines.
- **Modern Web Guidance** (`GoogleChrome/modern-web-guidance`) — Apache-2.0 License.
- **Emil Kowalski UI & Animation Skills** (`emilkowalski/skills`) — MIT License.
- **Jakub Krehel Better UI Skills** (`jakubkrehel/skills`) — MIT License.
- **Taste Frontend Skill** (`Leonxlnx/taste-skill`) — MIT License.

## Fonts — SIL Open Font License 1.1

- **Instrument Sans**, Copyright (c) 2022 The Instrument Sans Project Authors.
- **JetBrains Mono**, Copyright (c) 2020 The JetBrains Mono Project Authors.

These fonts are self-hosted subsets distributed under the SIL Open Font License 1.1.
The full license text is reproduced at [`ui/src/assets/licenses/OFL-1.1.txt`](ui/src/assets/licenses/OFL-1.1.txt).
