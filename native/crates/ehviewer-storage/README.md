# ehviewer-storage

`SQLite` storage adapter for the original Room databases, on the bundled engine
(`rusqlite` `=0.44.0` with `bundled`: `SQLite` 3.55.0, FTS3/4/5 enabled). Bundling
pins one engine for every Android API level instead of the platform library;
the operator approved this dependency on 2026-12-11. Contracts come from
`ehviewer-database`; this crate never redefines a schema.

## Modules

- `inspection`: `inspect(path, database)` identifies a caller-supplied **copy**
  read-only. It reads `PRAGMA user_version`, selects the exact retained
  descriptor, and compares Room's identity with
  `RoomMasterTable.READ_QUERY` (verbatim from room-common 2.8.4 bytecode).
  The value compares as text, as Room reads it, so TEXT and BLOB bytes both
  match, and either the identity or Room's legacy identity hash is accepted;
  NULL or a missing table/row is `MissingIdentity`. Errors are fixed,
  redacted variants.

## Read-only contract

- Never creates a missing file and never interprets a caller path as a URI.
- A quiescent copy without `-wal`/`-journal` opens with an escaped
  `immutable=1` URI: no locks, no `-shm`/`-wal` sidecars, main bytes and mtime
  unchanged, including WAL-mode headers.
- A copy with a sidecar opens plainly read-only so committed WAL frames are read
  without checkpointing; `SQLite` may create a missing `-shm`.
- Callers must copy live databases first; nothing here discovers application paths.

## Differences from Room

- Room checks identity only at its current version, after migrations; inspection
  checks the exact pair for every retained version.
- Room validates the schema when `room_master_table` is absent; inspection
  rejects with `MissingIdentity`.
- Bundled builds default `foreign_keys` on (`SQLITE_DEFAULT_FOREIGN_KEYS=1`).
  Inspection does not depend on it; write slices must set the pragma explicitly.

## Gates

`tests/inspection.rs` builds synthetic copies from the retained DDL of every
version (EhDatabase 4–25, SearchDatabase 1–2) under Cargo's test scratch root.
Owner coverage ≥95% for `src/inspection/mod.rs`
(`scripts/check_native_coverage.py --owner`). Android Clippy compiles the
bundled engine with the NDK for three ABIs. No consumer in the application yet;
not device-verified.
