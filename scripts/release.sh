#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
TARGET="$(rustc -vV | sed -n 's/^host: //p')"

echo "==> Checks"
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

echo "==> UI"
if [ ! -d ui/node_modules ]; then
  (cd ui && npm ci)
fi
(cd ui && npm run typecheck && npm run check:i18n && npm run build)

echo "==> Release binary"
cargo build --release -p kern-cli

echo "==> Package"
NAME="kern-${VERSION}-${TARGET}"
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
cp "target/release/kern" "$STAGE/"
cp README.md LICENSE CHANGELOG.md THIRD_PARTY_NOTICES.md "$STAGE/"
mkdir -p dist
tar -C "$STAGE" -czf "dist/${NAME}.tar.gz" .
(cd dist && sha256sum "${NAME}.tar.gz" > "${NAME}.tar.gz.sha256")

echo "Built dist/${NAME}.tar.gz"
cat "dist/${NAME}.tar.gz.sha256"
