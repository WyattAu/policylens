#!/usr/bin/env bash
# llvm-cov gate — tier a threshold (>=90%). Override: ./scripts/coverage.sh 80
# The ignore regex MUST match ci.yml's coverage-ignore-regex (one source
# of truth per concern): process/network surfaces are excluded, the
# testable lib surface is gated.
set -euo pipefail
cd "$(dirname "$0")/.."
IGNORE='xtask/src|policylens-ingest/src/fetch.rs|policylens-ingest/src/bin'
exec cargo llvm-cov --workspace --all-features --summary-only \
  --ignore-filename-regex "$IGNORE" --fail-under-lines "${1:-90}"
