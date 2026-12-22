# room-migrations lane

Binds `ehviewer_database::migrations` to the migrations Room registers.

The original `EhDatabase` declares auto-migrations 4→17 and 18→25 in `Database.kt` and
the manual `Schema17to18` in `DatabaseMigrations.kt`; `SearchDatabase` declares
1→2. `ehviewer-storage` runs every step from this lane's Rust data. The lane
requires the `Schema17to18` class in `DatabaseMigrations.kt`, whose frozen hash
binds its body.
room-compiler 2.8.4 generates each auto-migration as
`*_AutoMigration_<from>_<to>_Impl.kt` under
`core/data/build/generated/ksp/android/androidMain/` of a build of ORIGINAL_COMMIT. Its `migrate` runs:

- `connection.execSQL` statements;
- `foreignKeyCheck(connection, table)` calls;
- `callback.onPostMigrate(connection)` where an `AutoMigrationSpec` is
  attached.

## Reproduce

```sh
python3 -I tools/parity/room-migrations/export.py --check   # verify
python3 -I tools/parity/room-migrations/export.py --write --build-root DIR   # re-extract (needs KSP output)
```

`DatabaseMigrations.kt` and `Database.kt` are read from ORIGINAL_COMMIT through
`tools/parity/tools/original.py`. The KSP output
exists only in a Gradle build of ORIGINAL_COMMIT's `core/data`: `DIR` is a checkout of that
commit with that build done. Without `--build-root`, `--check` verifies the frozen evidence only;
with it, `--check` also re-extracts and compares.

`--write` extracts every generated `migrate` body in order. Any line other than
those three calls fails closed. Each `onPostMigrate` call expands to its spec's
body, transcribed in `export.py` from `DatabaseMigrations.kt` (`Schema4to5`,
`Schema9to10`, `Schema10to11`, `Schema12to13` with `NOT_FAVORITED = -2`,
`Schema20to21`; the others have none). The manual `Schema17to18` is
transcribed as well.

The SHA-256 of `DatabaseMigrations.kt`, `Database.kt` and every KSP file is
frozen with the steps in `migrations.json`. A transcription check requires
every literal `execSQL` of `DatabaseMigrations.kt` to appear in a transcribed
body. The declared pairs must equal the extracted ones. The Rust data
(`rust/crates/ehviewer-database/src/migrations/data.rs`, through `rustfmt`)
must equal what the evidence generates.

## Evidence beyond the lane

- `migrations::tests` checks that every retained version has Room's path to
  the current version, and checks the greedy choice on synthetic pairs.
- `ehviewer-storage`'s `tests/migrations.rs` runs every path on synthetic
  copies through the writer:
  - every retained version of both databases reaches a schema that passes
    Room's validation;
  - rows from version 4 come through every data step;
  - foreign-key violations and failing statements roll back.

## Limits

- Spec bodies are transcriptions bound by source hash, not extracted from
  compiled code.
- No device run and no copy of a real user database. Migrations of real data
  are proven only on synthetic rows.
