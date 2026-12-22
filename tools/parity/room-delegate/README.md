# room-delegate lane

Binds `ehviewer_database::delegate` to Room's generated open delegates.

room-compiler 2.8.4 writes `EhDatabase_Impl.kt` and `SearchDatabase_Impl.kt`
into `core/data/build/generated/ksp/android/androidMain/` of a build of ORIGINAL_COMMIT (see `tools/parity/tools/original.py`). Their
`createOpenDelegate` holds what `RoomConnectionManager` runs while opening:
the version and identity hashes, `createAllTables`, `onCreate`, `onOpen`,
`onPreMigrate`, `onPostMigrate` and `onValidateSchema` with the expected
`TableInfo`/`FtsTableInfo` of every entity. `createInvalidationTracker` holds
the tracked tables and the shadow map, which stay in the frozen evidence only:
the application tracks no invalidation.

## Reproduce

```sh
python3 -I tools/parity/room-delegate/export.py --check   # verify
python3 -I tools/parity/room-delegate/export.py --write --build-root DIR   # re-extract (needs KSP output)
```

`DIR` is a checkout of ORIGINAL_COMMIT in which `core/data` was built with Gradle (KSP output
under `DIR/core/data/build/generated/ksp/...`). Without `--build-root`, `--check` verifies the
frozen evidence only; `--check --build-root DIR` also re-extracts and compares.

`--write` reads both generated files, extracts the data verbatim and freezes
it with each file's SHA-256 in `delegates.json`. It then generates
`rust/crates/ehviewer-database/src/delegate/data.rs` through `rustfmt`.
`--check` re-extracts when the KSP output exists and compares it with the frozen
evidence. It always regenerates the Rust data from the evidence and compares
bytes.

The extractor accepts only the generated shapes it knows. These fail closed:

- an `onValidateSchema` line it does not recognize;
- a table built from another table's parts;
- `onOpen` statements other than `PRAGMA foreign_keys = ON`;
- an `onPreMigrate` other than `dropFtsSyncTriggers`;
- a non-empty `onCreate`;
- a Kotlin string template;
- a control character.

`delegate::tests` checks that the delegates agree with the retained schemas:

- version and both identity hashes equal the current schema's;
- `createAllTables` equals its DDL as a multiset;
- the validated tables are the schema's entities;
- `onPostMigrate` repeats the FTS triggers of `createAllTables`.

## Limits

- The data is a transcription of generated code. Room's runtime behavior that
  consumes it (`TableInfo.read`, `equals`, `parseFtsOptions`) is ported in
  `ehviewer_storage::validation` from bytecode. No JVM oracle runs it.
- KSP output is a build artifact of ORIGINAL_COMMIT. Without it, `--check` verifies only the
  frozen evidence against the Rust data.
- No device run.
