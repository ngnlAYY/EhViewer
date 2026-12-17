# ehviewer-storage

`SQLite` storage for the application databases (`EhDatabase` and `SearchDatabase`)
on the bundled engine: `rusqlite` `=0.44.0` with `bundled` (`SQLite` 3.55.0, FTS3/4/5
enabled; the repository's `.cargo/config.toml` undefines
`SQLITE_ENABLE_FTS3_PARENTHESIS`). Bundling pins one engine for every Android API
level instead of the platform library. Schemas, identities and migrations come
from `ehviewer-database`; this crate never redefines a schema.

The database files keep Room's on-disk format: the identity hash in
`room_master_table`, `PRAGMA user_version`, the invalidation tracker's `TEMP`
tables and the schema validation rules below. Callers pass copies of database
files; nothing here discovers application paths or touches live data.

## Modules

- `query`: the `Store` (an identified connection; `ReadOnlyCopy` and `Writer`
  dereference to it, so readers take either), the redacted `Error` shared by every
  reader and writer, and the runners that require the store to be the current
  schema of its database. Multi-row queries return every row or an error, never
  a partial list. Records have redacted `Debug`.
- `inspection`: `open(path, database)` returns a `ReadOnlyCopy` holding the
  identified read-only connection; `inspect` returns only the descriptor.
  Identification reads `PRAGMA user_version`, selects the exact supported
  descriptor and compares the identity row of `room_master_table`. The value
  compares as text, so TEXT and BLOB bytes both match, and either the identity or
  the alternate identity hash is accepted. NULL, a missing table or a missing row
  is `MissingIdentity`. Errors are fixed, redacted variants; `Engine` is returned
  when the bundled build still enables `SQLITE_ENABLE_FTS3_PARENTHESIS`.
- `writer`: `open(path, database, &Platform)` opens a caller-supplied copy (no
  create) and decides from `user_version`, without writing, what must happen
  (`room_open`). At the current version the identity is checked like
  `inspection`. Version 0 is created; any other version needs a registered
  migration path (`NoMigrationPath` otherwise); a read-only file is `ReadOnly`.
  `Platform` carries what Android reads from the device: the journal mode, the
  `/data` block size and the default locale; `Platform::automatic` picks the
  journal mode from the low-RAM flag. `open_or_create` first creates an absent
  file readable and writable by its owner only, as the framework does. `open` then sets the page size (and
  full auto-vacuum for a file without pages), applies the platform build
  defaults the bundled engine lacks and the connection settings in order:
  `foreign_keys` off, `legacy_alter_table` and `secure_delete` on, the 2,500 ms
  busy timeout raised to 3,000 ms, `journal_mode` WAL with `synchronous` NORMAL
  (`JournalMode::Truncate`: TRUNCATE with FULL, low-RAM devices), then
  `journal_size_limit` (524,288), `wal_autocheckpoint` (100) and
  `android_metadata` (`framework_open`). The open-time writes follow, then
  `foreign_keys` on for `EhDatabase` only and the invalidation tracker's setup
  (`temp_store = MEMORY`, `recursive_triggers`, a fresh `TEMP`
  `room_table_modification_log`; skipped on a `query_only` connection). Every
  write syncs the tracker's triggers, is one `BEGIN IMMEDIATE` transaction,
  rolls back on any error and refreshes the tracker once committed. Constraint
  failures are `Constraint`, everything else `Unwritable`.
- `framework_open` (private): the steps of a read-write framework connection:
  the page size, full auto-vacuum for a file without pages (before anything
  writes page 1), the journal size limit, the auto-checkpoint interval and the
  locale (`CREATE TABLE IF NOT EXISTS android_metadata`, then, unless the
  greatest stored locale reads as the device's, one transaction replacing its
  rows). A failure is `Configure`. The framework's `LOCALIZED`/`UNICODE` ICU
  collators are not registered: no schema or statement names them.
- `room_open` (private): the open-time writes, each in one `BEGIN EXCLUSIVE`
  transaction with foreign keys still off, rolled back entirely on any failure.
  - Create (version 0, an existing empty file): the tables, validation when the
    file already held tables other than `android_metadata`, the identity and
    `PRAGMA user_version`.
  - Migrate: the `room_fts_content_sync_` triggers are dropped (names spliced
    unquoted, one statement each), then every step of
    `ehviewer_database::migrations::path` runs. A failing statement is
    `MigrationFailed`; a `foreign_key_check` with rows is
    `ForeignKeyViolation(table)`. Validation follows (`InvalidSchema`), then the
    post-migration statements, the identity and `PRAGMA user_version`. An older
    version migrates without its identity being checked; validation is the guard.
  - Adopt (current version without `room_master_table`): validation, the
    post-migration statements and the identity.

  Begin, commit and the fixed statements fail as `Unwritable`.
- `validation`: schema validation against the expected tables of
  `ehviewer_database::delegate` ([the room-delegate lane](../../parity/room-delegate/README.md)).
  Columns come from `PRAGMA table_info` (a repeated name keeps its last row).
  Foreign keys come from `PRAGMA foreign_key_list` (`seq = 0` rows, columns grouped
  by id and sorted by sequence). Indices come from `PRAGMA index_list`
  (`origin = 'c'` only, partial ones included, `unique` only when exactly 1) and
  `PRAGMA index_xinfo` (`cid >= 0`, by `seqno`, `DESC` when `desc > 0`).
  Comparison rules:
  - a column matches on primary-key membership but not its position;
  - its default is checked only when the entity declares one, and only the
    entity side loses one layer of parentheses (whitespace trim);
  - affinity comes from the uppercased declared type;
  - sets collapse duplicates first;
  - any `index_` name equals any other.

  FTS tables compare column names and the options read from the first
  `sqlite_master` row of that name; the options parser trims middle arguments at
  `<= ' '` and the last one with the whitespace trim. A statement without a
  closing parenthesis or a NULL `sql` is a mismatch. The first mismatch, in
  delegate order, is a `Mismatch` naming the table and entity.
- `room_values` (private): column getters with fail-closed storage classes.
  Storage classes the application never writes (TEXT in INTEGER or REAL columns,
  BLOB in TEXT columns, REAL in INTEGER columns) and invalid UTF-8 text are
  `Corrupt`; Android's `CursorWindow` would coerce them.
- `room_writes` (private): entity statements stepped once per entity on one
  prepared statement, the id of an insert (`changes() == 0` answers `-1`) and
  upserts: insert, then the update statement when the failure reads as
  uniqueness (extended code 1555/2067, or a message containing `unique`, `2067`
  or `1555`, as in Android's exception text); anything else is returned.
- `invalidation`: trigger-based table change tracking on a `Writer`. Table ids
  follow the delegate's table order, names resolve case-insensitively and
  `GALLERIES_FTS` shares `GALLERIES`'s id (shadow map), so its triggers sit on
  `galleries`. `subscribe` validates the names (`UnknownTable`) and creates
  missing `TEMP` triggers at once; each write syncs first (lazily dropping
  triggers no one observes after `unsubscribe`) and, after it commits, reads and
  clears the marks in an `IMMEDIATE` transaction. `take` drains, per
  subscription, the names it gave whose tables changed, conflated. `observed`
  lists the tables of each reactive query and paging source. The refresh runs
  synchronously after each committed write and a failed refresh is dropped (the
  marks stay for the next one). When syncing triggers fails, the subscription or
  write fails with `Unwritable` and the sync is retried next time. The caller's
  first query is the initial result.
- `downloads`: `downloads`, `download_infos`, `count_by_label`,
  `count_by_artist`, `dirname` and `dirnames`. `download_infos` runs in one read
  transaction: the newest-first main query, then the `GALLERIES` and
  `DOWNLOAD_ARTISTS` rows of the listed gids in batches of 999 ascending keys.
  Artist order is the relation query's row order; a download without its
  gallery row is `Corrupt`. Counts keep the first row of a key in `GROUP BY`
  order.
- `lists`: `quick_searches`/`quick_searches_page`, `filters`/`filter` and
  `download_labels`/`download_labels_page`. Rows map by column name: integers
  keep the low 32 bits, `ENABLE` is `!= 0`, `FilterMode` is the ordinal in `MODE`
  and an unknown ordinal is `Corrupt`. Pages bind limit then offset, so a
  negative limit is unbounded and a negative offset starts at the first row.
  `ORDER BY` sees the stored value before wrapping; ties and `FILTER`'s unordered
  scan follow `SQLite`. Only the current `EhDatabase` version is queried.
- `library`: `gallery`/`galleries`, `history`, `local_favorites`,
  `local_favorite_count`, `is_local_favorite`, `random_local_favorite` and
  `progress_page`/`progress`. `SIMPLE_TAGS` splits on `", "` (empty parts kept),
  `RATING` is read as a double and rounded to the nearest `f32`, single-row
  queries return `0`, `false` or `None` when no row exists, and the
  `JOIN GALLERIES` lists drop rows without a gallery.
- `paging`: `initial_load`/`non_initial_load` page the history and local
  favorites lists, with and without the `GALLERIES_FTS MATCH` title, with
  room-paging's limit/offset arithmetic ([the room-paging lane](../../parity/room-paging/README.md)).
  The first load counts (`SELECT COUNT(*) FROM ( … )`) and reads in one deferred
  transaction; later loads reuse the caller's count. Limits, offsets, keys and
  `itemsBefore`/`itemsAfter` wrap like 32-bit integers, a negative `itemsBefore`
  is `NegativeItemsBefore`, and `refresh_key` starts half an initial load before
  the anchor, never before 0. Invalidating a source after a write is the
  consumer's: it starts a new initial load when `invalidation` reports a change
  (`observed::HISTORY_PAGES` and the others).
- `suggestions`: `recent`, `matching` and `suggestions` (`recent` for an
  all-whitespace prefix, else `matching`) on the current `SearchDatabase`;
  `lists::search_download_labels` searches label names by a `LIKE` pattern;
  `search_download_labels_containing` wraps a keyword in `%`. The keyword is not
  escaped, so `%`/`_` stay wildcards; a negative limit is unbounded.
- `icu_like`: every connection gets Android's ICU `like()` (the platform
  `SQLite` is built with `SQLITE_ENABLE_ICU`): `icuLikeCompare` of `SQLite`
  3.55.0 with Unicode 16.0.0 simple case folding, checked against the C code and
  ICU 76 by [the icu-like lane](../../parity/icu-like/README.md). `matches`
  answers one `string LIKE pattern` without a connection, for rows a caller
  holds in memory.
- `library` writes: `insert_or_ignore_galleries`, `update_gallery(s)`,
  `put_gallery` (upsert), `delete_gallery`, `delete_gallery_by_key` and the
  history, local favorite and progress counterparts (`insert_or_ignore_*`,
  upserts, `delete_*`). Compound operations run one transaction per step:
  `put_history` and `put_local_favorite(s)` upsert the gallery first;
  `delete_history`, `remove_local_favorite(s)`, and `clear_history`
  then delete galleries ignoring failure, so a gallery
  still referenced (`NO ACTION`) stays while `PROGRESS` cascades;
  `update_favorite_slot` loads then updates. Times are caller-supplied
  (`put_local_favorites` takes a clock).
- `downloads` writes: `insert_downloads` (`INSERT OR ABORT`), `update_downloads`,
  `upsert_download`, `delete_download(s)`, `insert_or_ignore_artists`,
  `delete_artists_by_gid`, `put_dirname` (upsert), `insert_or_ignore_dirnames` and
  `remove_dirname`, plus `put_download_info` (gallery upsert first),
  `remove_download_info(s)` (the gallery delete ignores failure) and `put_download_artists` (nothing for an empty
  list, else delete by `GID` then insert each artist with its own `GID`). A
  download needs a stored label; label renames cascade and label deletes set it
  to `NULL`.
- `lists` writes: `insert_*` (single returns the row id), `update_*`, `delete_*` and
  `fill_*_positions` bind `INSERT OR ABORT`, `UPDATE OR ABORT`,
  `DELETE … WHERE _id = ?` and the position fill; list calls are all-or-nothing.
  `remove_quick_search`, `remove_download_label`, `add_download_label` and
  `add_filter` are compound operations, one transaction per step; `add_filter`
  inserts when the lookup finds nothing or fails. Constraint failures are
  `Constraint`.
- `suggestions` writes: `insert_search` (`INSERT OR ABORT`), `clear_searches`,
  `delete_query` and `record_search` (for a non-empty query, delete its rows then
  insert it at the caller's time) on `SearchDatabase` with foreign keys off. The
  `DISTINCT` with `ORDER BY date` of the suggestion queries orders a duplicated
  query by an unspecified row's date (the bundled 3.55.0 uses the first row it
  scans); the search bar never stores duplicates.
- `backup`: `export` runs `PRAGMA wal_checkpoint(FULL)` and `VACUUM` outside a
  transaction, then copies the main file into the caller's sink (`Copy` on I/O
  failure, nothing copied when `SQLite` refuses). In WAL mode `VACUUM` lands in
  the WAL after the checkpoint, so whether the copy holds the vacuumed pages
  depends on `wal_autocheckpoint`; the rows are the same. `import` copies the
  caller's source to a scratch path, opens it like the live database (so older
  versions migrate and an empty file is created), merges it step by step in
  order (galleries and progress, labels, directory names, downloads with their
  artists, history, quick searches, local favorites, filters), then closes and
  deletes it. Labels, downloads and quick searches are planned by
  `ehviewer_domain::backup_import` against the current rows. It returns the labels
  and downloads it added with the outcome. Steps finished before a failure stay.

## Read-only contract

- Never creates a missing file and never interprets a caller path as a URI.
- A quiescent copy without `-wal`/`-journal` opens with an escaped `immutable=1`
  URI: no locks, no `-shm`/`-wal` sidecars, main bytes and mtime unchanged,
  including WAL-mode headers.
- A copy with a sidecar opens plainly read-only so committed WAL frames are read
  without checkpointing; `SQLite` may create a missing `-shm`.
- Callers must copy live databases first.

## Write contract

- `writer::open` never creates a missing file and writes nothing before deciding
  what must happen. Switching to WAL may then create `-wal`/`-shm` sidecars. The
  tracker's `DROP TABLE IF EXISTS room_table_modification_log` drops a
  main-database table of that name. Creating, migrating and adopting rewrite the
  copy in one exclusive transaction each and leave it untouched when they fail.
- `backup::import` only reads the source. It creates or truncates the scratch
  path, refuses one that resolves to the current database file
  (`ScratchIsCurrent`), and deletes it after opening was attempted. A failed copy
  leaves the partial scratch file, and stale `-wal`/`-shm` files beside the
  scratch path are not touched. The planners' item and label limits apply (`Plan`).

## Behaviour notes

- `LIKE` follows Android's ICU build, not the bundled engine's ASCII built-in.
- FTS `MATCH` uses the standard query syntax like Android's platform build, which
  never defines `SQLITE_ENABLE_FTS3_PARENTHESIS`: unary `-` excludes and
  `AND`/`NOT` are ordinary terms. The bundled engine defines it, so
  `.cargo/config.toml` sets `LIBSQLITE3_FLAGS=-USQLITE_ENABLE_FTS3_PARENTHESIS`.
- The platform's `SQLITE_SECURE_DELETE` and `SQLITE_DEFAULT_LEGACY_ALTER_TABLE` are
  applied per connection by `writer`; `SQLITE_DEFAULT_AUTOVACUUM=1` only affects new
  files, so `framework_open` sets full auto-vacuum only on a file without pages.
- Bundled builds default `foreign_keys` on (`SQLITE_DEFAULT_FOREIGN_KEYS=1`);
  `writer` turns it off first and back on only for `EhDatabase` after opening.
- The framework's open steps run after the plan, so a copy that cannot be opened is
  not touched. `journal_size_limit` and `wal_autocheckpoint` are the AOSP
  `config.xml` values; OEM overlays and `debug.sqlite.*` properties are not read.
  The locale and page size come from the caller's `Platform`.

## Gates

- `tests/inspection.rs` builds synthetic copies from the supported DDL of every
  version (EhDatabase 4–25, SearchDatabase 1–2).
- `tests/lists.rs`, `tests/library.rs`, `tests/downloads.rs`, `tests/paging.rs`
  and `tests/suggestions.rs` add rows to current-version copies and forged tables
  under a valid identity.
- `tests/list_writes.rs`, `tests/library_writes.rs`, `tests/download_writes.rs`,
  `tests/search_writes.rs`, `tests/backup.rs` and `tests/import.rs` write through
  `writer` and read back; `tests/import.rs` merges current and older backups and an
  empty file, imports an exported file back into an empty database, and covers
  the refused scratch path and store, a failed copy, a planner refusal and a
  failing download write keeping earlier steps.
- `tests/invalidation.rs` checks which subscriptions each write notifies;
  `src/invalidation/tests.rs` the names, the `query_only` skip, the temp triggers
  and a failed sync.
- `tests/migrations.rs` migrates every supported version of both databases to the
  current one, proves rows through every data step from version 4, and covers
  foreign-key violations rolling back, a failing statement, creation at version 0
  and versions without a path.
- `tests/framework_open.rs` checks the page size, auto-vacuum and
  `android_metadata` rules.
- `tests/validation.rs` and `src/validation/tests.rs` cover adoption, refused
  invalid schemas and the comparison rules; `src/writer/tests.rs` the applied
  pragmas and the `BEGIN IMMEDIATE` lock and busy timeout;
  `src/room_writes/tests.rs` the `-1` of an ignored insert and the upsert
  classification; `src/backup/tests.rs` the deleted scratch copy.
- `src/icu_like/tests.rs` and `src/paging/tests.rs` replay the oracle cases of
  [the icu-like lane](../../parity/icu-like/README.md) and
  [the room-paging lane](../../parity/room-paging/README.md).
- `scripts/check_coverage.py` checks the coverage of every source file. Android
  Clippy compiles the bundled engine with the NDK for three ABIs.
