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

## Interface icons — Lucide

The interface uses SVG path data generated from `lucide-static`.

- **Lucide**, ISC License, Copyright (c) Lucide Icons and Contributors.
- Full license text: [`ui/src/assets/licenses/lucide-ISC.txt`](ui/src/assets/licenses/lucide-ISC.txt).

## Provider and model marks — LobeHub Icons

Provider and model logos are generated from `@lobehub/icons-static-svg`.

- **LobeHub Icons**, MIT License, Copyright (c) 2023 LobeHub.
- Full license text: [`ui/src/assets/licenses/lobehub-MIT.txt`](ui/src/assets/licenses/lobehub-MIT.txt).
- Brand marks are trademarks of their respective owners and are used only to identify a provider or model.

## GPUI — Apache License 2.0

The native desktop shell embeds [GPUI](https://github.com/zed-industries/zed), the
GPU-accelerated UI framework from Zed Industries, under the Apache License 2.0.

## Fonts — SIL Open Font License 1.1

- **Instrument Sans**, Copyright (c) 2022 The Instrument Sans Project Authors.
- **Instrument Serif**, Copyright (c) 2022 The Instrument Serif Project Authors.
- **JetBrains Mono**, Copyright (c) 2020 The JetBrains Mono Project Authors.
- **Inter**, Copyright (c) 2016 The Inter Project Authors.

These fonts are self-hosted subsets distributed under the SIL Open Font License 1.1.
The full license text is reproduced at [`ui/src/assets/licenses/OFL-1.1.txt`](ui/src/assets/licenses/OFL-1.1.txt).
