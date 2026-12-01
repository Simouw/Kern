# Contributing to Kern

Thank you for your interest in contributing to **Kern**. Fork the repository, open a branch from `master`, and submit a pull request or merge request.

## Development setup

Requirements:

- **Rust 1.97+** via `rustup` (with `rustfmt` and `clippy`)
- **Node.js 22+** and `npm`
- **C compiler** and `pkg-config`
- **Linux desktop dependencies** (only required to build `kern-desktop` on Linux):
  ```bash
  sudo apt-get install -y libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf
  ```

Clone your fork and install frontend dependencies:

```bash
cd ui && npm install && cd ..
```

## Verification checks

`kern-server` embeds `ui/dist` at compile time, so always build the UI before running full Rust checks or integration tests:

```bash
scripts/check.sh
```

`scripts/check.sh` runs:

1. `npm run typecheck`, `npm run check:i18n`, and `npm run build` in `ui/`
2. `cargo fmt --all -- --check`
3. `cargo clippy --workspace --all-targets -- -D warnings`
4. `cargo test --workspace`

### Optional browser smoke test

With Chromium available:

```bash
cargo build -p kern-cli
./target/debug/kern serve --port 4096 --token smoke --offline &
KERN_URL="http://127.0.0.1:4096/?token=smoke" npm --prefix ui run smoke
```

## Coding & UI conventions

- **Bilingual UI (EN/FR)**: every user-facing string in `ui/src/` must exist in both `en` and `fr` dictionaries in `ui/src/i18n.ts` and be accessed via `t("key")`.
- **Workspace confinement & security**: keep changes consistent with [`docs/SECURITY.md`](docs/SECURITY.md) and [`tests/security/`](tests/security/).
- **Formatting & lints**: `cargo fmt` and `cargo clippy --workspace --all-targets -- -D warnings` must pass cleanly without suppressed warnings.
- **No secrets in commits**: never commit `.env`, API tokens, keys, SQLite databases, or local runtime state.

## Submitting changes

1. Keep pull requests focused on a clear problem or feature.
2. Include unit/integration tests for Rust changes and `check:i18n` parity for UI text changes.
3. Run `scripts/check.sh` locally before pushing.
4. Reference any related issue in the pull request description.
