#!/usr/bin/env bash
# Room schema lane: the Rust descriptors must emit the DDL, identities and
# fields that the original Room schemas declare, and every schema must replay
# in SQLite. Needs rustc, the original commit and Python's sqlite3.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
cd "$ROOT"
BUILD="$ROOT/build/database-schema"
mkdir -p "$BUILD"
export TMPDIR="$BUILD" PYTHONDONTWRITEBYTECODE=1
RUN="$(mktemp -d "$BUILD/verify.XXXXXX")"
trap 'rm -rf "$RUN"' EXIT

# An isolated library named like the crate, built from the schema module alone.
printf '%s\n' '//! Isolated schema descriptor library.' \
    "#[path = \"$ROOT/rust/crates/ehviewer-database/src/schema/mod.rs\"]" 'pub mod schema;' >"$RUN/harness.rs"
rustc --edition=2024 --crate-name ehviewer_database --crate-type rlib --cfg 'feature="history"' "$RUN/harness.rs" \
    -o "$RUN/libehviewer_database.rlib"
rustc --edition=2024 --crate-type bin tools/parity/database-schema/rust_replay.rs \
    --extern "ehviewer_database=$RUN/libehviewer_database.rlib" -o "$RUN/rust-replay"
"$RUN/rust-replay" >"$BUILD/rust-ddl.json"
python3 tools/parity/database-schema/export.py --check
python3 tools/parity/database-schema/test_evidence.py
printf '%s\n' 'Room schema lane passed'
