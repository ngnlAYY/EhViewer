#!/usr/bin/env bash
# Isolated std-only owner tests/lints via cargo xtask (zero Python).
set -euo pipefail
cd "$(dirname "$0")/../../.."
exec cargo xtask parity secure-text "$@"
