#!/usr/bin/env bash
# Verificacion completa. Correr antes de cada commit.
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/env.sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
if [ -d ui/node_modules ]; then (cd ui && npm run -s typecheck); fi
