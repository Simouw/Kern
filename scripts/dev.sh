#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [ ! -d ui/node_modules ]; then
  (cd ui && npm install)
fi
(cd ui && npm run build)
exec cargo run -p rcode-cli -- serve --ui ui/dist "$@"
