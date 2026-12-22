# Room schema lane

Evidence for `ehviewer_database::schema` (`rust/crates/ehviewer-database/src/schema`):
the exact Room schemas of EhDatabase 4 to 25 and SearchDatabase 1 to 2 (24
schemas), their identity hashes, legacy identity hashes, entities, setup queries
and the executable DDL.

## Sources

The original schema JSON (`core/data/schemas/com.ehviewer.core.database.*/N.json`)
is read from the original commit through `../tools/original.py`.
`source-hashes.json` binds the exact bytes of every file, and the exporter
rejects a missing or extra version.

`room-generated-identities.json` records the identity and legacy identity pairs
that Room generated (`RoomOpenDelegate` in the KSP output and the compiled
delegate) for EhDatabase 24 and 25 and SearchDatabase 2. The exporter derives
the legacy identity hash with Room 2.8.4's algorithm (MD5 of the sorted create
queries and index queries joined by `¯\_(ツ)_/¯`) and requires it to match.
MD5 is Room's identity function here, not a security claim.

EhDatabase 25 is 24 without `DOWNLOAD_RECOVERY_CANDIDATES`; its identity equals
version 23's and its normalized descriptors are identical to 23's. Lookup stays
exact per version.

## Generated files

`export.py --generate` writes `rust/crates/ehviewer-database/src/schema/data.rs`
(the descriptors) and `fixtures.json` to `build/database-schema/candidate`.
`fixtures.json` holds the results of replaying every schema in Python's
SQLite (`sqlite_version` recorded): `table_info`, `index_list`,
`index_xinfo`, `foreign_key_list`, `sqlite_master`, integrity and foreign-key
checks, and for versions 24 and 25 seeded rows that exercise the FTS triggers,
cascades and constraints. Copy the candidates over the committed files after a
deliberate change.

## Check

```sh
bash tools/parity/database-schema/verify.sh
```

`verify.sh` builds the schema module with `rustc`, runs `rust_replay.rs` to
export the descriptors and their DDL, then `export.py --check` compares the
generated files with the committed ones and executes the Rust-emitted DDL
against the same catalog and seeded behavior as the original DDL.
`test_evidence.py` mutates scratch copies (source bytes, SQL, triggers,
foreign keys, indices, descriptors, replay output) and expects every mutation to
fail.

Not covered: Room itself, reopening a Rust-written database, migrations
(`../room-migrations`) and device behavior.
