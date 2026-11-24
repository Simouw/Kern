#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
if [ -d ui/node_modules ]; then
  (cd ui && npm run typecheck && npm run build)
else
  echo "ui/node_modules missing; skipping UI build"
fi
