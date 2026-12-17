# ehviewer-storage

SQLite storage for `EhDatabase` and `SearchDatabase` on bundled `rusqlite`
(`=0.44.0`, SQLite 3.55.0 with FTS3/4/5 enabled and
`SQLITE_ENABLE_FTS3_PARENTHESIS` undefined via `.cargo/config.toml`). Preserves
Room's on-disk format, `room_master_table` identity validation,
`PRAGMA user_version` migrations, and invalidation tracking.

Depends on `ehviewer-database`, `ehviewer-domain`, `ehviewer-data-types`
(`ehviewer-preferences`), and `rusqlite`.

## Modules

- `query`, `inspection`, `writer`, `validation`: `Store`, `ReadOnlyCopy`, and
  `Writer` connection handles, schema inspection, database opening, and schema
  validation.
- `framework_open`, `room_open`, `room_values`, `room_writes`, `invalidation`:
  SQLite page/auto-vacuum pragmas, Room migration runner, value codecs,
  insert/upsert helpers, and table-invalidation `Tracker`.
- `lists`, `library`, `downloads`, `paging`, `suggestions`, `icu_like`, `backup`:
  domain queries and batched read/write operations for galleries, history,
  local favorites, download lists/labels, paginated feeds, search suggestions,
  ICU-aware `LIKE`, and database backup/import.

## Checks

Unit and integration tests (`cargo test -p ehviewer-storage`) cover inspection,
migrations across all supported `EhDatabase` and `SearchDatabase` versions,
read/write contracts, invalidation tracking, backup/import, and replay the
`icu-like` and `room-paging` parity corpora.
