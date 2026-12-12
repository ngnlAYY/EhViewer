# ehviewer-storage

`SQLite` storage adapter for the original Room databases, on the bundled engine
(`rusqlite` `=0.44.0` with `bundled`: `SQLite` 3.55.0, FTS3/4/5 enabled; the
repository's `.cargo/config.toml` undefines `SQLITE_ENABLE_FTS3_PARENTHESIS`). Bundling
pins one engine for every Android API level instead of the platform library;
the operator approved this dependency on 2026-12-11. Contracts come from
`ehviewer-database`; this crate never redefines a schema.

## Modules

- `downloads`: `downloads` (`DownloadsDao.list`), `download_infos`
  (`DownloadsDao.joinList`), `count_by_label`/`count_by_artist` (one emission of
  the `Map<String?, Int>` flows, `LinkedHashMap` first-key-wins order) and
  `dirname`/`dirnames` (`DownloadDirnameDao.load`/`list`). `download_infos`
  runs in one read transaction like `@Transaction`: the verbatim main query,
  then Room's `@Relation` loaders for `GALLERIES` and `DOWNLOAD_ARTISTS` with
  the generated SQL, in batches of 999 ascending keys
  (`RelationUtil.recursiveFetchLongSparseArray`, room-runtime 2.8.4 bytecode).
  Artist order is the relation query's row order; a download without its
  gallery row is `Corrupt` (Room throws).
- `inspection`: `open(path, database)` returns a `ReadOnlyCopy` (redacted
  `Debug`) holding the identified read-only connection; `inspect` returns only
  the descriptor. The caller supplies a **copy**, opened read-only.
  Identification reads `PRAGMA user_version`, selects the exact retained
  descriptor, and compares Room's identity with
  `RoomMasterTable.READ_QUERY` (verbatim from room-common 2.8.4 bytecode).
  The value compares as text, as Room reads it, so TEXT and BLOB bytes both
  match, and either the identity or Room's legacy identity hash is accepted;
  NULL or a missing table/row is `MissingIdentity`. Errors are fixed,
  redacted variants.
- `lists`: `quick_searches`/`quick_searches_page`, `filters`/`filter` and
  `download_labels`/`download_labels_page` run the SQL of the Room-generated
  `QuickSearchDao.list()`/`list(offset, limit)`, `FilterDao.list()`/`load(text,
  mode)` and `DownloadLabelDao.list()`/`list(offset, limit)` verbatim
  (room-compiler 2.8.4 KSP output; offset pages bind limit then offset, so a
  negative limit is unbounded and a negative offset starts at the first row) and map
  columns by name like the generated code: `getLong(..).toInt()` keeps the low
  32 bits, `ENABLE` is `!= 0`, `FilterMode` is `entries[MODE]` with an
  unknown ordinal `Corrupt` (Room throws). `ORDER BY` sees the stored value
  before wrapping; ties and `FILTER`'s unordered scan follow `SQLite`. Only
  the current `EhDatabase` version is queried, as Room runs DAOs only after
  migrating. Records have redacted `Debug`; no partial list is returned.
- `library`: `gallery`/`galleries` (`GalleryDao.load`/`list`), `history`
  (`HistoryDao.list`), `local_favorites`, `local_favorite_count`,
  `is_local_favorite`, `random_local_favorite` (`LocalFavoritesDao`) and
  `progress_page`/`progress` (`ProgressDao`), with the same verbatim-SQL and
  by-name mapping rules. `SIMPLE_TAGS` follows `SimpleTagsConverter` (Kotlin
  `split(", ")`, empty parts kept), `RATING` is `getDouble(..).toFloat()`
  (round to nearest), single-row queries return Room's default (`0`, `false`,
  `None`) when no row exists, and the `JOIN GALLERIES` lists drop rows without a
  gallery exactly as the SQL does. One-shot reads of `Flow` queries beyond
  `count()` are not covered; the paging sources are in `paging`.
- `paging`: `initial_load`/`non_initial_load` port room-paging 2.8.4's
  `LimitOffsetPagingSource` for `HistoryDao`/`LocalFavoritesDao.joinListLazy`
  with and without the `GALLERIES_FTS MATCH` title. The first load counts
  (`SELECT COUNT(*) FROM ( … )`, `getInt`) and reads in one deferred
  transaction; later loads reuse the caller's count. `getLimit`/`getOffset`,
  keys and `itemsBefore`/`itemsAfter` wrap like JVM `Int`s, a negative
  `itemsBefore` is `NegativeItemsBefore` (Room's `LoadResult.Error`), and
  `refresh_key` is `getClippedRefreshKey`. Proven against the pinned jars by
  [the room-paging lane](../../parity/room-paging/README.md). `LoadResult.Invalid`
  after a write is left to change notifications.
- `suggestions`: `recent` and `matching` (`SearchDao.list`/`rawSuggestions`) on
  the current `SearchDatabase`; `lists::search_download_labels` is
  `DownloadLabelDao.search`. The prefix is not escaped, so `%`/`_` stay
  wildcards as in the original; a negative limit is unbounded like `SQLite`.
- `icu_like` (private): every connection gets Android's ICU `like()` (platform
  `SQLite` is built with `SQLITE_ENABLE_ICU`), ported from `SQLite` 3.55.0's
  `icuLikeCompare` with Unicode 16.0.0 simple case folding. Proven against the C
  code and ICU 76 by [the icu-like lane](../../parity/icu-like/README.md).
- `query`: the redacted `Error` shared by every reader and the runners that
  require the copy to be the current schema of its database.
- `room_values` (private): Room's statement getters with fail-closed storage
  classes.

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
- Storage classes Room never writes (TEXT in INTEGER or REAL columns, BLOB in
  TEXT columns, REAL in INTEGER columns) and invalid UTF-8 text are `Corrupt`; Android's `CursorWindow`
  would coerce them.
- `LIKE` follows Android's ICU build, not the bundled engine's ASCII built-in.
- FTS `MATCH` uses the standard query syntax like Android's platform build, which
  never defines `SQLITE_ENABLE_FTS3_PARENTHESIS` (AOSP `external/sqlite/dist/Android.bp`):
  unary `-` excludes and `AND`/`NOT` are ordinary terms. The bundled engine
  defines it, so the repository's `.cargo/config.toml` sets
  `LIBSQLITE3_FLAGS=-USQLITE_ENABLE_FTS3_PARENTHESIS`; `inspection` refuses every
  connection with `Error::Engine` when a build still has it.
  Other platform build flags matter for write slices: `SQLITE_DEFAULT_AUTOVACUUM=1`,
  `SQLITE_SECURE_DELETE` and `SQLITE_DEFAULT_LEGACY_ALTER_TABLE`.
- Bundled builds default `foreign_keys` on (`SQLITE_DEFAULT_FOREIGN_KEYS=1`).
  Inspection does not depend on it; write slices must set the pragma explicitly.

## Gates

`tests/inspection.rs` builds synthetic copies from the retained DDL of every
version (EhDatabase 4–25, SearchDatabase 1–2) under Cargo's test scratch root;
`tests/lists.rs`, `tests/library.rs`, `tests/downloads.rs`, `tests/paging.rs` and
`tests/suggestions.rs` add rows to current-version copies and forged tables under
a valid identity; `src/icu_like/tests.rs` replays the C differential cases and
`src/paging/tests.rs` the room-paging oracle cases. Owner
coverage ≥95% for `src/downloads/mod.rs`, `src/icu_like/mod.rs`,
`src/inspection/mod.rs`, `src/suggestions/mod.rs`, `src/library/mod.rs`, `src/lists/mod.rs`,
`src/paging/mod.rs`, `src/query/mod.rs` and `src/room_values/mod.rs`
(`scripts/check_native_coverage.py --owner`). Android Clippy compiles the
bundled engine with the NDK for three ABIs. No consumer in the application yet;
not device-verified.
