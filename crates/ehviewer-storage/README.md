# ehviewer-storage

`SQLite` storage adapter for the original Room databases, on the bundled engine
(`rusqlite` `=0.44.0` with `bundled`: `SQLite` 3.55.0, FTS3/4/5 enabled; the
repository's `.cargo/config.toml` undefines `SQLITE_ENABLE_FTS3_PARENTHESIS`). Bundling
pins one engine for every Android API level instead of the platform library;
the operator approved this dependency on 2026-12-11. Contracts come from
`ehviewer-database`; this crate never redefines a schema.

## Modules

- `backup`: `export` is `EhDB.exportDB`: `PRAGMA wal_checkpoint(FULL)` and
  `VACUUM` outside a transaction, then the main file copied into the caller's
  sink (`Copy` on I/O failure, nothing copied when `SQLite` refuses). In WAL mode
  `VACUUM` lands in the WAL after the checkpoint, so whether the copy holds the
  vacuumed pages depends on `wal_autocheckpoint` (bundled 1,000 pages; the
  platform's configured value is not reproduced); the rows are the same.
  `import` is `EhDB.importDB`: the caller's source is copied to a scratch path
  (`tmp.db`), opened like the live database (so older versions migrate and an
  empty file is created), merged DAO call by DAO call in the original order,
  then closed and deleted. Labels, downloads and quick searches go through the
  live core's planners (`eh_domain::backup_import`, `plan_quick_search_import`)
  exactly as `DownloadManager` and `resolveQuickSearchImport` called them
  before C2 slice 2; the
  existing labels and download gids are read from the current rows the
  manager's lists mirror. It returns the labels and downloads it added
  (`DownloadManager.adoptImported` appends them to its lists) with the outcome. Steps finished before a
  failure stay, like the original's separate transactions.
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
- `invalidation`: room-runtime 2.8.4's `TriggerBasedInvalidationTracker` on a
  `Writer` (bytecode). Ids follow the generated tracker's constructor order,
  names resolve case-insensitively and `GALLERIES_FTS` shares `GALLERIES`'s id
  (shadow map), so its triggers sit on `galleries`. `subscribe` validates the
  names (`UnknownTable` like Room's `IllegalArgumentException`) and creates
  missing `TEMP` triggers at once; each write syncs first (lazily dropping
  triggers no one observes after `unsubscribe`) and, after it commits, reads and
  clears the marks in an `IMMEDIATE` transaction. `take` drains, per
  subscription, the names it gave whose tables changed: the conflated version
  difference Room's Flows emit. `observed` lists the tables of each original
  Flow query and `joinListLazy` paging source (KSP output).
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
  [the room-paging lane](../../parity/room-paging/README.md). Change notifications
  come from `invalidation` (`observed::HISTORY_PAGES` and the others);
  invalidating the source and answering `LoadResult.Invalid` is the consumer's.
- `suggestions`: `recent` and `matching` (`SearchDao.list`/`rawSuggestions`) on
  the current `SearchDatabase`, and `suggestions`, the search bar's extension
  (`recent` for a prefix Kotlin's `isBlank` accepts, else `matching`); `lists::search_download_labels` is
  `DownloadLabelDao.search`. The prefix is not escaped, so `%`/`_` stay
  wildcards as in the original; a negative limit is unbounded like `SQLite`.
- `icu_like` (private): every connection gets Android's ICU `like()` (platform
  `SQLite` is built with `SQLITE_ENABLE_ICU`), ported from `SQLite` 3.55.0's
  `icuLikeCompare` with Unicode 16.0.0 simple case folding. Proven against the C
  code and ICU 76 by [the icu-like lane](../../parity/icu-like/README.md).
- `query`: the `Store` (an identified connection; `ReadOnlyCopy` and
  `Writer` dereference to it, so readers take either), the redacted `Error`
  shared by every reader and writer and the runners that require the store to
  be the current schema of its database.
- `writer`: `open(path, database, &Platform)` opens a caller-supplied copy (no
  create) and decides from `user_version`, without writing, what Room must do
  (`room_open`). At the current version the identity is checked like
  `inspection`. Version 0 is created. Any other version needs Room's migration
  path (`NoMigrationPath` otherwise, like Room without a destructive fallback,
  which `EhViewer` never registers). A read-only file is `ReadOnly`. `Platform`
  carries what Android reads from the device: Room's journal mode, the `/data`
  block size and the default locale. It then sets the framework's page size
  (and full auto-vacuum for a file without pages), applies the platform build defaults the bundled engine lacks and Room's
  connection settings in Room's order: `foreign_keys` off,
  `legacy_alter_table` and `secure_delete` on, the framework's 2,500 ms busy
  timeout raised to 3,000 ms, `journal_mode` WAL with `synchronous` NORMAL
  (`JournalMode::Truncate`: TRUNCATE with FULL, low-RAM devices), then the
  framework's `journal_size_limit` (524,288) and `wal_autocheckpoint` (100) and
  `android_metadata` (`framework_open`). Next come Room's open-time writes, then `foreign_keys` on for `EhDatabase` only
  (generated `onOpen`) and the invalidation tracker's setup (`temp_store =
  MEMORY`, `recursive_triggers`, a fresh `TEMP` `room_table_modification_log`;
  skipped on a `query_only` connection). Each DAO write syncs the tracker's
  triggers, is one `BEGIN IMMEDIATE` transaction
  (`performSuspending(db, false, true)`), rolled back on any error, and
  refreshes the tracker once committed.
- `framework_open` (private): `SQLiteConnection.open`'s steps for a
  read-write connection (AOSP API 26 to `main`): `setPageSize`, the build's
  `SQLITE_DEFAULT_AUTOVACUUM=1` for a file without pages (before anything
  writes page 1), `setJournalSizeLimit`, `setAutoCheckpointInterval`, and
  `setLocaleFromConfiguration`: `CREATE TABLE IF NOT EXISTS android_metadata`,
  then, unless the greatest stored locale reads as the device's, one
  transaction replacing its rows. A failure is `Configure`.
- `room_open` (private): `RoomConnectionManager`'s open-time writes, each in one
  `BEGIN EXCLUSIVE` transaction with foreign keys still off, rolled back
  entirely on any failure.
  - Create (version 0, an existing empty file): `createAllTables`, validation
    when the file already held tables other than `android_metadata`, the
    identity and `PRAGMA user_version`.
  - Migrate: `dropFtsSyncTriggers` (names spliced unquoted, one statement
    each), then every step of `ehviewer_database::migrations::path`. A failing
    statement is `MigrationFailed`; a `foreignKeyCheck` with rows is
    `ForeignKeyViolation(table)`. Validation follows (`InvalidSchema`), then
    `onPostMigrate`, the identity and `PRAGMA user_version`.
  - Adopt (current version without `room_master_table`, `checkIdentity`):
    validation, `onPostMigrate` and the identity.

  Begin, commit and Room's fixed statements fail as `Unwritable`.
- `lists` writes: `insert_*` (single returns the row id), `update_*`,
  `delete_*` and `fill_*_positions` bind the generated `INSERT OR ABORT`,
  `UPDATE OR ABORT`, `DELETE … WHERE _id = ?` and `fill` statements exactly
  like the KSP adapters; list calls are all-or-nothing. `remove_quick_search`,
  `remove_download_label`, `add_download_label` and `add_filter` are the
  `EhDB` operations, one transaction per DAO call like the original;
  `add_filter` inserts when `load` finds nothing or fails (`runCatching`).
  Constraint failures are `Constraint` (Room's `SQLiteConstraintException`),
  everything else `Unwritable`.
- `room_values` (private): Room's statement getters with fail-closed storage
  classes.
- `library` writes: `GalleryDao` (`insert_or_ignore_galleries`, `update_gallery(s)`,
  `put_gallery` = upsert, `delete_gallery`, `delete_gallery_by_key`),
  `HistoryDao`, `LocalFavoritesDao` and `ProgressDao` (`insert_or_ignore_*`,
  upserts, `delete_*`) with the generated statements and bindings
  (`rating.toDouble()`, `SimpleTagsConverter.toString`). The `EhDB`
  operations keep its call sequence: `put_history`/`put_local_favorite(s)`
  upsert the gallery first, `delete_history`/`remove_local_favorite(s)` and
  `clear_history` delete galleries inside `runCatching`, so a gallery still
  referenced under `NO ACTION` stays while `PROGRESS` cascades, and
  `update_favorite_slot` loads then updates. Times are caller-supplied where the
  original reads `Clock.System` (`put_local_favorites` takes a clock).
- `downloads` writes: `insert_downloads` (`INSERT OR ABORT`), `update_downloads`,
  `upsert_download`, `delete_download(s)`, `insert_or_ignore_artists`,
  `delete_artists_by_gid`, `put_dirname` (upsert), `insert_or_ignore_dirnames`
  and `remove_dirname`, plus `EhDB`'s `put_download_info` (gallery upsert
  first), `remove_download_info(s)` (gallery delete inside `runCatching`) and
  `put_download_artists` (nothing for an empty list, else delete by `GID`
  then insert each artist with its own `GID`). A download needs a stored label;
  label renames cascade and label deletes set it to `NULL`.
- `suggestions` writes: `insert_search` (`INSERT OR ABORT`), `clear_searches`,
  `delete_query` and `record_search` (`SearchBarScreen.onApplySearch`: for a
  non-empty resolved query, `deleteQuery` then insert at the caller's time), on
  `SearchDatabase` with foreign keys off. `SearchDao.list`'s `DISTINCT` with
  `ORDER BY date` orders a duplicated query by an unspecified row's date (the
  bundled 3.55.0 uses the first row it scans); the search bar never stores
  duplicates, and the platform engine's choice is not device-verified.
- `room_writes` (private): `EntityInsertAdapter`/`EntityDeleteOrUpdateAdapter`
  stepping (prepare once, step per entity), `insertAndReturnId`
  (`changes() == 0` answers `-1`) and `EntityUpsertAdapter`: insert, then the
  update statement when the failure is one Room reads as uniqueness (extended
  code 1555/2067, or a message containing `unique`, `2067` or `1555`, as in
  Android's exception text); anything else is rethrown.
- `validation`: Room's `onValidateSchema` against the generated delegate's
  expected tables (`ehviewer_database::delegate`), ported from room-runtime
  2.8.4's `SchemaInfoUtilKt`, `TableInfoKt` and `FtsTableInfoKt` bytecode.
  Columns come from `PRAGMA table_info` (a repeated name keeps its last row).
  Foreign keys come from `PRAGMA foreign_key_list` (`seq = 0` rows, columns
  grouped by id and sorted by sequence). Indices come from `PRAGMA index_list`
  (`origin = 'c'` only, partial ones included, `unique` only when exactly 1) and
  `PRAGMA index_xinfo` (`cid >= 0`, by `seqno`, `DESC` when `desc > 0`).
  Comparison follows Room's `equals`:
  - a column matches on primary-key membership but not its position;
  - its default is checked only when the entity declares one, and only the
    entity side loses one layer of parentheses (Kotlin whitespace trim);
  - affinity comes from the `Locale.ROOT`-uppercased declared type;
  - sets collapse duplicates first;
  - any `index_` name equals any other.

  FTS tables compare column names and the options `parseFtsOptions` reads from
  the first `sqlite_master` row of that name. That parser trims middle arguments
  at `<= ' '` and the last one with Kotlin whitespace. The first mismatch, in
  generated order, is a `Mismatch` naming the table and entity class.

## Read-only contract

- Never creates a missing file and never interprets a caller path as a URI.
- A quiescent copy without `-wal`/`-journal` opens with an escaped
  `immutable=1` URI: no locks, no `-shm`/`-wal` sidecars, main bytes and mtime
  unchanged, including WAL-mode headers.
- A copy with a sidecar opens plainly read-only so committed WAL frames are read
  without checkpointing; `SQLite` may create a missing `-shm`.
- Callers must copy live databases first; nothing here discovers application paths.

## Write contract

- `writer::open` also never creates a missing file; it writes nothing before
  deciding what Room must do. Switching to WAL may then create `-wal`/`-shm`
  sidecars. The tracker's `DROP TABLE IF EXISTS room_table_modification_log`
  drops a main-database table of that name, as Room's does. Creating, migrating
  and adopting rewrite the copy in one exclusive transaction each and leave
  it untouched when they fail. Only copies are opened; nothing here touches
  live data.
- `backup::import` only reads the source. It creates or truncates the scratch
  path, refuses one that resolves to the current database file
  (`ScratchIsCurrent`), and deletes it after opening was attempted. A failed
  copy leaves the partial scratch file, as the original does before its
  resource is registered.

## Differences from Room

- Room checks identity only at its current version, after migrations; inspection
  checks the exact pair for every retained version.
- When `room_master_table` is absent, read-only `inspection` rejects with
  `MissingIdentity`. `writer` validates and adopts like Room's `checkIdentity`.
  Like Room, `writer` migrates an older version without checking its identity;
  validation afterwards is the guard. A present table without the identity row
  stays `MissingIdentity`; Room reports the mismatch with `found: null`.
- Room's validation message prints both table descriptions; `Mismatch` names
  only the table and entity. Room's `parseFtsOptions` throws on a statement
  without a closing parenthesis, and its getters would fail on a NULL `sql`;
  both count as mismatches here. `TableInfo.read`'s null-indices branch needs
  `PRAGMA` columns that `SQLite` always returns, so it is not ported.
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
  The platform's `SQLITE_SECURE_DELETE` and `SQLITE_DEFAULT_LEGACY_ALTER_TABLE`
  are applied per connection by `writer`; `SQLITE_DEFAULT_AUTOVACUUM=1` only
  affects new files, so `framework_open` sets full auto-vacuum only on a file
  without pages (a per-connection setting would also convert old files at the
  next `VACUUM`).
- Bundled builds default `foreign_keys` on (`SQLITE_DEFAULT_FOREIGN_KEYS=1`);
  `writer` turns it off first and back on only where Room's `onOpen` does.
  The framework's `LOCALIZED`/`UNICODE` ICU collators and its custom
  functions are not registered; no Room schema or DAO statement names them, so
  `REINDEX LOCALIZED` is skipped, and a forged copy using them fails when that
  SQL is prepared.
- Android runs the framework's open steps (WAL switch, `android_metadata`)
  before Room reads the version; `writer` runs them after the plan, so a copy
  Room would refuse is not touched. `journal_size_limit` and
  `wal_autocheckpoint` are the AOSP `config.xml` values; OEM overlays and
  `debug.sqlite.*` properties are not read. The locale and page size come from
  the caller's `Platform`.
- Room refreshes the tracker asynchronously and emits on coroutines; here the
  refresh runs synchronously after each committed write, a failed refresh is
  dropped like Room's (the marks stay for the next one), and the caller drains
  changes with `take`. A Flow's initial emission is the caller's own first
  query. When syncing triggers fails, the subscription or write fails with
  `Unwritable` and the sync is retried next time; the same lock or I/O failure
  would fail the DAO transaction on Android. The paging source's
  `refresh(tables)` on later loads, which Room's pending-refresh flag makes a
  no-op in practice, is not ported.
- `backup::import` plans against the current rows rather than
  `DownloadManager`'s in-memory lists, which load and update the same rows.
  The JNI transport's CBOR byte limits are not reproduced; the planners' own
  item and label limits are (`Plan`). Like the original's `sendTo`, it does
  not touch stale `-wal`/`-shm` files beside the scratch path.

## Gates

`tests/inspection.rs` builds synthetic copies from the retained DDL of every
version (EhDatabase 4–25, SearchDatabase 1–2) under Cargo's test scratch root;
`tests/lists.rs`, `tests/library.rs`, `tests/downloads.rs`, `tests/paging.rs` and
`tests/suggestions.rs` add rows to current-version copies and forged tables under
a valid identity; `tests/list_writes.rs`, `tests/library_writes.rs`,
`tests/download_writes.rs`, `tests/search_writes.rs`, `tests/backup.rs` and `tests/import.rs` write
through `writer` and read back (including the FTS triggers after an upsert
update); `tests/invalidation.rs` checks which subscriptions each write notifies
(foreign-key cascades, rolled-back and no-op writes, case-insensitive and
shadowed names, both databases) and `src/invalidation/tests.rs` the generated
names, the `query_only` skip, the temp triggers and a failed sync;
`tests/migrations.rs` migrates every retained version of both databases to the
current one and proves rows through every data step from version 4. It also
covers foreign-key violations rolling back (13 to 14, and 17 to 19 after
`Schema17to18` drops tokenless galleries), a failing statement, creation at
version 0 (an empty file, conflicting and matching tables) and versions without
a path;
`tests/framework_open.rs` checks the page size and auto-vacuum of new and
existing files and the `android_metadata` rules (kept, rewritten, blob and
number values, an unwritable view);
`tests/import.rs` merges current and older backups and an empty file,
imports an exported file back into an empty database (every table equal; only
waiting and downloading entries become none), and covers the refused scratch path and store, a failed copy, a backup Room cannot
open, a planner refusal and a failing download write keeping earlier steps;
`src/backup/tests.rs` covers deleting the scratch copy;
`src/validation/tests.rs` covers Room's affinity, default, FTS option and index
name rules on hand-made values and on real `PRAGMA` output: accepted variants
and the first mismatching table. `tests/validation.rs` covers adoption, a
refused invalid schema with nothing written, the cases not adopted, an
unreadable table and a busy adoption; `src/writer/tests.rs` reads the applied pragmas and holds a second
connection against the `BEGIN IMMEDIATE` lock and busy timeout;
`src/room_writes/tests.rs` covers `-1` from an ignored insert and the upsert
classification;
`src/icu_like/tests.rs` replays the C differential cases and
`src/paging/tests.rs` the room-paging oracle cases. Owner
coverage ≥95% for `src/backup/mod.rs`, `src/backup/import.rs`, `src/framework_open/mod.rs`, `src/downloads/mod.rs`, `src/downloads/writes.rs`, `src/icu_like/mod.rs`,
`src/inspection/mod.rs`, `src/invalidation/mod.rs`, `src/suggestions/mod.rs`, `src/library/mod.rs`,
`src/library/writes.rs`, `src/lists/mod.rs`,
`src/lists/writes.rs`, `src/paging/mod.rs`, `src/query/mod.rs`, `src/room_values/mod.rs`,
`src/room_open/mod.rs`, `src/room_writes/mod.rs`, `src/suggestions/writes.rs`, `src/validation/mod.rs` and `src/writer/mod.rs`
(`scripts/check_native_coverage.py --owner`). Android Clippy compiles the
bundled engine with the NDK for three ABIs. The original application was the
consumer until ADR 0012 removed it: search history (`eh_ffi`
`jvm/search_history.rs`, C2 slice 1) and `eh.db` (`jvm/eh_database.rs`, C2
slice 2), both run on a test install over a Room-created file
(`docs/progress.md`).
