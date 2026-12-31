# ehviewer-storage

SQLite storage for `EhDatabase` and `SearchDatabase` on bundled `rusqlite`
(`=0.44.0`, SQLite with FTS3/4 and `SQLITE_ENABLE_FTS3_PARENTHESIS` undefined
via `.cargo/config.toml`). Keeps Room's on-disk format, `room_master_table`
identity validation and `PRAGMA user_version` migrations.

Depends on `ehviewer-database`, `ehviewer-domain` and `rusqlite`.

## Modules

- `writer`: opens, creates, migrates and configures a database; `Writer`
  dereferences to the read-only `query::Store`.
- `inspection`, `validation`: identity and schema checks made at open.
- `framework_open`, `room_open`, `room_values`, `room_writes` (private):
  platform pragmas, the open and migration plan, value mapping and write helpers.
- `library`, `downloads`, `lists`, `paging`, `suggestions`: reads and writes of
  galleries, history, local favorites, progress, downloads, labels, filters,
  quick searches and search suggestions.
- `icu_like`: ICU-like `LIKE`.
- `backup`: database export and backup import.

## Backup import

A download that is listed already keeps its row, with one exception: one without
a label, whose gallery history does not hold and whose backup row was added
earlier, takes that row's label (or none), time and artists (when the row has
any). Such a download was listed anew after the backup's row, as the import of
existing directories does, so the label and the place in the list come back. One
that lost its label since the backup was taken holds the same time and keeps
none. Adding a download records history, so one removed and added again keeps
its group and place, unless its history entry has been deleted. A gallery
listed from its directory and opened before the import is in history too, and
stays as listed.

## Page counts

`GALLERIES.PAGES` of a downloaded gallery is the count of its download. The
writes of history, local favorites and `update_gallery` leave a known one; the
writes named `*_keeping_favorite`, used by the download list and by a backup
import for its new downloads, set it.

## Checks

`cargo test -p ehviewer-storage` covers opening, migrations, reads and writes and
backup, and replays the `tools/parity/icu-like` and `tools/parity/room-paging`
corpora.
