# Progress

## Current direction (2026-12-14)

The operator stopped the in-app migration and made the repository the Rust
application ([ADR 0012](adr/0012-rust-application-repository.md)): "我是要纯原生RUST的，为啥一直在改本体？"
The original Kotlin application is removed from this branch; `11c2e80c3` is its
last commit and the reference the parity lanes read. The egui/`GameActivity`
bootstrap is the interim renderer; the final toolkit is decided later. Slices
follow the [roadmap](roadmap.md) (N0, N1, ...). ADR 0008's rules stand: no
production cutover, network credentials, live-data migration or APK
install/publish without explicit permission; one finished bounded feature per
commit; unrun gates and failed attempts are recorded.

N0: the repository is the Rust application (ADR 0012).
- Layout: the former `native/` workspace is the root. The core crates moved
  in from `app/src/main/rust/crates` (`domain`, `net`, `archive`, `image`,
  `codec_limits` became `crates/eh_*`), their top-level modules became
  `name/mod.rs`, and the zip, lzma-rust2 and image-webp patches joined winit in
  `vendor/`. One workspace and one lock; the 15 packages the core added to the
  lock carry the versions the original application shipped. `android/` has the
  manifest and its own Gradle wrapper; the layout gate, its tests and baseline
  are in `scripts/`, with six core files above the limit added to the
  shrink-only baseline. The core crates got READMEs.
- Removed from this branch: `app/` (with `eh_ffi` and the application's Cargo
  workspace), `core/`, `build-logic/`, `benchmark/`, the Gradle build, the
  Kotlin release and baseline-profile workflows, the README translations and
  the changelog, the shared-lock check, the JNI smoke fixtures and scripts and
  the tracked `.pyc` files. `encrypted-images.zip` moved to
  `crates/eh_archive/test_data/`.
- The original application is read from `11c2e80c3` through
  `parity/tools/original.py` (4 tests). The SignIn baseline and artwork
  exporters, the database-schema lane and secure-text's source binding read it
  there; room-delegate and room-migrations verify their frozen records and
  re-extract only with `--build-root`, a built checkout of that commit. The
  retired preferences and preference-lock lanes keep their recorded paths.
- CI is the Rust workflow (`check` and `apk` jobs, full history checked out).
  The coverage gates measure the core owners from the root; the owners of
  `eh_ffi` left with it, `backup_import` and `download_metadata` moved from
  inline CI scripts into `scripts/check_p5_coverage.py`, and
  `test_coverage_owners.py` checks every owner exists and is gated once. The
  naming gate checks Rust packages only.
- Docs: `docs/rewrite/` is gone; the live documents are in `docs/`, the in-app
  migration's architecture, test policy, plans and audits in `docs/history/`.
  ADR 0012 supersedes ADR 0009 and 0010, retires ADR 0002's crate and amends
  0008 and 0011.
- Failed attempts: the restructure first ran in the worktree that held the
  uncommitted core move; the auto-mode classifier refused `git rm -f` there,
  so it was redone in a clean worktree of `11c2e80c3` with `git rm` of
  committed files only. The first `cargo test` there failed in
  `ehviewer-preferences`'s JVM UTF-8 replay: its oracle is written by
  `parity/jvm-utf8/verify.py`, which had not run in the new tree; CI runs it
  before the tests.
- Checks: format, layout and naming; Python tests (51 scripts, 34 parity, 6
  winit), twice; Clippy on the host and for `aarch64`, `x86_64` and `armv7`
  Android; rustdoc; `cargo test --workspace` (1032 tests, 0 failures), twice;
  every parity lane; every coverage gate (lowest: `cache_keys` 51/52 and
  `webp` 353/358 lines, `updater` 161/163; all functions covered) and the 30
  application owners; an `arm64-v8a` debug APK, not installed. Not run: CI,
  the `x86_64` and `armeabi-v7a` APKs, the Room re-extraction with
  `--build-root`, and a device run.

## Earlier direction (2026-12-12)

The operator chose Compose rendering over Rust-owned state and effects
([ADR 0009](adr/0009-compose-rendering-rust-core.md)) after a stack review: render
with the existing Compose screens first to save development time; Rust rendering
may follow later. The egui/`GameActivity` bootstrap is frozen as the reference
spike (still compiled and gated, no new screens). Work continues with C1, the
persistence engine (storage slices 1–5 done, listed below), then the per-database
cutover through `eh_ffi`, settings, HTTP/session and screen-by-screen state.
Constraint found during review: Room uses `AndroidSQLiteDriver` while
`ehviewer-storage` bundles SQLite, so a database file must never be opened by
both in one process; each database moves in one atomic slice.
On 2026-12-13, at the start of C4, the operator chose that Rust decides HTTP and
Android executes each exchange on the engine the setting selects
([ADR 0011](adr/0011-rust-decides-http.md)). The other options were a Rust
transport, or a Rust transport over a bundled Cronet. The reasons were to keep
the Cronet stack that WebView's Cloudflare clearance is obtained with, and to
keep the original "Enable Cronet" setting.

## Earlier direction (2026-12-11)

The operator resumed full Rust application development on 2026-12-11. The
2026-10-29 pause below is historical. ADR 0008 rules are unchanged: no production
cutover, network credentials, live-data migration or APK install/publish without
explicit permission; one finished bounded feature per commit; unrun gates and
failed attempts are recorded.

Resumption baseline repair (no product behavior change):

- `native/Cargo.lock`: the Android-side cleanup removed `eh_net`'s SHA-2 chain.
  The lock was resynchronized offline; six packages were dropped and no version
  changed.
- The distribution upgraded the host JDK from 25.0.4.1 to 25.0.5.1, so all six JDK
  pins of the JVM UTF8 proof failed closed. They were re-pinned only after the
  real pinned-path oracle reproduced the frozen 258,862-case golden byte for byte.
- SignIn baseline: 14 bound source identities and declaration line numbers moved
  because of the redundancy cleanup (strings and settings removed elsewhere). All
  extracted SignIn strings, layout values and assets are unchanged, and the
  fixture was rebound.
- Discovered pre-existing gate failure: all-target strict Clippy rejected dead code
  in the old `native/tests/preference_lock.rs` and `native/tests/preferences.rs`,
  which compiled `native/src/preferences.rs` through `#[path]`. Sources, tests
  and toolchain were unchanged since `253852b49`. The workspace layout change
  below removes `#[path]` test inclusion instead of suppressing the lint.
- Gaps in `e07cb268b` itself: the lock resynchronization was committed without
  re-running the secure-text and preference-lock lanes. Both failed closed on the
  new lock hash, and the JVM UTF8 README pin was left stale. The layout commit
  repairs all three and re-runs every lane.

Workspace layout (operator request, modeled on the Auction project): `native/`
is now a virtual workspace with `apps/ehviewer` as composition root and six
crates (`ehviewer-ui`, `-signin`, `-text-input`, `-preferences`, `-database`,
`-android`). Layers and enforced rules are in
[native/docs/architecture.md](architecture.md);
`native/ci/checks/source_layout.py` gates thin crate roots, no `#[path]`,
per-package README and lints, and 600/500-line limits with a shrink-only baseline
(`preferences.rs` 680 and SignIn `layout/mod.rs` 821 production lines). Owner
source bytes moved unchanged except the documented test-surface and port
adjustments; the UI reaches the Android IME through the `ImeProbe` port instead
of `cfg` gates. Every evidence lane was rebound to the new paths and re-run.
Inline tests now run once each, so the workspace reports 111 Rust tests where the
single package reported 125.

Host environment drift found during the re-run, recorded in each lane README:
Python's SQLite 3.50.4 → 3.55.0 (schema fixtures re-frozen; only the version line
changed), Python 3.15 `ResourceWarning` on unclosed SQLite connections (replay
now closes them), and Cargo cache cleanup that removed Windows-target `.crate`
archives (restored by `cargo fetch --locked` from crates.io, same checksums).
- Native schema descriptors covered EhDatabase 4–24 while the app ships version 25
  (`DOWNLOAD_RECOVERY_CANDIDATES` dropped), so the schema checker failed closed.
  Resolved by the version 25 descriptor: 25 equals 24 without that table and
  shares version 23's Room identity; previous fixtures are unchanged.
- The queued favorite-policy work is not in the working tree, stash, worktrees or
  `native/build`. It is not available; F1 re-derives it from source when reached.

F1 data compatibility, slice 1 (2026-12-11): the operator approved the bundled
`SQLite` dependency (`rusqlite` `=0.44.0` with `bundled`, `SQLite` 3.55.0). The
lock only adds five packages; Cargo's re-resolution also moved five unrelated
`windows-sys` edges (including rustix's) to 0.61.2, which were restored to
0.60.2 by hand so the frozen preference-lock closure stays exact. New crate
`ehviewer-storage` identifies copied Room databases read-only by exact
`user_version` and Room identity (`RoomMasterTable.READ_QUERY` from room-common
2.8.4 bytecode) for every retained version. A first cut left `-shm`/`-wal`
sidecars beside a closed WAL-mode copy; quiescent copies now open `immutable`.
Slice 2: Room's legacy identity hash is reproduced from the original
declarations (algorithm transcribed from room-compiler 2.8.4 bytecode) and
cross-checked against Room-generated pairs for EhDatabase 24/25 and
SearchDatabase 2; inspection accepts it like Room. Slice 3: quick searches, filters and download
labels are read through the verbatim Room-generated DAO SQL and column mapping
(Kotlin `toInt()` wrapping, `FilterMode` ordinals); storage classes Room never
writes fail closed instead of `CursorWindow` coercion. Slice 4: galleries, history,
local favorites and reading progress are read the same way (`GalleryDao`,
`HistoryDao`, `LocalFavoritesDao`, `ProgressDao` non-paging queries, including
`SimpleTagsConverter` and `Double.toFloat()` ratings); the shared runner and
redacted error moved to `query`. Slice 5: downloads (`DownloadsDao` list, `@Transaction`
`joinList` with Room's 999-key `@Relation` batches, label/artist counts) and
`DownloadDirnameDao` reads. Slice 6: Android's platform `SQLite` is built with
`SQLITE_ENABLE_ICU`, so `LIKE` is Unicode case-insensitive on devices; every storage
connection now registers a port of `SQLite` 3.55.0's `icuLikeCompare` (Unicode 16.0.0
simple folding, equal to host ICU 76 for every code point, replaying 1,510 cases from
the extracted C code), and search suggestions and label searches read through it.
First expectations wrongly assumed values above U+10FFFF become U+FFFD and that a
trailing escape matches; the C differential settled both. A first test assumed text `'4.5'` in `RATING`
stays TEXT; REAL affinity converts it, so the case now uses non-numeric text.
Slice 7: the history/local-favorite `joinListLazy` paging sources port room-paging
2.8.4 `RoomPagingUtil` and the `CommonLimitOffsetImpl` initial/non-initial split.
A new room-paging lane runs the pinned jars on 3,250 loads and refresh keys and
the Rust test replays them through real `SQLite`. Offset pages and
`FilterDao.load` are also read. While porting the FTS title search, AOSP's
`dist/Android.bp` showed that the platform build lacks `SQLITE_ENABLE_FTS3_PARENTHESIS`
while the bundled engine defines it, so `MATCH` parsed `-`, `AND` and `NOT`
differently. The repository's `.cargo/config.toml` now undefines it and
`inspection` fails closed (`Error::Engine`); a control build without the flag
failed every inspection test with `Engine`. A first draft ran the engine
check on the file connection, which turned a garbage file's `Unreadable`
into `Open`; it now runs once on an in-memory connection.
Slice 8: a Room-configured writer opens writable copies of the current version
(platform build defaults the bundled engine lacks, then Room's busy timeout,
journal mode, `onOpen` foreign keys and tracker pragmas, in Room's order; from
room-runtime 2.8.4 and sqlite-framework 2.6.2 bytecode) and runs each DAO write
in one `BEGIN IMMEDIATE` transaction. Quick searches, filters and download
labels are written through the generated insert/update/delete/fill statements,
with the `EhDB` operations built from them. Readers now take the shared
`Store`. The writer's first open error reused inspection's
"cannot be opened read-only" message; it now has its own variant.
Slice 9: galleries, history, local favorites and reading progress are written
through the generated adapters, including Room's upsert (update only after a
failure Room reads as uniqueness, which also covers a CHECK constraint whose
name contains "unique"), and the `EhDB` operations that swallow gallery
deletes under `NO ACTION` foreign keys while `PROGRESS` cascades.
Slice 10: downloads, download artists and directory names are written through
the generated adapters with the `EhDB` download operations; tests cover the
label foreign key (an unknown label fails after the gallery upsert committed,
renames cascade, deletes set `NULL`) and artists cascading with their download.
Slice 11: `SearchDao` writes and the search bar's delete-then-insert, which
completes the DAO write surface of both databases. A first test expected a
duplicated query to sort by its newest date; `DISTINCT` with `ORDER BY` on an
unselected column leaves that row unspecified (the bundled engine took the
first scanned row), so the test no longer orders duplicates.
Slice 12: `EhDB.exportDB`. A first test expected the exported file to shrink;
in WAL mode the original's `VACUUM` runs after the checkpoint and stays in the
WAL unless an automatic checkpoint follows, so the copy may hold the
pre-`VACUUM` pages (same rows). The test now checks the rows.
Slice 13: Room's trigger-based invalidation tracker (room-runtime 2.8.4
bytecode): constructor-order ids, the `GALLERIES_FTS` shadow, `TEMP` triggers
created on subscribe and dropped lazily before a later write, a refresh after
each commit, and the observed tables of every original Flow query and paging
source. The tracker's pragmas moved from `writer` into its setup, keeping
Room's order. Tests cover foreign-key cascades (`PROGRESS` after a gallery
delete, `DOWNLOADS` after a label rename), rolled-back and no-op writes and a
failed trigger sync.
Slice 14: Room's schema validation. A new room-delegate lane extracts the
generated open delegates (identity, `createAllTables`, `onOpen`/
`onPreMigrate`/`onPostMigrate`, expected `TableInfo`/`FtsTableInfo`, tracker
tables) from KSP output with SHA-256 binding. The tracker now uses that data
instead of its own constants. `TableInfo`/`FtsTableInfo` reading and
comparison come from a bytecode spec of room-runtime 2.8.4: affinity, defaults
stripped of one layer of parentheses on the entity side, `index_` names
interchangeable and collapsing in sets, `seq = 0` foreign keys, and FTS
options with two different trims. The writer adopts a current copy without
`room_master_table` like `checkIdentity`. No JVM oracle runs Room's
comparison; the spec is javap-derived.
Slice 15: Room's open-time writes. The writer plans from `user_version`
without writing: open, adopt, create (version 0) or migrate along Room's greedy
path, else `NoMigrationPath` (no destructive fallback is registered). Create and
migrate each run in one `BEGIN EXCLUSIVE` transaction like
`RoomConnectionManager`: `dropFtsSyncTriggers`, every generated statement,
`foreignKeyCheck`, validation, `onPostMigrate`, identity, `user_version`;
any failure rolls the copy back. Tests migrate every retained version of both
databases, carry version-4 rows through every data step and roll back foreign
key violations and failing statements.
Failed attempt: the first, uncommitted room-migrations extractor matched
`execSQL(connection, …)`, which the generated code never uses, so it dropped
every auto-migration statement and kept only spec bodies and foreign-key checks.
Its `--check` compared the extraction with itself and passed. Running the first
real migration exposed it. The extractor now matches `connection.execSQL` and
fails closed on any line it does not recognize.
Slice 16: `EhDB.importDB`. The source is copied to a scratch path, opened like
the live database (older versions migrate, an empty file is created), merged
DAO call by DAO call in the original order and deleted. Labels, downloads and
quick searches reuse the live core's planners from `eh_domain` by path (no new
packages; the lockfile gains one edge). The existing labels and gids come from
the current rows, which `DownloadManager`'s lists mirror; the JNI byte limits
are not reproduced. Tests cover the merge rules, older and empty backups, the
refusals, a failed copy, an unopenable backup, a planner refusal and a failing
download write that keeps earlier steps.
Slice 17: the framework's open steps from AOSP `SQLiteConnection` (identical
from API 26 to `main` for these): page size, `SQLITE_DEFAULT_AUTOVACUUM` for
files without pages, `journal_size_limit`, `wal_autocheckpoint` and
`android_metadata` (`AndroidSQLiteDriver` never sets
`NO_LOCALIZED_COLLATORS`). `writer::open` takes a `Platform` (journal mode,
`/data` block size, locale). They run after Room's plan, so refused copies stay
untouched. The ICU collators are not registered and `REINDEX LOCALIZED` is
skipped.
Open F1 gaps: read-only inspection still fails closed without identity; the ICU
collators; acting on invalidations (`LoadResult.Invalid`, re-running Flow queries) is
consumer work; the device run is not done.
C2 slice 1: `search_database.db` is owned by Rust. The search bar's
suggestions, record and delete and Privacy's clear call `SearchHistory`, which
reaches `ehviewer-storage` through five `eh_ffi` V1 JNI functions; Room's
`SearchDatabase` is no longer built (its classes stay for the KSP evidence
lanes until C9). The open takes what Android reads from the device: Room's
automatic journal mode (`isLowRamDevice`), the `/data` block size and the
default locale. An absent file is created with mode 0600 and Room's creation
runs on it; an existing Room file is validated or migrated.
`suggestions::suggestions` is the search bar's `isBlank` dispatch.
[ADR 0010](adr/0010-workspace-convergence.md) records the workspace decision:
path dependencies and two locks whose shared closure must match
(`scripts/check_shared_lock.py`). Aligning them moved `native/Cargo.lock` to
the shipped `serde`, `syn` 2, `proc-macro2`, `quote`, `memchr`, `smallvec`
and `unicode-ident`, and the shipped lock to `bitflags` 2.13.2 and `cc` 1.6.0.
Evidence: storage, `eh_ffi` and Kotlin decoder tests sharing CBOR goldens; a
host JNI smoke (file mode, page size, Unicode queries through modified UTF-8,
one writer per process); the JNI symbol manifest; app workspace tests, rustdoc
and Clippy; the native sweep and owner coverage; `assembleDefaultDebug`.
Failed attempt: the first smoke expected `σ` not to match `ΣΟ`; storage
implements Android's ICU `LIKE`, so the expectation was wrong.
`spotlessCheck` still fails on four files this slice did not format
(`MainActivity.kt`, `KtorExtensionsTest.kt`, `DatabaseMigrations.kt` and the
four-space `PrivacyScreen.kt`, where only an import changed). Gap in `9bb344cd0`
(slice 16) and the two commits after it: the `eh_domain` edge changed
`native/Cargo.toml` and `native/Cargo.lock` without re-running the secure-text
and preferences lanes, which pin both hashes, so both failed closed from then
on (reproduced on a clean checkout of `54e4a186c`). Only those two inputs had
drifted; this slice rebinds them and both lanes pass again.
Device run (arm64 phone, Android 15/API 35, debug build of `a14e77a8a` as the
separate `.debug` package, with the operator's approval): the first search-bar
open created `search_database.db` with mode 0600, `user_version` 2, Room's
identity, page size 4096, WAL, full auto-vacuum and `android_metadata`
`zh_CN`; records, recent and prefix suggestions, the delete dialog and
Privacy's clear all reached the file, and a restarted process reopened it.
Upgrade: the pre-C2 build (`54e4a186c`) let Room create the file and record
two queries (still in its WAL when the process was stopped); the new build
installed over it listed both newest first and appended a third. Room's file
had the same pragmas, metadata and identity as Rust's; Room leaves
`search_database.db.lck` and a 512-byte `-journal`, which stay. No crash
buffer entries. Both builds show "download location unavailable" on a fresh
install, so that is older than this slice; not investigated yet.
Not run: a release build and CI.
C2 slice 2: `eh.db` is owned by Rust. `EhDB` keeps its public API and
reaches `ehviewer-storage` through two `eh_ffi` V1 JNI functions
(`nativeOpenEhDatabaseV1`, and `nativeEhDatabaseCallV1`, which takes an op
code and CBOR arguments, at most 64 MiB); Room's `EhDatabase` is no longer
built (its classes stay for the KSP evidence lanes until C9). The open shares
`jvm/database_file.rs` and `DevicePlatform` with search history. After each
write op Kotlin takes the changed subscriptions from Rust's tracker and calls
them, as Room's `InvalidationTracker.refresh` does: the label and artist
download counts, the local-favorite count and reading progress are Flows over
those changes. `GalleryPagingSource` follows room-paging 2.8.4's
`CommonLimitOffsetImpl`, read from the pinned AAR with `javap`:
- It watches its tables from construction, on the database scope.
- Once the first load has completed, a change invalidates it.
- Later loads reuse the first load's count. Each one refreshes the tracker
  and answers `Invalid` when that refresh invalidated the source.
- Every exception becomes `LoadResult.Error`.
- The refresh key comes from Rust (op 403, the only op that runs without the
  lock).

Export writes the checkpointed, vacuumed copy into a temporary file and sends
it to the document. Import copies the document into a temporary file, merges
it in Rust with `tmp.db` as scratch, and hands the added labels and downloads
to `DownloadManager.adoptImported`, which replaces the two entry points the
Kotlin planners fed. Op 210 takes each download artist with its own GID, as
`EhDB` does.
Evidence:
- `eh_ffi` tests: op dispatch, and wire goldens shared with
  `EhDatabaseWireTest.kt`, including Rust's half floats and Kotlin's singles.
- A host JNI smoke covering refusal before open, mode 0600, page size, WAL,
  the tracker, paging, export and import (scratch removed), one writer per
  process, and the argument limit.
- The JNI symbol manifest; app workspace tests, rustdoc and Clippy;
  `:app:testDefaultDebugUnitTest`; Lint; `assembleDefaultDebug`.

Failed attempts: the first Kotlin artist argument did not have the Rust op's
shape. The first gate run failed Rustfmt and two pedantic Clippy lints in the
new tests; all three were fixed before the gates were rerun.
Device run (same phone, debug build of the working tree as the `.debug`
package, guest mode, with the operator's approval):
- Old database: the pre-C2 build (`54e4a186c`) let Room create `eh.db`
  (`user_version` 25, page size 4096, WAL, full auto-vacuum, `zh_CN`) with
  two history entries, a local favorite, a quick search, a filter and a
  download label.
- Upgrade: the new build, installed over it, showed all of them.
- Writes: a favorite added through Rust raised the count to 2 and was listed
  first. Deleting a history entry updated the open list in place, which shows
  the tracker invalidating the paging source. A new filter and label were
  written.
- Export through the system picker produced a valid copy: integrity check ok,
  Room's identity and version kept.
- Import: after removing a favorite (count 1), importing that copy brought it
  back (count 2) with no duplicated labels, filters or quick searches. As in
  the original import, galleries are `insertOrIgnore`, so the favorite slot
  written by the removal stays.
- Afterwards no `tmp.db` or temporary copy remained, and the crash buffer was
  empty. The exported file was deleted.

Not exercised on the device: reading progress (the reader did not advance
past the first page in guest mode) and downloads (the download location is
on shared storage).
Not run: a release build and CI.
After C2 slice 2 nothing called the Kotlin import planners, so the following
are removed: `BackupImportBridge`, `planDownloadImport`,
`planDownloadLabelImport` and `QuickSearchImportBridge` with their unit and
device tests; the JNI exports `nativePlanBackupImportV1` and
`nativePlanQuickSearchImportV1` with their manifest lines; and the backup
import host smoke with its CI step. `eh_domain::backup_import` and
`plan_quick_search_import` stay: `ehviewer-storage`'s import calls them,
and their Rust tests keep the goldens.

C3 slice 1: `ehviewer-preferences` now reads and writes DataStore files as the
shipped DataStore 1.2.1 does, so slice 2 can move `Settings` and the
`Remembered` store onto it without changing a byte. The previous codec
accepted a strict subset (entries sorted on write, strict UTF-8 values,
unknown fields kept and the document made read-only), and its file runtime
added a lock file and a directory sync that DataStore does not have. Both are
replaced; the behavior was read from the pinned AARs with `javap` and checked
against a JVM oracle:
- `preferences` follows `PreferencesSerializer` over protobuf-lite's stream
  parser. Entries keep their key's first position and the last value. Keys
  must be UTF-8; string values and set members are decoded with the JVM's
  replacement rules. Unknown fields are dropped, and an entry without a value
  is "Value not set.". The parser's tolerances are kept: a stray end-group tag
  ends the top-level message, a map entry or nested message may stop at the
  end of input before its limit, and unknown groups nest up to 99 deep where a
  message keeps them and 100 where a map entry skips them. Writing keeps
  insertion order. Equality is `MutablePreferences.equals` (all NaNs equal,
  ±0 different, sets unordered, byte arrays by content); it decides whether
  an update writes.
- `store::PreferencesFile` is `DataStoreImpl` over `FileStorage` in one
  process. A missing file reads as empty, and an equal update writes nothing.
  Otherwise `<file>.tmp` is written, synced and renamed, with no lock file
  and no directory sync. `DataStoreImpl.writeData` caches the new value
  after the scratch file is synced and before the rename. So a failure before
  the rename leaves the cache stale and the next access rereads the file, and
  a failed rename keeps the new value cached; Rust does the same.
  `migrate_shared_preferences` is `SharedPreferencesMigration.migrate` for
  all keys.
- `preference_lock`, its tests and the direct `rustix` dependency are
  removed. The lock keeps `rustix` 1.1.5 through other packages; only the
  edge went, and the shared-lock check passes. The `preferences` and
  `preference-lock` lanes bound the old bytes and are retired; their READMEs
  say so.
- New lane `native/parity/datastore-serializer`: `SerializerOracle.java`
  runs the pinned serializer classes and `verify.py` compares its 183 cases
  with the committed corpus, with every artifact and `classes.jar` pinned by
  SHA-256. A tampered corpus fails it.

Evidence:
- `tests/preferences.rs` replays all 183 cases: read result, entries,
  re-encoding, edits, equality and written bytes.
- `tests/store.rs` runs 8 tests on a real filesystem, including the failed
  scratch write and the failed rename.
- Owners `preferences.rs` (359/359 lines, 52/52 functions) and `store.rs`
  (92/93, 12/12) are added to the native coverage gate. The uncovered line is
  the error kind for a path without a parent directory (the root), which never
  gets past the read.
- The secure-text lane rebinds the changed `Cargo.toml` and `Cargo.lock`
  and passes.
- The full native sweep from `native/README.md` passes, including strict
  Clippy for the host and the three Android targets, with one exception: the
  room-migrations lane, which has failed since C2 slice 2 removed the `EhDB`
  Room registration it counts. The next commit repairs it.

Failed attempt: the first decoder required a nested message to reach its limit.
The oracle accepts one that ends at the end of input, so the check was removed
and three cases now pin that behavior.

Known differences and notes for slice 2:
- A string that is not UTF-8 and is longer than one MiB is `LimitExceeded`.
  The JVM writes only UTF-8, so its own files never contain one.
- protobuf writes a lone surrogate in a key, value or set member as `?`. The
  oracle wrote `6b3f` for `"k\uD800"`, so slice 2 must hand Rust the same
  bytes.

Not done: the application does not call the crate yet, so there was no device
run.
Not run: CI.

Repair, room-migrations lane: C2 slice 2 removed the Room registration in
`EhDB.kt` that the lane counted, and that slice did not re-run the native
sweep, so `--check` failed from `7b077c491` on; the C3 slice 1 sweep found it.
Rust now runs `Schema17to18` for both databases from the lane's data, so the
lane requires the class declaration instead, and the frozen hash of
`DatabaseMigrations.kt` still binds its body. A copy without the declaration
is rejected, and the lane passes again.

Repair, source layout: C3 slice 1 committed `preferences.rs` at 602
production lines, over the 600-line limit, after removing its baseline row;
the slice 2 sweep found it. protobuf-lite's stream reader and the writer's
encoding move unchanged to a private `datastore/wire.rs`, which joins the
coverage owners. `preferences.rs` keeps the types, equality and the
serializer rules: 132/132 lines and 30/30 functions; `wire.rs` 233/233 and
24/24. The layout check passes, and the 183 serializer cases replay as before.

C3 slice 2: `Settings` and the `Remembered` store run on
`ehviewer-preferences`; AndroidX `DataStoreImpl` no longer opens either file.
Kotlin keeps what DataStore does in memory, and Rust does the file work. The
port follows the published DataStore 1.2.1 sources (the sources jars of
`datastore-core-android`, `datastore-preferences-core-android`,
`datastore-android` and `datastore-preferences-android` from Google Maven),
checked against the `javap` reading of slice 1:
- `eh_ffi` `jvm/preferences.rs` keeps one `PreferencesFile` per path and
  exports `nativeReadPreferencesV1` (three modes: the locked read that fills
  Rust's cache, the read without the lock, and the read a write starts from),
  `nativeUpdatePreferencesV1` and `nativeInitializePreferencesV1`. Entries
  and outcomes are CBOR (status, message, version, entries), with goldens
  shared by both sides. The symbols are in the V1 manifest. The crate is a
  path dependency under ADR 0010 and a root of the shared-lock check.
- `PreferencesBridge.kt`'s `RustPreferencesDataStore` ports `DataStoreImpl`
  with a `SingleProcessCoordinator`:
  - The cache states and `tryUpdate` rule.
  - The write actor's order, and `NoValueDataState` for an update enqueued
    over data.
  - The nested-update check.
  - `readDataAndUpdateCache` with `tryLock`, so a read inside a transform
    cannot deadlock.
  - `transformAndWrite` from a fresh read of the file, with the transform in
    the caller's context. An update whose caller is cancelled still finishes
    once its transform has run.
  - Initialization, retried until it succeeds once: read, `shouldMigrate`,
    the legacy entries, a write without the cache, then `cleanUp`.
  - The version moves, so a failure before the rename leaves the cache stale
    and a failed rename publishes the new value.

  `AppPreferences.settings` keeps AndroidX's `SharedPreferencesMigration`
  for `shouldMigrate`, the legacy entries and `cleanUp`. Rust merges,
  compares and writes. The path is made canonical once, as
  `FileStorage.createConnection` does. `core/data` loses `getDateStore`
  and its Android actual.
- Found while porting: `transformAndWrite` and initialization read the file
  under the lock, not the cache (`readDataOrHandleCorruption(true)`), and
  the coordinator counts a version when a write begins, after the parent
  directories exist. Slice 1's `update(next)` compared against the cache and
  had no version. `PreferencesFile` now has these methods:
  - `read` (uncached).
  - `data` (the locked cached read).
  - `update(current, next)`.
  - `initialize(current, legacy)`, which writes without the cache, then
    caches.
  - `version` (`AtomicInt` wrapping).
- The signin baseline binds `Settings.kt`. It is rebound: only the hash and
  three line anchors move.

Evidence:
- Crate: `tests/store.rs` runs 10 tests, including updates that start from
  the file rather than the cache and the version after each failure. Owners:
  `store.rs` 111/112 lines and 15/15 functions; `preferences.rs` and
  `wire.rs` are fully covered.
- `eh_ffi`: 4 tests: the goldens, refusals (no read before a write, unknown
  mode, malformed or oversized entries), every mode and write on a scratch
  file, and the failure outcomes, including a failed rename that reports the
  cached value.
- Kotlin `PreferencesBridgeTest`: 7 tests.
  - Both goldens, and lone surrogates as `?`.
  - Over an in-memory model of the Rust file: a migration retried after a
    failed `cleanUp`, then served from the cache.
  - An equal update publishes nothing, and a nested update throws.
  - The stale cache after a failed scratch write is reread.
  - A failed rename publishes.
  - A corrupt file gives `CorruptionException("Value not set.")` for reads
    and updates until it is readable.
- Host JNI smoke `PreferencesJniSmoke.java` with its CI step, run on the
  host library.
- Gates passed:
  - The app gate set (naming, shared lock, rustfmt, Android and core Clippy,
    rustdoc, workspace tests, codec and WebP boundaries, JVM symbols, every
    host JNI smoke, codec coverage, `testDefaultDebugUnitTest`,
    instrumentation compile, `lintMarshmallowRelease`).
  - The native sweep.

Known differences:
- Strings reach Rust as protobuf writes them (`String.getBytes(UTF_8)`, so a
  lone surrogate becomes `?`). DataStore compares and caches the in-memory
  strings, while Rust compares the encoded ones. So a change that only
  replaces a stored `?` with a lone surrogate writes nothing and is not
  cached. Two set members that differ only in lone surrogates become one
  before the write.
- `PreferenceDataStore` freezes the transform's result, but `freeze` is
  internal, so `updateData` returns and caches a frozen copy. The
  application ignores the returned value.
- I/O failures are `IOException` with Rust's error-kind text, not
  `FileDiagnostics`' path message. `CorruptionException` has no protobuf
  cause.
- Not ported: the "multiple DataStores active for the same file" check
  (`AppPreferences` holds one store per file), and the collector
  notifications, which are empty for the single-process coordinator.

Device run, with the operator's permission. It used the debug package only,
installed over its data, on a physical arm64 phone:
- Before the install, the debug package had two files. The settings file held 14
  entries in 457 bytes; `Remembered` held two `byte[]` entries in 55 bytes.
  `ehviewer-preferences` and the pinned 1.2.1 `PreferencesSerializer` on the
  host JVM decode both files to the same keys, types, order and value hashes.
  Both re-encode them byte for byte.
- After the install and launch, the files are unchanged (same hash and mtime).
  The app shows the stored values that differ from the defaults:
  `show_tag_translations` is on (default off), and no sign-in screen appears
  (`need_sign_in` is false).
- Turning on `show_reading_progress` in the EH settings appends one entry. The
  new file is the old bytes followed by
  `0a1b0a15` "show_reading_progress" `12020801`. Both decoders agree on it,
  and both re-encode it unchanged. `Remembered` is untouched.
- After a force-stop and relaunch, the switch reads back as on. Turning it off
  rewrites the same 486 bytes, and only the last byte changes, `01` to `00`.
  No scratch file remains. Logcat shows no crash, and the process did not
  restart.
- Not exercised on the device: the `SharedPreferences` migration (the debug
  package has no legacy XML), a write to `Remembered`, and failure paths.

Not run: CI, a release build.
`./gradlew spotlessCheck` fails on four files this slice does not touch
(`DatabaseMigrations.kt`, `MainActivity.kt`, `PrivacyScreen.kt`,
`KtorExtensionsTest.kt`). The files it changes pass.

Repair, formatting: those four files are formatted one by one with
`spotlessApply -PspotlessIdeHook`. The changes are whitespace, line breaks
and trailing commas only; no string literal changes. `./gradlew
spotlessCheck` passes. The room-migrations lane binds `DatabaseMigrations.kt`
by SHA-256, so it is rebound with `export.py --write`. Only that hash
changed, and `--check` re-extracts all 21 KSP auto-migrations unchanged.

Process slip: the commit that split out `wire.rs` first picked up this slice's
staged deletion of `DataStorePreferences.android.kt`. It was amended before
anything was pushed, so the deletion lands in the slice 2 commit that needs it.

C3 slice 3: the backup half of C3. The original app has no settings backup.
Advanced's export and import, and About's backup before an update, copy
`eh.db` only, through `EhDB.exportDB` and `importDB`. Those run in Rust
(`EhDbOp.EXPORT` and `IMPORT`) since C2 slice 2, and neither DataStore file is
in any backup. The missing evidence was a round trip, so `tests/import.rs` now
does one:
- It exports a populated version-25 database with `backup::export` and imports
  the file into an empty database.
- Every table except the full-text index matches row for row. The test pins
  the nine table names and their row counts, so the comparison cannot pass
  on empty tables.
- In downloads, only the waiting and downloading entries change: they become
  none, as the original importer resets them.
- `Imported` lists the six downloads, oldest first, and both labels.

Evidence: `cargo test -p ehviewer-storage` passes (5 import tests), and so do
Clippy with `-D warnings` on the crate's targets, rustfmt and the source-layout
check.
Not run: the full native sweep (only a test file and docs change), CI, and
export or import on a device.

C3's completion evidence is now in place: byte-compatible preference files (slices
1 and 2, with the device run above) and backup round trips (this slice). Two
parts were not exercised on a device: the one-time `SharedPreferences`
migration, and export and import. The Android `SharedPreferences` read for that
migration stays in Kotlin, as an adapter.

C4 slice 1: `eh_net::cookie` parses and renders cookies as Ktor 3.5.0 does,
so slice 2 can move `EhCookieStore`'s policy to Rust without changing a
cookie. For each request the application's `HttpCookies` plugin parses the
`CookieManager` string and renders the `Cookie` header; for each response it
splits and parses every `Set-Cookie` header and renders each cookie again for
`CookieManager`. Ported from the pinned sources jars:
- `client`: `parseClientCookiesHeader`, `renderCookieHeader` and the
  plugin's joined header.
- `server`: `splitSetCookieHeader`, `parseServerSetCookieHeader` (its
  exceptions in Ktor's order, `Max-Age` through `Long.parseLong` and
  clamped) and `renderSetCookieHeader`.
- `codec`: the percent codec (UTF-16 indexes in messages), the four value
  encodings, and Kotlin's `isWhitespace` and `trim`; `base64`: Kotlin
  2.4.0's `Base64.Default` with its messages.
- `date`: `fromCookieToGmtDate` (the RFC 6265 parser, then the 11 HTTP
  formats) and `toHttpDate` over `GregorianCalendar`'s lenient fields,
  including Julian dates before 15 October 1582 and the wrap of the `long`
  millisecond count.
- Errors carry the JVM exception class and message for Kotlin to rethrow.

The oracle runs on the host JDK, and two Android libraries differ from it. The
port follows Android, as read from primary sources: ART's UTF-8 decoder
(`java_lang_StringFactory.cc`) emits one U+FFFD per maximal subpart, as
`from_utf8_lossy` does, where JDK 25 emits one per encoded surrogate; and
Android's regex is ICU, whose `\s` is Unicode `White_Space` where the JDK's
is ASCII (the pattern spells the set out, because regex-lite's `\s` is
ASCII). Two more differences are deliberate: a `URLDecodeException` message
that cuts a surrogate pair holds U+FFFD, and a date with a character above
U+00FF returns no date where Ktor's RFC 6265 lexer never returns. The replay
lists all 15 such cases and checks that each still differs from the oracle.

Finding for C3: `ehviewer-preferences` decodes preference strings with the
JDK's rule for encoded surrogates (its `jvm_utf8` lane is a JDK proof), but on
the device protobuf-lite's `new String(bytes, UTF_8)` runs ART's decoder.
Only an `ED A0`..`ED BF` sequence followed by a continuation byte decodes
differently. Not changed here; it is open for a later slice.

New lane `native/parity/ktor-cookies`: `Oracle.java` over `inputs.tsv` with
seven jars pinned by SHA-256; `verify.py` compares its 313 cases with
`crates/net/test_data/ktor_cookies.tsv` byte for byte.

Evidence:
- `verify.py`: 313 cases match (OpenJDK 25.0.5.1).
- Each module's tests replay the operations it owns; `cargo test -p eh_net`
  passes (202 tests, 10 of them cookie tests).
- `scripts/check_cookie_coverage.py` (new, and a CI step): six owners, each
  with only its own tests: `mod.rs` 49/49 lines, `base64.rs` 119/119,
  `client.rs` 32/32, `codec.rs` 114/114, `date.rs` 232/232 and
  `server.rs` 184/184, all functions.
- Clippy with `-D warnings` on `eh_net`'s targets (host and
  `aarch64-linux-android`) and rustfmt pass.
Not run: CI, Clippy for the other two Android targets, the app build and any
device run. Nothing calls the codec yet.

C4 slice 2: the application's cookie policy runs in Rust.
`eh_net::cookie::store` makes the decisions `EhCookieStore` and Ktor's
`HttpCookies` made, over `CookieManager` strings:
- Request: the `Cookie` header (the stored cookies, URI-encoded, plus `nw=1`
  for e-hentai.org), or none, which removes the header.
- Response: every `Set-Cookie` header is split and parsed first, then each
  cookie except `__utmp` is rendered for `CookieManager.setCookie`. A parse
  failure writes nothing. A rendering failure keeps the writes before it.
  Either way, Kotlin then throws the exception class and message Ktor threw.
- Capture: a `Cookie` header a request already carries is stored as `RAW`
  cookies. No request sets one today; it is ported so the plugin is complete.
- Site reads (signed in, member id, pass hash, `igneous`, `hath_perks` up to
  its first `-`, `cf_clearance`) and the header that clears `igneous`.

Android side:
- `EhCookieStore` moved from `core/data` into the app, next to the bridges,
  and now only makes the `CookieManager` calls.
- `EhCookies` replaces `HttpCookies` in the same three pipeline phases
  (request `State`, send `State`, receive `State`).
- `CookieManager` takes and returns strings, with no Ktor types.
- `eh_ffi` adds `nativeCookieStoreV1`: CBOR in, a CBOR envelope out as a
  byte array, with a 1 MiB request and 16 MiB response budget.

Spotless reformatted `Common.kt` and `UConfigScreen.kt` to two-space
indentation because they were touched. The SignIn baseline binds
`Settings.kt`, whose import line changed, so it was rebound: only that hash
changed, and its 30 tests pass.

Evidence:
- Rust: 9 store tests cover the cases above, the envelope, invalid requests and
  the CBOR goldens that Kotlin and the JNI smoke test share. `cargo test -p
  eh_net` passes (211 tests). `check_cookie_coverage.py` adds the owner
  `store.rs` (108/108 lines, 18/18 functions); all seven owners are at 100%.
- Host JNI smoke test (new, with a CI step): the real library returns the
  golden plans for a response with a rendering failure and for site reads, and
  throws for malformed and oversized requests. The JVM V1 symbol list matches
  the built library.
- Kotlin: `CookieStoreBridgeTest` (goldens, exception mapping, envelope
  checks) and `CookieStoreTest` (`CookieManager` calls and their order, writes
  before the throw), 8 tests. The full `:app:testDefaultDebugUnitTest` passes
  (431 tests), and so does `spotlessCheck`. The androidTest Kotlin compiles, and
  the arm64 debug APK builds and carries the new symbol.
- Clippy passes for the Rust core (all targets and features), `eh_ffi` with
  `jvm`, and `aarch64-linux-android` with all features. Rustdoc with
  `-D warnings` and rustfmt pass.
Not run: CI, a device run (it needs permission), the three-ABI APK and the
release build. Left for a separate cleanup: `core/data` still declares the
Ktor and OkHttp dependencies it no longer uses.

C4 slice 3: the client's request defaults are Rust decisions.
`eh_net::http_defaults` replaces what `ktor/Common.kt` set with Ktor's
`DefaultRequest`, a `UserAgent` plugin and `HttpTimeout`:
- Header edits for each request, in order: Chrome's `Accept` unless the
  request has one, `Accept-Language`, and the Chrome `User-Agent` for the
  `WebView` major version (desktop when "Desktop site" is on). A request's own
  `Accept-Language` stays first and the name moves to the end, as
  `DefaultRequest`'s KTOR-6946 step did; `User-Agent` is set in place, as
  `userAgent()` did. No request sets these headers today.
- The `User-Agent` `WebView` sends (always the mobile one).
- Timeouts: 10 s for the exchange and none for connect or socket; a
  speed-tracked transfer has none.

Android side:
- `EhRequestDefaults` applies the edits in the request pipeline's `Before`
  phase, where `DefaultRequest` ran, and replaces both plugins. Kotlin passes
  the `WebView` `versionName`, the setting, whether `Accept` is present and
  the request's `Accept-Language` values.
- `configureCommon` installs `HttpTimeout` with the planned client timeouts,
  and `SpeedTracker` gets the transfer's through `transferTimeout()`.
- `eh_ffi` adds `nativeHttpDefaultsV1` (64 KiB request, 1 MiB response).
- Redirects stay per call site: `getOriginalImageUrl` uses the
  no-redirect client. That choice moves with the `EhEngine` flows.

Evidence:
- Rust: 8 tests. `crates/net/test_data/http_defaults_wire.tsv` holds nine
  requests and Rust's envelope for each. The Rust test rebuilds the table, the
  Kotlin fake native call answers only requests whose bytes are in it, and the
  host JNI smoke test (new, with a CI step) checks every line against the real
  library. `scripts/check_http_coverage.py` (new, with a CI step) gates the
  owner at 79/79 lines and 7/7 functions. `cargo test -p eh_net` passes (219).
- Kotlin: `HttpDefaultsBridgeTest` (request encoding, plans, envelope checks)
  and `RequestDefaultsParityTest`, 8 tests in all. The parity test sends the
  same requests through the old plugin setup (copied from `d6efee3a7`) and
  through `EhRequestDefaults` with the Rust plans, into an engine that
  captures them. It compares every header in order and the timeouts, for:
  - a plain request and a desktop one;
  - requests with their own `Accept`, `Accept-Language` or `User-Agent`,
    including empty values;
  - a form post and a speed-tracked transfer.
- Full `:app:testDefaultDebugUnitTest` (439 tests), `spotlessCheck`, the
  androidTest compile and the arm64 debug APK (it carries the symbol) pass.
- Clippy (Rust core, `eh_ffi` with `jvm`, `aarch64-linux-android`), rustdoc,
  rustfmt and the JVM V1 symbol list pass. So do the lanes that bind source
  hashes (SignIn baseline, artwork, shared lock, Room delegate and migrations,
  parity unit tests).
Not covered: a request that sets `Accept-Language` under a spelling other
than `Accept-Language` would get the canonical spelling where
`DefaultRequest` kept the request's. Header names are case-insensitive and no
request sets it.
Not run: CI, a device run (it needs permission), the three-ABI APK and the
release build.

Device run of C4 slices 2 and 3 (2026-12-13, with the operator's approval for
this run):
- Setup: the arm64 debug APK from `23710ff53` was installed over
  `moe.tarsin.ehviewer.debug` on a 22127RK46C (Android 15, API 35, WebView
  156.0.8078.47). It used whichever engine the debug app's setting selects; the
  setting was not read.
- Cold start: `MainActivity` started (`am start -W`: 1410 ms).
- Network: the front gallery list loaded from e-hentai.org, thumbnails included
  (screenshot checked). Each request went through `EhCookies`,
  `EhRequestDefaults` and the planned `HttpTimeout`.
- Logs: the app's logcat shows two `EhRequest` requests and no exception or
  Rust failure; the crash buffer is empty. Cookie values were neither read nor
  shown.
- Not exercised: sign-in, the WebView `User-Agent` (no WebView was opened),
  the "Desktop site" setting, a speed-tracked download and `Set-Cookie`
  handling beyond what this list load received.

C4 slice 4: Rust plans the requests `EhEngine` still built itself.
`eh_net::exchange` plans 18 kinds, one per request: the method, URL,
`Referer`, `Origin`, form fields, whether to follow redirects, and how many
attempts to make. The kinds are:
- reads of a given URL: the list, detail, preview, favorites and reader pages,
  and the profile page;
- the multi-page viewer, the torrent and favorite-note popups, and the home,
  funds, news, forums and `uconfig.php` pages;
- sign-in and the quota reset;
- the original-image request, which does not follow redirects;
- the page read after a comment, at the response's `Location` or else the
  gallery URL.

The settings page plans two attempts on exhentai and one on e-hentai, as the
old retry did. The sign-in form marks the user name and password fields, and
Kotlin fills them, so credentials never reach Rust (the gallery API's
`apikey` already works this way). URLs that `EhUrl` got from
`gallery::request` come from the same code through `gallery_url`, which has
its own test.

Android side:
- `exchangeRequest` prepares a plan on the client that follows redirects or the
  one that does not, and `applyExchangePlan` sets what `ehRequest` set.
- `EhEngine` calls it for those 18 requests. The gallery API requests were
  already Rust plans, and parsing and failure handling are unchanged.
- `eh_ffi` adds `nativeExchangeV1` (1 MiB request, 4 MiB response).
- `EhUrl` loses the members only those requests used.
- The response decisions (the `bounce_login.php` check, the original image's
  `Location` outcome) and the torrent key's signed-in check stay in Kotlin
  for the next slice. So do `SpiderDen`, `EhTagDatabase` and `AppUpdater`'s
  requests, which belong to C6 to C8.

Evidence:
- Rust: 9 `exchange` tests and one `gallery_url` test.
  `crates/net/test_data/exchange_wire.tsv` holds 22 requests and Rust's
  envelopes. `check_http_coverage.py` adds the owner (94/94 lines, 7/7
  functions), and `gallery::request` stays at 288/288 and 23/23 under
  `check_p1_coverage.py`. `cargo test -p eh_net` passes (229).
- Host JNI smoke test (new, with a CI step): all 22 lines match the real
  library, and malformed and oversized requests throw. The symbol list
  matches.
- Kotlin: `ExchangeBridgeTest` (request encoding, plans, credential filling,
  envelope checks) and `ExchangeParityTest`, 6 tests. The parity test builds
  each of the 22 requests as `EhEngine` did before (copied from `eb7dba8ee`)
  and from the Rust plan, through an engine that captures them. It compares
  the method, URL, every header in order, the form and the redirect choice.
  The capture engine and the wire table reader are now shared test helpers.
- Full `:app:testDefaultDebugUnitTest` (445 tests), `spotlessCheck`, the
  androidTest compile and the arm64 debug APK pass.
- Clippy (Rust core, `eh_ffi` with `jvm`, `aarch64-linux-android`), rustdoc,
  rustfmt and the bound source lanes pass.
Not run: CI, a device run (it needs permission), the three-ABI APK and the
release build.

C4 slice 5: Rust makes the decisions `EhEngine` still made around its
exchanges. `eh_net::engine_decision` answers six kinds:
- `response`: a response whose final URL starts with `bounce_login.php` is
  `notLoggedIn`; any other is `parse`;
- `originalImage`: no `Location` is `missingLocation` (Kotlin reads the body
  and classifies it with `InsufficientGpException` as the cause, as before);
  a `Location` on the login bounce is `insufficientGp`; any other is
  returned;
- `torrentKey`: a member id means `fetch` with the `<id>x` prefix; no member
  id means `skip` and a null key;
- `archiveList`: only exhentai reads the GP funds;
- `favoriteCategory`: -1 and 0 to 9 are valid; anything else is invalid with
  the old `Invalid dstCat: <n>` message;
- `favoritePacing`: favorites added one by one start 1000 ms apart
  (FooIbar/EhViewer#1190).

Kotlin passes the facts Ktor gives it: `Url.segments.firstOrNull()` of the
final URL or of the `Location`. A `Location` that does not parse still throws
before Rust is asked, as before.

Android side:
- `EngineDecisionBridge.kt` has one helper per kind. Each refuses an outcome
  its call site cannot act on.
- `EhEngine` calls them from `fetchUsingAsByteBuffer`, `getOriginalImageUrl`,
  `getTorrentKey`, `getArchiveList`, both `modifyFavorites` and
  `addFavorites`. The `Url.isLogin` extension is gone.
- `eh_ffi` adds `nativeEngineDecisionV1` (64 KiB request, 1 MiB response).

Evidence:
- Rust: 8 `engine_decision` tests, including the case-sensitive bounce
  segment and the category bounds. `crates/net/test_data/engine_decision_wire.tsv`
  holds 14 requests and Rust's envelopes. `check_http_coverage.py` adds the
  owner (45/45 lines, 3/3 functions); `exchange` and `http_defaults` stay at
  100%. `cargo test -p eh_net` passes (237).
- Host JNI smoke test (new, with a CI step): all 14 lines match the real
  library, and malformed and oversized requests throw. The exchange and HTTP
  defaults smoke tests still pass, and the symbol list matches.
- Kotlin: `EngineDecisionBridgeTest` (5: request encoding, decisions, each
  helper, envelope checks, refused outcomes) and `EngineDecisionParityTest`
  (3). The parity test runs the old Kotlin checks (copied from `1f4de8e36`)
  and the Rust helpers on the same inputs, with segments that Ktor's `Url`
  computes from real URLs.
- Full `:app:testDefaultDebugUnitTest` (101 classes, 453 tests, 0 failures),
  `spotlessCheck`, the androidTest compile and the arm64 debug APK pass. The
  APK's `libehviewer.so` exports the three `bridge.http` symbols.
- Clippy (Rust core, `aarch64-linux-android`), rustdoc, rustfmt and the bound
  source lanes (SignIn baseline, artwork, shared lock, Room delegate and
  migrations, parity unit tests, naming) pass.
Not run: CI, a device run (it needs permission), the three-ABI APK and the
release build.

C4 slice 6: Rust makes the sign-in flow's decisions around the session
lifecycle. `eh_domain::session::sign_in` answers four kinds:
- `followUp`: the requests that follow a sign-in. They are the profile,
  `news.php` (for the `star` cookie), `uconfig.php` on e-hentai with a cookie
  flush, and `uconfig.php` on exhentai with a flush. The exhentai request is
  the probe: whether it succeeds picks the site, so its failure is not logged.
- `authentication`: the profile's display name wins over the name the password
  response gave; a successful probe selects exhentai, otherwise e-hentai.
- `webViewPage`: once the page stopped loading and no completion is in flight,
  a Cloudflare clearance turns "Desktop site" off and the identity cookies
  complete the sign-in.
- `avatarFailure`: only an HTTP 404 for the avatar refreshes the profile.

Android side:
- `postLogin` runs the planned steps at once through `followUpSignIn` and
  commits Rust's answer. As before, a failed step does not fail the sign-in.
- `SessionAuthentication.effectiveUsername` is gone; the controller stores the
  name Rust chose.
- `WebViewSignInScreen` passes the page state and the cookie store's findings.
  It now reads the cookie store on every loading change, not only on finished
  pages. `AvatarIcon` passes the failed response's status.
- `eh_ffi` adds `nativeSignInFlowV1` (64 KiB request, 1 MiB response).
- `SignInScreen`'s form checks stay in Kotlin for C5, where the screen's state
  moves to `native/crates/ehviewer-signin`'s state machine. The SignIn
  baseline (`SUPPORTED_KOTLIN`), `material-source.json` and the secure-text
  binding bind that file by hash and line, so it will be rebound once, with
  review. A first version of this slice moved the checks, found those
  bindings, and was reverted.

Evidence:
- Rust: 7 `session::sign_in` tests. `crates/domain/test_data/sign_in_flow_wire.tsv`
  holds 14 requests and Rust's envelopes. `check_http_coverage.py` adds the
  owner (60/60 lines, 5/5 functions); the other three owners stay at 100%.
  `cargo test -p eh_domain -p eh_net --lib` passes (252 and 237).
- Host JNI smoke test (new, with a CI step): all 14 lines match the real
  library, and malformed and oversized requests throw. The engine decision and
  exchange smoke tests still pass, and the symbol list matches.
- Kotlin: `SignInFlowBridgeTest` (5) and `SignInFlowParityTest` (4). The parity
  test checks the following against the old Kotlin (copied from `446803a43`):
  - the planned requests and flushes;
  - `followUpSignIn`: steps run at once, profile and probe failures commit
    what the old flow committed, and cancellation propagates;
  - every page state in the table;
  - the avatar check, with coil's `HttpException`.
  `SessionControllerTest` now passes the chosen name. `WireTable` reads
  `domain` tables too.
- Full `:app:testDefaultDebugUnitTest` (103 classes, 462 tests, 0 failures),
  `spotlessCheck`, the androidTest compile and the arm64 debug APK pass. The
  APK exports `nativeSignInFlowV1`.
- Clippy (Rust core, `aarch64-linux-android`), rustdoc and rustfmt pass. So do
  the bound source lanes: SignIn baseline, artwork, shared lock, Room delegate
  and migrations, parity unit tests, naming and the secure-text binding's unit
  tests (24). `check_source.py`, which needs the Gradle cache, was not run;
  none of its inputs changed.
Not run: CI, a device run (it needs permission), the three-ABI APK and the
release build.

C4 slice 7: the session policies run only in Rust. Kotlin used to rebuild
every Rust session decision and reject one that differed:
- `SessionPolicyBridge.expectedDecision` copied the failed-response
  precedence;
- `SessionLifecycleBridge.expectedPlan` copied the restore, sign-in, guest and
  sign-out transitions.

Both copies are gone. The bridges now check only the envelope and the tagged
unions' shapes.

The failed-response snapshot now carries raw facts, and Rust classifies them:
- the request host (exhentai.org selects the Sad Panda message);
- the `cf-mitigated` header (`challenge` is a Cloudflare challenge);
- the HTTP status (200 to 299 is a success).

`EhEngine` no longer skips decoding a domain error when it sees a challenge or
an empty body: Rust's precedence puts both first. Lifecycle requests now omit
an unknown user name, as Kotlin always did; the golden fixtures are unchanged.

Evidence:
- Rust: `session` tests cover the derived facts: the exact `challenge` value,
  exact hosts, and statuses 100 to 503.
  `crates/domain/test_data/session_policy_wire.tsv` (12 cases) and
  `session_lifecycle_wire.tsv` (15 cases: every restore combination, sign-in
  with and without a name or cookies, guest, sign-out) hold Rust's answers.
  `check_http_coverage.py` adds both owners (229/230 and 309/310 lines, 12/12
  and 16/16 functions). `cargo test -p eh_domain -p eh_net --lib` passes (254
  and 237).
- Host JNI smoke tests (new, one CI step): every line of both tables matches
  the real library through the direct-buffer calls, and a malformed request
  throws. The symbol list matches.
- Kotlin: `SessionPolicyBridgeTest` and `SessionLifecycleBridgeTest` (7 each)
  check the golden fixtures, the table encodings, Rust's decisions and the
  envelope rules. `SessionPolicyParityTest` (2) runs the removed Kotlin
  derivation and decisions (copied from `ac86414c1`) against Rust's answers.
  The controller tests' planner, now `CanonicalSessionPlan.kt`, is that
  removed Kotlin plan, so the parity test also holds the test double to Rust.
- Full `:app:testDefaultDebugUnitTest` (104 classes, 465 tests, 0 failures),
  `spotlessCheck`, the androidTest compile and the arm64 debug APK pass.
- Clippy (Rust core, `aarch64-linux-android`), rustdoc, rustfmt and the bound
  source lanes pass.
Not run: CI, a device run (it needs permission), the three-ABI APK and the
release build.

Device run of C4 slices 4 to 7 (2026-12-13, with the operator's approval for
this run):
- Setup: the arm64 debug APK built for slice 7 (the code at `513fed269`) was
  installed over `moe.tarsin.ehviewer.debug` on the 22127RK46C (Android 15,
  API 35). It used whichever engine the debug app's setting selects; the
  setting was not read.
- Cold start: `MainActivity` started (`am start -W`: 1376 ms).
- Network: the front gallery list loaded from e-hentai.org with thumbnails.
  The first gallery's detail page loaded with its information, translated tags
  and comments (screenshots checked). These went through the Rust exchange
  plans, `EhRequestDefaults` and the `response` decision.
- Logs: the app's logcat (pid 23619) shows three `EhRequest` requests. It has
  no app exception, Rust failure, `NotLoggedInException` or
  `InsufficientGpException`. Its error lines come from system components
  (Zygote, FramePredict, ContentCatcher, LB). The crash buffer is empty.
  Cookie values were neither read nor shown. The debug app was left running.
- Not exercised: sign-in and its follow-up requests, the `WebView` sign-in
  page, an avatar failure, a login bounce, the original-image, torrent,
  archive and favorites requests, and any failed response that reaches the
  session policy.

C5 screenshot gate (2026-12-13): the operator chose Roborazzi over device
screenshots for the "unchanged screenshots/interactions" gate ADR 0009 asks the
first screen slice to select.
- Tooling: Roborazzi 1.81.0 on Robolectric 4.18.1, SDK 36 with native graphics.
  `gradle.properties` sets `roborazzi.test.verify=true`, so every
  `:app:testDefaultDebugUnitTest` run compares each capture with its committed
  baseline, and any changed pixel fails (`changeThreshold = 0`).
- `SignInScreenScreenshotTest` renders the unchanged `SignInScreen`
  destination. It cannot run under `MainActivity`, which needs the native
  library, so the harness gives it what `setMD3Content` and `MainActivity`
  provide: the dialog state, snackbar host, window size class and shared
  transition scope. `EhTheme` reads `Settings` through the native library, so
  the harness builds the same `MaterialTheme` with the Android 12+ wallpaper
  colors. A constructed, never-created `MainActivity` is the `LocalContext`
  that `Screen` looks for.
- Ten baselines (`app/src/test/screenshots/signin/`) were recorded from the
  code at `a08b9a9f8`, before any C5 change. Compact (411×891 dp): initial,
  each error, the sticky errors (username cleared after the password error),
  password hidden, visible, and hidden again. Expanded (960×600 dp): initial,
  sticky errors, password visible. Focus is cleared before each capture, and
  the clock passes the secure field's reveal of the last typed character.
- Checks: recording twice gave byte-identical images; swapping one baseline
  for another failed verification; the restored set passed.
- Limits: the sign-in request, its spinner and failure dialog, and guest mode
  need the session controller and the native library, so these baselines do
  not cover them. The theme stands in for `EhTheme`. Images are rendered by
  Robolectric, not a device. CI has not run the gate, so whether another
  machine renders the same pixels is not yet known.

C5 slice 1: the sign-in screen's state runs in Rust. `SignInScreen.kt` kept
four flags, its job and the form's checks; now it renders the view Rust
returns and runs Rust's effects.
- Reducer: `ehviewer-signin::state` (the original screen's reducer, unchanged
  in behavior) gains `LoginState::parts`, `from_parts` (which rejects a
  running job whose identity is zero or was never issued) and `restored`,
  plus `JobId::new`/`get`. A recreated screen keeps its flags and drops its
  job, as the original's `rememberSaveable` flags and `remember`ed job did.
- Contract: `eh_domain::screen::sign_in` (V1, module `signInScreen`). Each
  answer is the next state as opaque CBOR bytes, the view and the ordered
  effects. Requests carry only the fields their action reads. Field text
  never crosses; a submission says whether each field is empty, untrimmed.
  Edits are not sent: the reducer ignores them, so errors stay until the next
  submission, as before.
- Android: `SignInScreenModel` keeps the bytes and saves them with
  `rememberSaveable`. Its `Saver` sends `restore` on recreation.
  `SignInController` runs the effects: clear focus; the sign-in job (begin a
  session attempt, `EhEngine.signIn` with the fields' text, `postLogin`);
  guest mode; the failure dialog with the error it kept; the browser; and
  navigation. It reports how each job ended, cancellation included.
- Evidence: `screen::sign_in` tests (11) and
  `crates/domain/test_data/sign_in_screen_wire.tsv` (23 cases: the action
  sequences the Kotlin tests send, and two rejections).
  `check_screen_coverage.py` (new, CI step): 126/126 lines, 11/11
  functions. Reducer coverage: `state/mod.rs` 100% lines and functions,
  `layout/mod.rs` 99.78% and 100%. Host JNI smoke (new CI step): 23 cases, a
  malformed and an oversized request. The symbol list matches.
- Unchanged pixels and interactions: the ten baselines from the screenshot
  gate pass unchanged with the new code, which now reaches Rust's answers
  through the wire table (any action the table lacks would fail).
  `SignInControllerTest` (9) covers what the images cannot: accepted,
  obsolete, failed and cancelled sign-ins, a second submission or guest mode
  while busy, busy through the failure dialog, guest mode, the links and
  recreation. `SignInScreenBridgeTest` (4) checks that Kotlin encodes every
  table request as Rust does, the rejections and the effect shapes.
- Evidence rebound after review: `SUPPORTED_KOTLIN` and the regenerated
  `baseline.json`. In `baseline.json`, only line numbers, the dialog text's
  indentation (the same text after `trimIndent`) and the source hashes
  changed, and an `implementation` note was added. The parity tests now read
  the check order from the reducer and the untrimmed emptiness from the
  Kotlin call. `material-source.json` line ranges moved: fields 128–185,
  compact 187–273, expanded and spinner 274–379; their contracts still hold.
  The secure-text binding now pins the new `SignInScreen.kt`,
  `material-source.json` and `native/Cargo.lock` (`eh_domain` depends on
  `ehviewer-signin`); `check_source.py` passes. The `ui-parity.md` anchor
  moved. The shared-lock check adds `ehviewer-signin` as a root.
- Failed gate: `c3fabb275` (the screenshot gate) left the SignIn baseline
  lane failing. `baseline.json` pins the hash of `gradle/libs.versions.toml`,
  which that commit changed, and the lane was not run before committing.
  This commit regenerates the baseline.
- First attempt: a bridge test sent `restore` for a fresh state, which the
  wire table does not answer; the test now leaves recreation to the
  controller test.

C5 slice 2 baselines: the progress screen (`ProgressScreen.kt`), recorded
before its state moves.
- `ProgressScreenScreenshotTest` renders the unchanged destination. Five
  baselines (`app/src/test/screenshots/progress/`): each argument check that
  fails (gid −1, token `invalid`, page −1), a click on the error (which checks
  again and shows the same error), and the gid check on the expanded window.
- The SignIn harness moved to `ScreenshotHost`, shared by both gates. The ten
  SignIn baselines pass unchanged with it.
- Checks: verifying twice passed; swapping a baseline for another failed
  verification; the restored set passed.
- Limits: with valid arguments the original asks `EhEngine` for the token,
  which a host test cannot answer, so the spinner and a request's failure have
  no baseline from the unchanged screen.

C5 slice 2: the progress screen's state runs in Rust. `ProgressScreen.kt`
kept a saved `error` string and a `LaunchedEffect` that checked the link and
asked `EhEngine` for the token; now it renders the view Rust returns and runs
Rust's effects.
- Contract: `eh_domain::screen::progress` (V1, module `progressScreen`),
  the slice 1 pattern. The state holds the link, the error text and whether
  it shows, whether the screen's effect started, and the running job.
  `launched` stands for the original's effect starting: the screen sends it
  once from a `LaunchedEffect` each time it enters the composition, and
  `restore` clears it with the job. `retry` is the click on the error.
  Kotlin sends each text with whether `isBlank` holds for it, so the original's
  split (an empty error runs the check, a blank one shows the spinner) stays
  Kotlin's definition of blank: a request failing with blank text keeps the
  spinner, and with empty text asks again only after recreation. The text an
  invalid link shows comes with each `launched` and `retry`, as the original
  read it from the current composition.
- Android: `ProgressScreenModel` keeps the bytes (`rememberSaveable`,
  `restore` on recreation). `ProgressController` runs the request in the
  screen's composition scope, where the effect ran, describes a failure with
  `displayString` and opens the gallery with the token it got. It reports
  how each request ended, cancellation included.
  `LocalGalleryTokenRequest` lets tests replace `EhEngine.getGalleryToken`.
- Evidence: `screen::progress` tests (11) and
  `crates/domain/test_data/progress_screen_wire.tsv` (26 cases).
  `check_screen_coverage.py` now gates both owners: progress 112/112 lines,
  11/11 functions. Host JNI smoke (new CI step): 26 cases, a malformed and an
  oversized (256 KiB + 1) request. The symbol list matches.
- Unchanged pixels and interactions: the five baselines recorded before the
  move pass unchanged. Four baselines were recorded after the move with a fake
  request, which the original could not use: the spinner, a failure, a click
  on it that asks again, and the failure on the expanded window. They gate
  later changes, not this one. `ProgressControllerTest` (8) covers each
  outcome, blank and empty failures, cancellation and recreation;
  `ProgressScreenBridgeTest` (4) the encoding, rejections and contract checks.
- Checks: full unit tests (110 classes, 509 tests, 0 failures),
  `spotlessCheck`, Rust fmt, clippy (core and Android), rustdoc, the native
  workspace check, every bound lane, the androidTest compile and the arm64 APK,
  whose `libehviewer.so` exports `nativeProgressScreenV1`.
- Not run: CI, and `GalleryNavigationAppLinkDeviceTest` (which renders this
  screen's page −1 error through the real library), which needs a device run.
- First attempt: the reducer let a second `launched` in the same composition
  ask again after an empty failure; the original's effect does not rerun when
  its key stays empty. The state now records that the effect started.

C5 slice 3 baselines: the image search screen (`ImageSearchScreen.kt`),
recorded before its state moves.
- `ScreenshotHost` gained `MainActivity`'s snackbar host and the padding it
  gives floating buttons (`LocalSnackBarFabPadding`), which the screen's
  search button needs. The SignIn and progress baselines pass unchanged.
- Four baselines (`app/src/test/screenshots/imagesearch/`): the empty screen
  and the search button without an image (a snackbar, with the button lifted
  above it), compact and expanded.
- Checks: verifying again passed.
- Limits: picking an image needs the system photo picker, and the search hashes
  the picked file, so neither has a baseline.

C5 slice 3: the image search screen's state runs in Rust.
`ImageSearchScreen.kt` kept the picked image's `Uri` with
`rememberSaveable` and chose, on the search button, between the snackbar and
a search; now it renders the view Rust returns and runs Rust's effects.
- Contract: `eh_domain::screen::image_search` (V1, module
  `imageSearchScreen`), the slice 1 pattern. The state is the image's `Uri`
  text. `selectImage` asks for the picker, and `imagePicked` keeps what it
  returned, so a picker closed without a choice clears the image, as the
  original assigned the picker's result. `search` answers with the snackbar
  or a search with the image. `restore` keeps the image.
- Android: `ImageSearchScreenModel` keeps the bytes; `ImageSearchController`
  runs the picker in the screen's scope, shows the snackbar and searches with
  the image's hash, each launched as the original launched it. The view's
  text becomes a `Uri` again with `toUri`.
- Evidence: `screen::image_search` tests (5) and
  `crates/domain/test_data/image_search_screen_wire.tsv` (11 cases).
  Coverage: 31/31 lines, 3/3 functions. Host JNI smoke (new CI step): 11
  cases, a malformed and an oversized (64 KiB + 1) request.
- Unchanged pixels and interactions: the four baselines recorded before the
  move pass unchanged. `ImageSearchControllerTest` (3) covers picking,
  a closed picker, the search and recreation; `ImageSearchScreenBridgeTest`
  (4) the encoding, rejections and effect shapes.
- Checks: full unit tests (113 classes, 520 tests, 0 failures),
  `spotlessCheck`, Rust fmt, clippy (core and Android), rustdoc, the native
  workspace check, every bound lane, the androidTest compile and the arm64 APK
  (its `libehviewer.so` exports the three screen calls). Not run: CI and a
  device run.
- First attempts: the controller test sent a selection after recreation that
  the wire table lacked, so the table's chain gained that step; and
  `CompletableDeferred(null)` made a deferred with no parent rather than one
  completed with `null`.

C5 test infrastructure: Robolectric tests load the host build of the Rust
library.
- `app/build.gradle.kts`: `linkHostRustLibrary` runs `cargo build --package
  ehviewer_rust --features jvm` and links `build/host-rust/libehviewer.so`, as
  the host JNI smoke steps do. Every unit test task depends on it, takes the
  library as an input, and has it on `java.library.path`. Cargo decides what to
  rebuild, so the task always runs.
- `HostAppContext` (a test rule) gives a test the `appCtx` that App Startup
  sets on a device. With both, `Settings` reads and writes its DataStore file
  through Rust in a host test. Most C5 screens read `Settings` while
  composing, so this unblocks their screenshot gates.
- `HostRustLibraryTest` (2) writes and reads a preference through Rust in two
  tests of one sandbox: `Settings` and Rust's cache outlive a test, so each
  test writes what it reads.

C5 slice 4 baselines: the app lock (`SecurityScreen.kt`), recorded before
its state moves.
- `SecurityScreenScreenshotTest` renders the unchanged lock over a stand-in for
  the screen it hides, with the `zIndex` `MainActivity` gives it, reading
  `Settings` through the host library. Three baselines
  (`app/src/test/screenshots/security/`): enabled, a new lock covers the screen
  (compact and expanded); disabled, the screen shows.
- Checks: verifying again passed.
- Limits: unlocking needs the system's biometric prompt, and relocking needs
  the activity paused and resumed past the delay, so neither has a baseline.

C5 test infrastructure fix: tests that reach Rust share one Robolectric
sandbox.
- Failure: `508f86c5e` ran only `SecurityScreenScreenshotTest` before it was
  committed. With the full suite, `HostRustLibraryTest` failed with
  `UnsatisfiedLinkError` (the library was already loaded in another class
  loader). The JVM lets one class loader load a native library, and
  Robolectric gives each configuration, here legacy and native graphics, its
  own sandbox and class loader.
- Fix: `HostRustLibraryTest` runs on SDK 36 with native graphics, as the
  screenshot gates do, so every test that reaches Rust shares one sandbox.
  `HostAppContext` fails a test in another configuration with a message that
  says why; `HostRustSandboxTest` (2) checks that it refuses legacy graphics
  and SDK 35.
- Checks: full unit tests (116 classes, 527 tests, 0 failures),
  `spotlessCheck` and every bound lane.

C5 slice 4: the app lock's state runs in Rust. `SecurityScreen.kt` kept
three values in `remember`: whether the lock is closed, whether an
authentication runs and when the app was last left open. Now Rust keeps them
and decides; the composable reports what happened and runs Rust's effects.
- Contract: `eh_domain::screen::security` (V1, module `securityScreen`), the
  slice 1 pattern without `restore`: the bytes stay in `remember`, as the
  original's values did, so a recreated activity starts a new lock. `start`
  closes the lock when the preference is enabled and notes the time.
  `resumed` closes it when the preference is enabled and longer than the
  delay has passed since the app was left; `paused` notes that time only
  while the lock is open. `windowFocused` starts one authentication at a
  time; `authenticationFinished` opens the lock or reports the error. Rust
  reads no clock: Kotlin sends `System.nanoTime`, the clock of the original's
  `TimeSource.Monotonic`, and Rust compares the elapsed time with the delay
  exactly, as `Duration` does. A focus report that arrives after the lock
  opened starts nothing; the original only collected focus while locked.
- Android: `SecurityScreenModel` keeps the bytes; `SecurityController` sends
  the lifecycle, focus and authentication facts and runs the system prompt and
  `onError`. Each composition builds its controller with that composition's
  title, launcher and `onError`, the values the original's closures captured.
- Evidence: `screen::security` tests (9) and
  `crates/domain/test_data/security_screen_wire.tsv` (17 cases). Coverage:
  61/61 lines, 5/5 functions. Host JNI smoke (new CI step): 17 cases, a
  malformed and an oversized (1 KiB + 1) request.
- Unchanged pixels and interactions: the three baselines recorded before the
  move pass unchanged. Two new screenshot tests pause and resume the activity
  through Rust and the host library, and compare against those baselines: a
  lock enabled while the app is away closes when it returns after the delay
  (`compact_locked`) and stays open when it returns sooner
  (`compact_disabled`). Making the first wait shorter than the delay failed
  it, as expected. `SecurityControllerTest` (3) covers authentications,
  failures, the delay and the preference; `SecurityScreenBridgeTest` (4) the
  encoding, rejections and contract checks.
- Checks: full unit tests (118 classes, 536 tests, 0 failures),
  `spotlessCheck`, Rust fmt, clippy (core and Android), rustdoc, the native
  workspace check, the four screen smoke tests, every bound lane, the
  androidTest compile and the arm64 APK (its `libehviewer.so` exports the
  four screen calls). Not run: CI and a device run, so the system prompt and
  a real pause past the delay are unverified on Android.
- First attempt: the bridge test expected an envelope with neither payload nor
  error to fail the contract check, but the envelope decoder refuses it first.

C5 slice 5 baselines: the `WebView` sign-in screen (`WebViewSignInScreen.kt`),
recorded before its state moves.
- `HostAppContext` also loads the host library, as `EhApplication` does on a
  device: the session reads the cookie store through Rust before anything
  reads `Settings`, which loaded it until now.
- `WebViewSignInScreenScreenshotTest` renders the unchanged screen with the
  real session controller through the host library, and a `WebView` version
  set on Robolectric's `WebView`, which has none. Two baselines
  (`app/src/test/screenshots/webviewsignin/`, compact and expanded) once the
  sign-in attempt began.
- Robolectric's `WebView` draws nothing, so the baselines show only the
  surface. Each test also checks what the pixels cannot: the `WebView` is in
  the view tree, it loaded the sign-in URL, JavaScript is on, and its
  `User-Agent` is the mobile one Rust plans for that version.
- Limits: the sign-in page, its loading states and the completion need a real
  `WebView` and the site, so they have no baseline.
- Checks: verifying again passed; full unit tests (119 classes, 538 tests, 0
  failures), `spotlessCheck` and every bound lane.

C5 slice 5: the `WebView` sign-in screen's state runs in Rust.
`WebViewSignInScreen.kt` kept the session attempt (whose presence showed the
`WebView`) and whether a completion was in flight in `remember`, asked Rust
what each page meant (`signInFlow`'s `webViewPage`) and ran the steps in a
`LaunchedEffect`. Now Rust keeps the phase and decides every step.
- Contract: `eh_domain::screen::web_view_sign_in` (V1, module
  `webViewSignInScreen`), the slice 4 pattern: the bytes stay in `remember`.
  `launched` begins the attempt, `attemptBegun` shows the `WebView` and
  watches the pages, a finished `pageChanged` turns "Desktop site" off on a
  Cloudflare clearance and completes the sign-in on the identity cookies,
  once. `signInFinished` destroys the `WebView` and, unless the sign-in
  committed, leaves the screen. An action in a phase that does not expect it
  changes nothing.
- The page decision moved here, so `signInFlow` lost `webViewPage` and its
  four request and two plan fields on both sides; its wire table keeps its
  other eight cases, with the same request bytes, and its smoke test counts
  eight. The legacy parity check of the page decision moved to
  `WebViewSignInControllerTest`, including a page during a completion.
- Android: `WebViewSignInController` keeps the attempt's token, sends each
  loading state with the cookie store's facts, waits for the completion
  inside the watch as the original did, logs a failure before reporting it,
  and reports a cancelled completion. `LocalWebViewSignInSession` lets tests
  replace the session controller and the follow-up.
- Evidence: `screen::web_view_sign_in` tests (6) and
  `crates/domain/test_data/web_view_sign_in_screen_wire.tsv` (17 cases).
  Coverage: 51/51 lines, 3/3 functions. Host JNI smoke (new CI step): 17
  cases, a malformed and an oversized (1 KiB + 1) request.
- Unchanged pixels and interactions: the two baselines recorded before the
  move, with their `WebView` checks, pass unchanged with the real session.
  `WebViewSignInControllerTest` (5) covers a committed, superseded, failed
  and cancelled completion and the parity check;
  `WebViewSignInScreenBridgeTest` (4) the encoding, rejections and contract
  checks.
- Checks: full unit tests (121 classes, 546 tests, 0 failures),
  `spotlessCheck`, Rust fmt, clippy (core and Android), rustdoc, the native
  workspace check, the screen and sign-in flow smoke tests, every bound lane,
  the androidTest compile and the arm64 APK (its `libehviewer.so` exports
  the five screen calls). Not run: CI and a device run, so the real sign-in
  page, Cloudflare and the follow-up requests are unverified here.

C5 slice 6 baselines: the filter screen (`FilterScreen.kt`), recorded before
its state moves.
- `FilterScreenScreenshotTest` renders the unchanged screen with the real
  `EhFilter` and `EhDB` through the host library. Each test stores the
  filters it shows and removes every stored filter afterwards, as the sandbox
  and its `eh.db` outlive a test.
- Eight baselines (`app/src/test/screenshots/filter/`): the empty list, a list
  with a disabled filter (compact and expanded), the help dialog, the add dialog,
  its empty-text and existing-text errors, and the delete confirmation.
- The add dialog over the empty list shows the top of the empty-state icon,
  dimmed by the scrim; that is the screen, not Robolectric.
- Limits: the type menu, the toggle and the add or delete themselves have no
  baseline; the state slice checks them in Rust and in a controller test.
- First attempt: the delete confirmation clicked a node by its index, but rows
  come before the top bar in the tree, so it toggled the second filter and the
  baseline showed no dialog. The test now clicks the delete button inside the
  row with the filter's text.
- Checks: verifying again passed; full unit tests (122 classes, 554 tests, 0
  failures), `spotlessCheck` and every bound lane.

C5 slice 6: the filter screen's state runs in Rust. `FilterScreen.kt` grouped
the store's filters by mode in `remember`, kept the add dialog's error in the
dialog and ran each store step from a tap. Now Rust keeps the filters, the
dialog's error and the add in flight, and decides every step.
- Contract: `eh_domain::screen::filter` (V1, module `filterScreen`), the
  slice 4 pattern: the bytes stay in `remember`. `launched` loads the store;
  `filtersLoaded` shows the modes that hold a filter, in their order, or the
  tip. `addTapped` opens the dialog; a blank submission sets its error, any
  other stores the filter, and the store's answer closes the dialog and
  appends the filter, or says the store holds that text for that mode. A tap
  on a row stores the flipped filter; the delete button asks, then deletes.
  A request may hold 4 MiB, as the state carries every filter.
- Two cases the original did not survive: a second submission while one is
  stored (after which it could resume its dialog twice) is ignored; a filter
  stored before the list loaded (which it appended to a list not yet there)
  joins the list when it loads, once.
- Android: `FilterController` runs the store through `FilterStore`
  (`EhFilter`, whose steps go on if the screen leaves), keeps the store's
  filter objects by id, shows the add dialog through the dialog host as
  before and closes it when Rust says; a dismissal it did not cause is
  reported. The help dialog, which keeps nothing, stays in Compose.
- Tests: Rust (11; a wire table of 24 cases; coverage 162/162 lines, 15/15
  functions), `FilterScreenBridgeTest` (4) and `FilterControllerTest` (9,
  including the original grouping against Rust's). The eight baselines
  recorded before the move pass unchanged with the real store through the
  host library, and three new tests without a capture check what `eh.db`
  holds after adding, switching and a confirmed deletion. A negative check
  (the empty-text error showing the duplicate message) failed as expected.
  Adds the JNI transport and symbol, a host JNI smoke step and a coverage
  owner.
- Found while testing: `EhFilter` loads its list and stores filters on one
  thread, but the load suspends, so a filter stored while the first load
  runs can appear in the list twice; the original screen then crashed on a
  duplicate key, and Rust refuses the list. The app loads the list long
  before (the gallery list filters with it); the screenshot test now loads it
  before storing. Not fixed here; a follow-up.
- Checks: full unit tests (124 classes, 570 tests, 0 failures),
  `spotlessCheck`, every bound lane, core and Android clippy, rustdoc, the
  native workspace check, the format check, the symbol list, the six screen
  smoke tests and an `arm64-v8a` APK that exports the new symbol. Not run: CI
  and a device run.

C5 slice 7 baselines: the history screen (`HistoryScreen.kt`), recorded
before its state moves.
- `HistoryScreenScreenshotTest` renders the unchanged screen with the real
  `eh.db` history and its paging through the host library. Each test stores
  the galleries it shows, a few milliseconds apart as the store times visits
  in milliseconds, and clears the history and the recorded searches
  afterwards.
- `FakeImageLoader` (new, shared by later list screens) answers every Coil
  request with the same gray cover, so thumbnails render without the network.
  The thumbnails read the downloads, which the app loads off the main thread
  at start; the test loads them the same way first.
- Eight baselines (`app/src/test/screenshots/history/`): empty, three
  galleries (compact and expanded), the clear-all confirmation and the list
  once cleared, a search that matches one gallery and one that matches none,
  and the list after a swipe deleted a gallery. The cleared and swiped tests
  also check what the history holds.
- A confirmation left open when a test ended kept the next test's list from
  ever showing (the cause is not established; Robolectric may keep the
  dialog's window). Each test closes the dialogs it opens.
- Limits: the search bar's suggestions (its own slice), opening a gallery and
  the long-press actions have no baseline here.
- Checks: recording twice gave the same images and verifying passed; full
  unit tests (125 classes, 578 tests, 0 failures), `spotlessCheck` and every
  bound lane.

C5 slice 7: the history screen's state runs in Rust. `HistoryScreen.kt` kept
the applied keyword with `rememberSaveable`, refreshed the list after each
search, cleared the history after a confirmation and deleted a swiped
gallery. Now Rust keeps the keyword, decides each step and chooses the empty
list's hint.
- Contract: `eh_domain::screen::history` (V1, module `historyScreen`), the
  slice 3 pattern: the bytes are saved with the instance state and a
  recreated screen sends `restore`. `searchApplied` keeps its keyword, which
  may be empty, and refreshes the list, the same keyword included. The view
  holds the keyword the list searches the history for (absent for the whole
  history; blanks count, as the original only tested for emptiness) and the
  empty hint. `clearTapped` asks, `clearConfirmed` clears and
  `galleryDismissed` deletes the swiped gallery. A request may hold 1 MiB.
- Fixed: the list's pager lives in the screen's view model, and the
  original's pager read the first composition's keyword, so after a
  recreation (a rotation, say) a search listed the previous keyword's
  matches. The pager now reads the current screen's model through
  `rememberUpdatedStateInVM`. `aRecreatedScreenSearchesWithItsNewKeyword`
  recreates the screen with `StateRestorationTester`; with the pager reading
  the first model, as before, it fails (checked).
- Android: `HistoryController` runs the effects in the screen's scope: the
  list's refresh, the confirmation through the dialog host as before, and
  `EhDB`'s clear and delete; the swipe waits for the deletion as it did. The
  search bar's expansion and offset and the empty hint's 200 ms delay are
  presentation and stay in Compose. Opening a gallery, its long-press
  actions and the favourite names on the rows stay as they were; they move
  with the gallery list's shared operations.
- Tests: Rust (6; a wire table of 9 cases; coverage 33/33 lines, 2/2
  functions), `HistoryScreenBridgeTest` (4) and `HistoryControllerTest` (5).
  The eight baselines recorded before the move pass unchanged with the real
  history through the host library; `ScreenshotHost` can now render through
  a `StateRestorationTester`. Adds the JNI transport and symbol, a host JNI
  smoke step and a coverage owner.
- Checks: full unit tests (127 classes, 588 tests, 0 failures),
  `spotlessCheck`, every bound lane, core and Android clippy, rustdoc, the
  native workspace check, the format check, the symbol list, the seven screen
  smoke tests and an `arm64-v8a` APK that exports the new symbol. Not run: CI
  and a device run.

C5 slice 8 baselines: the search bar (`SearchBarScreen.kt`), which the
history, favourites, downloads and gallery list screens embed, recorded before
its state moves.
- `SearchBarScreenScreenshotTest` renders the unchanged search bar around a
  plain list with the real search database through the host library; each
  test clears the searches it recorded. The tag index is a fake behind the
  real `TagTranslationIndex`, set into `EhTagDatabase` by reflection (the
  app downloads its data), so the tag lookups and their keywords are checked
  too.
- Nine baselines (`app/src/test/screenshots/search_bar/`): recent searches
  (compact and expanded), a prefix with its searches and tags, a tag picked
  in a local search (completes the last word) and in an online one (completes
  what follows the last tag), a suggestion the embedding screen provides, a
  picked search, and the delete confirmation and the list after it.
- Three tests without a capture: an online search without a tag looks the
  whole text up and a picked tag replaces it; a picked namespace leaves no
  space; a search applies the normalized text and records it, and blank text
  applies but records nothing.
- Checks: recording twice gave the same images and verifying passed; full
  unit tests (128 classes, 600 tests, 0 failures), `spotlessCheck` and every
  bound lane.

C5 slice 8: the search bar's state runs in Rust. `SearchBarScreen.kt` merged
its suggestions in a `remember`ed list, completed a tapped tag's word, and
normalized, recorded and applied a search; the history, favourites,
downloads and gallery list screens embed it. Now Rust keeps the suggestions
and the text they were loaded for, and decides each step.
- Contract: `eh_domain::screen::search_bar` (V1, module `searchBarScreen`),
  in `remember` as the original's list was. Each text the expanded bar
  reports asks for a load: the embedding screen's suggestions, up to 128
  recorded searches that start with it, and tags for its last word (after
  the last space in a local search, after the last tag's `"` or `$` in an
  online one, trimmed as Kotlin trims). The loaded rows show in that order,
  at most 50 tags; a load for an older text is dropped, as the original
  cancelled it. A tapped tag completes the word (its name in a local search,
  the wrapped tag in an online one, a namespace without a space), a tapped
  search replaces the text and a provided suggestion runs its own click,
  named by index. A search collapses the bar, records the normalized text
  unless empty and applies it, through the existing search rules. A delete
  asks, deletes and reloads. A request may hold 4 MiB.
- Android: `SearchBarController` loads through `SearchBarSources`
  (`SearchHistory` and `EhTagDatabase`), keeps the embedding screen's
  suggestion objects once Rust shows their load, records and deletes in the
  original's IO scope and shows the confirmation through the dialog host as
  before. The model's sends take turns, as loads run on the screen's thread
  and deletions on IO. The field, the drawer and image search buttons, and
  the row keys stay in Compose; `SearchBarScreen`'s parameters did not
  change, so the embedding screens did not either.
- Tests: Rust (10; a wire table of 19 cases; coverage 173/173 lines, 20/20
  functions), `SearchBarScreenBridgeTest` (4)
  and `SearchBarControllerTest` (7). The nine search bar baselines and the
  three tests without a capture, recorded before the move, pass unchanged, as
  do the history screen's. A negative check (a local tag's completion
  without its space) failed as expected. Adds the JNI transport and symbol,
  a host JNI smoke step and a coverage owner.
- Test isolation, fixed on its own in `743a7934e`: the first full run after
  the move failed 8 of the history screen's 9 tests. Gradle had run the search
  bar tests first, as they had failed in the negative check; in its usual
  order the history tests run first and passed. The old `SearchBarScreen.kt`
  failed the same way, so the cause is older than this slice. Robolectric
  clears the main looper between tests; it dropped a message
  `AndroidUiDispatcher` posted while the compose rule closed a screen, the
  dispatcher never ran a task again in that sandbox, and
  `GlobalSnapshotManager`'s apply notifications stopped, so the history
  list's loaded pages never reached recomposition. `RegisterHostActivity`
  now runs the looper on after each compose test. The slice 7 note about a
  confirmation left open probably had the same cause (not checked).
- Failed attempts: clearing the focus and letting the screen settle at the end
  of each test that typed fixed search bar → history but not filter →
  history, and was reverted. A first probe that found the dispatcher healthy
  ran without `@GraphicsMode(NATIVE)`, in another sandbox, so its result was
  wrong.
- Checks: full unit tests (130 classes, 611 tests, 0 failures, also with
  `--rerun`), the order suites search bar → history, filter → history and
  sign-in → filter → search bar → history, `spotlessCheck`, every bound lane,
  core and Android clippy, rustdoc, the native workspace check, the format
  check, the symbol list, the eight screen smoke tests and an `arm64-v8a` APK
  that exports the new symbol. Not run: CI and a device run.

C5 slice 9 baselines: the privacy and EH settings screens (`PrivacyScreen.kt`,
`EhScreen.kt`), recorded before their state moves.
- `ScreenshotHost` now gives the screen the preference theme `setMD3Content`
  provides, which the preference rows need; the earlier baselines did not
  change.
- `PrivacyScreenScreenshotTest`, six baselines
  (`app/src/test/screenshots/privacy/`): the lock off, on without a delay and
  with five minutes (compact and expanded), the clear-history confirmation,
  and the snackbar after it with the history checked empty. A test without a
  capture checks that a dismissed confirmation keeps the history.
- `EhScreenScreenshotTest`, ten baselines (`app/src/test/screenshots/eh/`):
  signed out, signed in (compact, expanded, and the end of the list with the
  news time row), the sign-out dialog with and without the ExHentai cookie,
  the screen after a confirmed sign-out (with the preferences and cookies
  checked), the default favourites picker signed in and out, the screen after
  picking a slot, and the news time picker. Tests without a capture: clearing
  the ExHentai cookie keeps the session, picking local favourites stores -1,
  and confirming the picker drops the stored time's seconds.
- Setup: the made-up identity cookies go through `EhCookieStore`, which keeps
  the `CookieManager` it was created with while Robolectric makes one per
  test; Robolectric also keeps a cleared cookie with an empty value, where a
  device drops it. The news switch and time schedule the daily check, so the
  test initializes WorkManager. Each test puts back the preferences it or a
  sign-out writes and removes the cookies.
- Failed attempts: cookies set on `CookieManager.getInstance()` did not reach
  the store; a cleanup function that shared its name with a property called
  itself; a history order checked across one millisecond was flaky.
- Checks: recording three times gave the same images and verifying passed;
  full unit tests (132 classes, 632 tests, 0 failures, also with `--rerun`),
  `spotlessCheck` and every bound lane.

C5 slice 9: the privacy and EH settings screens' steps run in Rust.
`PrivacyScreen.kt` asked before clearing the search history, then cleared it
and showed a snackbar. `EhScreen.kt` asked before signing out, with a button
that clears the ExHentai cookie when it is set; named the stored default
favourites slot, listed the picker's rows and stored the picked one; and
picked and stored the news time. Neither screen keeps anything between taps,
so Rust plans each step from the facts it is sent.
- Contracts: `eh_domain::screen::privacy` (V1, module `privacyScreen`) and
  `eh_domain::screen::eh_settings` (V1, module `ehScreen`), both stateless;
  a request may hold 1 KiB. Privacy: a tap asks, and a confirmation clears
  the history and then shows the snackbar. EH: the account row asks to sign
  out and offers clearing the cookie only when it is set (only that fact
  crosses; the cookies stay in Android). The favourites summary names local
  favourites (-1), a cloud slot (0 to 9) or the warning. The picker lists
  "disabled", local favourites and, signed in, the ten slots, with the stored
  slot's row checked, and stores the picked row minus two. The news time
  picker starts at the stored hour and minute and stores the picked time
  without seconds. Out-of-range rows and times are rejected.
- Android: `PrivacyController` and `EhSettingsController` run the effects:
  the dialogs through the dialog host as before, `SearchHistory`,
  `sessionController`, `EhCookieStore` and `Settings`. The stored slot and
  sign-in state are read when the row is clicked; the original read them as
  its job started, in the same frame. The sign-out dialog's content (the
  cookies and the copy button) is unchanged and stays in Compose. The lock,
  its delay summary and the other rows stay preference bindings that
  `Settings` backs; the favourites summary moved because it shares the slot
  encoding with the picker.
- Tests: Rust (privacy 3, EH 6; wire tables of 3 and 16 cases; coverage 12/12
  and 95/95 lines, 1/1 and 5/5 functions), `PrivacyScreenBridgeTest` (4),
  `EhScreenBridgeTest` (9), `PrivacyControllerTest` (3) and
  `EhSettingsControllerTest` (9). The baselines and the tests without a
  capture, recorded before the move, pass unchanged. A negative check (no
  snackbar after a clear, nine cloud slots, one second added to the stored
  time) failed the three expected tests. Adds the two JNI transports and
  symbols, two host JNI smoke steps and two coverage owners.
- Failed attempts: clippy's `doc_markdown` rejected the bare name ExHentai in
  the EH module's docs; it is now in backticks, as elsewhere.
- Checks: full unit tests (136 classes, 657 tests, 0 failures, also with
  `--rerun`), `spotlessCheck`, every bound lane, core and Android clippy,
  rustdoc, the native workspace check, the format check, the symbol list, the
  ten screen smoke tests and an `arm64-v8a` APK that exports both new
  symbols. Not run: CI and a device run.

C5 slice 10 baselines: the about screen (`AboutScreen.kt`) and the new
version dialog it shares with the startup check (`showNewVersion`), recorded
before their state moves.
- `AboutScreen` now reads the repository, version and commit it shows from
  `LocalAboutBuildInfo`, which defaults to `BuildConfig` and `AppConfig`;
  each commit changes those facts, so the tests provide fixed ones. The
  pixels do not change. Editing the file brought it under ktfmt (spotless
  ratchets from `origin/main`), which reformatted it.
- `AboutScreenScreenshotTest`, five baselines
  (`app/src/test/screenshots/about/`): the screen with two sets of update
  preferences (compact), the start and the end of the list (expanded), and
  the new version dialog for a made-up release. A test without a capture
  checks that cancelling closes the dialog. The original checks GitHub for
  updates, which no host test may reach, so the check's own steps get their
  baselines after the move, with a fake.
- Checks: recording three times gave the same images and verifying passed;
  full unit tests (137 classes, 663 tests, 0 failures, also with `--rerun`),
  `spotlessCheck` and every bound lane.

C5 slice 10: the about screen's update steps run in Rust, with the new
version dialog the startup check shares. `AboutScreen.kt` checked GitHub
whatever the interval, offered a found release or said the app was up to
date, and showed any failure; `showNewVersion` asked, backed the database
up when the preference said so, downloaded the package and installed it.
Neither keeps anything between steps, so Rust plans each step from the fact
it is sent.
- Contract: `eh_domain::screen::about` (V1, module `aboutScreen`),
  stateless; a request may hold 1 KiB. The row checks with `force`; a
  found release is offered and otherwise the app is up to date; an accepted
  release is backed up only when asked, then downloaded and installed; a
  failed step shows the failure. The check itself stays `update_policy`'s.
- Android: `UpdateController` runs the effects through `UpdateSources`
  (`AppUpdater`, `EhDB` and the installer, as before) and the dialog host.
  The row's job still shows the progress dialog until the steps end, and a
  dismissed dialog still ends them quietly. `showNewVersion` keeps its
  signature for `MainActivity`, whose startup check moves with it in C8; an
  offer's failures still reach its caller. The other rows stay preference
  bindings that `Settings` backs.
- Tests: Rust (6; a wire table of 8 cases; coverage 31/31 lines, 3/3
  functions), `AboutScreenBridgeTest` (5) and `UpdateControllerTest` (7).
  The five baselines and the test without a capture, recorded before the
  move, pass unchanged. Four baselines recorded after it, with fake sources
  (the original reaches GitHub): the progress dialog while checking, the
  up-to-date and failure snackbars, and the dialog the check opens, in which
  Robolectric draws the row's progress dialog over the new version dialog
  (the order on a device is not checked). Two tests without a capture: an
  accepted release with the backup preference backs up, downloads and
  installs, in that order, and a failed download shows its failure. A
  negative check (the failure instead of "up to date", the backup
  preference inverted) failed the three expected tests. Adds the JNI
  transport and symbol, a host JNI smoke step and a coverage owner.
- Checks: recording three times gave the same images and verifying passed;
  full unit tests (139 classes, 681 tests, 0 failures, also with `--rerun`),
  `spotlessCheck`, every bound lane, core and Android clippy, rustdoc, the
  native workspace check, the format check, the symbol list, the eleven
  screen smoke tests and an `arm64-v8a` APK that exports the new symbol. Not
  run: CI and a device run.

C5 slice 11 baselines: the advanced settings screen (`AdvancedScreen.kt`),
recorded before its state moves.
- `AdvancedScreenScreenshotTest`, six baselines
  (`app/src/test/screenshots/advanced/`): signed out, the end of the list
  signed in with the favourites backup row, the preferences changed, the
  language menu (compact), and the start and end of the list signed in
  (expanded). The host has no Cronet, so its switch does not show. The log
  dump, the export and the import wait for a document the system picker
  returns, and the favourites backup pages through the site, which no host
  test may reach, so their steps get baselines after the move, with fakes.
- Checks: recording three times gave the same images and verifying passed;
  full unit tests (140 classes, 687 tests, 0 failures, also with `--rerun`),
  `spotlessCheck` and every bound lane.

C5 slice 11: the advanced screen's steps run in Rust. `AdvancedScreen.kt`
dumped the logs, exported the database or imported one once the system
picker returned a document, ran nothing without one, and said whether the
step worked. Its favourites backup loaded the cloud favourites page by
page, stored each page as local favourites, showed how many it had stored
of the total the first page counted, waited the download delay before each
next page, and said there was nothing to back up after an empty page.
- Contract: `eh_domain::screen::advanced` (V1, module `advancedScreen`); a
  request may hold 4 KiB. The pickers and their steps keep nothing between
  taps. The backup keeps its total and count in an opaque state that each
  page's answer gives; the first page that counts any galleries sets the
  total (sums wrap as Kotlin's `Int` did), an empty page shows "nothing"
  and then success as the original did, and a negative count is rejected.
- Android: `AdvancedController` runs the effects through `AdvancedSources`
  (the log zip, `EhDB`'s export and import, the cloud favourites through
  `EhEngine` and `EhDB.putLocalFavorites`, and the download delay, moved
  unchanged) and shows each message as the same snackbar. The pickers' rows
  still show the progress dialog until their step ends, and their failures
  are still caught as the original's `runCatching` did; a cancelled backup
  still ends quietly. The language menu, the Cronet switch, "open by default"
  and the preference rows stay as they were. Two changes nobody sees: a
  failed log dump is now logged before its snackbar shows, not after, and
  the failures are logged under the tag `AdvancedScreen` instead of the
  running coroutine's class name.
- Tests: Rust (7; a wire table of 18 cases; coverage 97/97 lines, 9/9
  functions), `AdvancedScreenBridgeTest` (6) and `AdvancedControllerTest`
  (9). The six baselines recorded before the move pass unchanged. Seven
  baselines recorded after it, with a registry that answers each picker at
  once and fake sources: the log dump and its failure, the export, the
  import's failure, the backup's progress, "nothing to back up" and the
  backup's failure. Three tests without a capture: a dismissed picker runs
  nothing, an import says it worked, and a backup stores every page and
  waits before the next. The tests also check what each picker is launched
  with. A negative check (no success after an empty page in Rust, no delay
  in the controller, the progress count without its parentheses on screen)
  failed the expected Rust, controller and screenshot tests. Adds the JNI
  transport and symbol, a host JNI smoke step and a coverage owner.
- Checks: recording three times gave the same images and verifying passed;
  full unit tests (142 classes, 712 tests, 0 failures, also with `--rerun`),
  `spotlessCheck`, every bound lane, core and Android clippy, rustdoc, the
  native workspace check, the format check, the symbol list, the twelve
  screen smoke tests and an `arm64-v8a` APK that exports the new symbol. Not
  run: CI and a device run.

C5 slice 12 baselines: the download settings screen (`DownloadScreen.kt`),
recorded before its state moves.
- `DownloadScreenScreenshotTest`, seven baselines
  (`app/src/test/screenshots/download/`): the screen, the preferences
  changed, the concurrency menu, the warning that the default download
  directory is not empty, and the snackbar when no picker exists (compact),
  and the start and end of the list (expanded). The location picker is a
  registry that answers at once or finds no picker; the default directory
  is Robolectric's external storage, which only the tests that need it
  mount, and the test fails unless it is in the temporary directory. Its
  path is random, so six tests check without a capture: a reset goes back
  to it, at the default the warning only cancels, picking a new location
  opens the picker, an empty default directory is removed and the picker
  opens, a picked tree that is not a directory is rejected, and a dismissed
  picker keeps the location. The media scan switch is left alone, as
  changing it writes or removes a `.nomedia` file in the download location.
  A picked tree that works needs a documents provider, which the host lacks,
  so it gets its baseline after the move, with fakes.
- Checks: recording three times gave the same images and verifying passed;
  full unit tests (143 classes, 725 tests, 0 failures, also with
  `--rerun`), `spotlessCheck` and every bound lane.

C5 slice 12: the download location's steps run in Rust. `DownloadScreen.kt`
removed the default download directory when the location row was tapped
if it was empty; when it held files, a warning offered a new location, or a
reset to the default directory if the location was elsewhere. Otherwise the
system picker opened; without one, Android before 10 asked for storage
access and used the app directory, and anything else said the location was
unavailable. A picked tree became the location once it proved a writable
directory.
- Contract: `eh_domain::screen::download` (V1, module `downloadScreen`),
  stateless; a request may hold 1 KiB. Each request carries the facts its
  step reads: whether the default directory was kept, whether the location
  is that directory, whether Android is older than 10, whether access was
  granted, whether the picker returned a tree, and whether a directory
  became the location.
- Android: `DownloadLocationController` runs the effects through
  `DownloadLocationSources` (the default directory, the document
  permissions, storage access, and the tree and app directory checks, moved
  unchanged) and the warning dialog. The warning's reset still runs as its
  button is clicked, before the warning closes, and still goes back to the
  default directory the tap found. The other rows stay preference bindings
  that `Settings` backs. Failures are now logged under the tag
  `DownloadScreen` instead of the running coroutine's class name.
- Tests: Rust (8; a wire table of 20 cases; coverage 44/44 lines, 5/5
  functions), `DownloadScreenBridgeTest` (6) and
  `DownloadLocationControllerTest` (9). The seven baselines and six tests
  without a capture recorded before the move pass unchanged, with the app's
  sources. One baseline recorded after it, with fake sources: a picked tree
  becomes the location. Two tests without a capture: Android before 10
  without a picker uses the app directory once allowed, and says the
  location is unavailable without access. A negative check (no permission
  release on reset in Rust, the reset offered at the default in the
  controller, the warning's buttons swapped on screen) failed the expected
  Rust, controller and screenshot tests. Adds the JNI transport and symbol,
  a host JNI smoke step and a coverage owner.
- Failed attempt: the first format check failed because the new `mod` line
  in `jvm.rs` was not in rustfmt's order; `rustfmt` fixed it.
- Checks: recording three times gave the same images and verifying passed;
  full unit tests (145 classes, 743 tests, 0 failures, also with `--rerun`),
  `spotlessCheck`, every bound lane, core and Android clippy, rustdoc, the
  native workspace check, the format check, the symbol list, the thirteen
  screen smoke tests and an `arm64-v8a` APK that exports the new symbol. Not
  run: CI and a device run.

C5 slice 13 baselines: the account button of the gallery list's and
favourites' bars (`AvatarIcon.kt`), recorded before the image limits move.
- `AvatarIconScreenshotTest`, three baselines
  (`app/src/test/screenshots/avatar/`): the guest button, its dialog, and
  the signed-in button without an avatar (compact), at the end of a
  bar-wide row. An avatar would load from the site, a signed-in click loads
  the image limits from the site, and the guest dialog's button signs out,
  which no host test may do, so those steps get their baselines after the
  move, with fakes.
- Checks: recording three times gave the same images and verifying passed;
  full unit tests (146 classes, 746 tests, 0 failures, also with `--rerun`),
  `spotlessCheck` and every bound lane.

C5 slice 13: the account button's image limits run in Rust. `AvatarIcon.kt`
refreshed the image limits all account buttons share when the signed-in
button was clicked and showed them in a dialog until it was dismissed: a
spinner while nothing was shown, the failure's text, or a meter for a
positive maximum, the restricted, unrestricted or counted summary, the funds,
and a reset button when the reset cost anything. A refresh dropped a shown
failure before loading, so loaded limits stayed, dimmed, until the new ones
arrived. The reset dropped the limits, paid and refreshed; a failure went to
the snackbar. The guest button asked whether to sign in and signed out.
- Contract: `eh_domain::screen::image_limits` (V1, module `imageLimits`),
  stateless; a request may hold 1 KiB. A refresh says whether the shown answer
  is a failure; loaded limits carry the limits and funds the home and funds
  pages gave, and Rust answers what the dialog renders.
- Android: `ImageLimits` keeps the shared flows (conflated refreshes, the
  shown answer) and runs the refresh's effects; `AvatarController` runs the
  clicks' and the reset's effects through `AccountSources` (`EhEngine` and
  the session, moved unchanged) and the dialogs. The dialog renders the view
  Rust returns, with the same composables. Each load is still a new answer,
  so the dialog stops dimming even when the numbers did not change: the view
  has no value equality, where `HomeParser.Result` carried a random id. The
  public `Result` type alias, read only by `AvatarIcon.kt`, is gone.
- Tests: Rust (7; a wire table of 10 cases; coverage 36/36 lines, 3/3
  functions), `ImageLimitsBridgeTest` (7) and `AvatarControllerTest` (10).
  The three baselines recorded before the move pass unchanged, now with
  fake sources. Six baselines recorded after it, with fake sources that hold
  a load open: loading, counted with a reset, restricted, unrestricted,
  failed, and earlier limits dimmed while reloading. Three tests without a
  capture: the guest dialog's button signs out, the reset pays and reloads,
  and a failed reset reaches the snackbar. A negative check (a failure kept
  on refresh in Rust, the clear ignored in `ImageLimits`, the meter
  inverted on screen) failed the expected Rust, controller and screenshot
  tests. Adds the JNI transport and symbol, a host JNI smoke step and a
  coverage owner.
- Observed, not changed: when the limits replace the spinner, the reset
  button renders with square corners, and stays square 12 seconds later;
  when the dialog opens on limits already shown, it is round. The composables
  are the original's, so this looks like Material's animated button shape
  measured mid-change; the `compact_limits_counted` baseline keeps it. A
  device run should confirm the original does the same.
- Failed attempts: the first smoke fixture name (`ImageLimitsJniSmoke`) did
  not match the CI smoke pattern, so it became `ImageLimitsScreenJniSmoke`; a
  callable reference to the context-parameter `confirmSignIn` did not
  compile, so a lambda calls it; the first failed-load capture dimmed the
  failure because the fake failed before the dialog opened, so the load is
  now held open and fails after the spinner shows.
- Checks: recording three times gave the same images and verifying passed;
  full unit tests (148 classes, 772 tests, 0 failures, also with `--rerun`),
  `spotlessCheck`, every bound lane, core and Android clippy, rustdoc, the
  native workspace check, the format check, the symbol list, the fourteen
  screen smoke tests and an `arm64-v8a` APK that exports the new symbol. Not
  run: CI and a device run.

C5 slice 14 baselines: the reader (`ReaderScreen.kt`), recorded before its
steps move.
- `ReaderScreenScreenshotTest`, four baselines
  (`app/src/test/screenshots/reader/`): a new user's first pages with the
  navigation overlay, the pages without it, a tap that hides the overlay and
  shows the bars, and a missing archive's failure (compact). One test without
  a capture: the overlay also shows when it is set to show on every start,
  and that leaves the new-user flag alone; a new user's flag is cleared. The
  pages are three generated images that a `PageLoader` decodes from memory,
  so no test reads the site, the database or an archive. The host library
  has no archive reader (its JNI functions are Android-only), so the
  password dialog gets its baselines after the move, with fakes, and a
  gallery's source (already planned in Rust) is not rendered.
- Checks: recording three times gave the same images and verifying passed;
  full unit tests (149 classes, 777 tests, 0 failures, also with `--rerun`),
  `spotlessCheck` and every bound lane.

C5 slice 14: the reader's own steps run in Rust. `ReaderScreen.kt` showed
the navigation overlay over the first pages for a new user or when it was
set to show on every start, and forgot that the user was new. An archive
that needed a password asked for one: a blank password was rejected before
the archive tried it, a wrong one after, and dismissing the dialog left the
reader.
- Contract: `eh_domain::screen::reader` (V1, module `readerScreen`),
  stateless; a request may hold 1 KiB. The first pages carry the overlay's
  two settings; an entered password says only whether it is blank, and a
  tried one whether the archive accepted it, so the password never reaches
  Rust. Which source a gallery opens was already
  `eh_domain::reader_navigation`'s.
- Android: `ReaderController` runs the effects: the overlay's settings
  through `OverlaySettings` (`Settings`, unchanged), the archive's
  password check, and leaving through the navigator. The password dialog
  moved unchanged into `awaitArchivePassword`, which tests can open. The
  reader's other settings stay preference bindings that `Settings` backs.
- Tests: Rust (6; a wire table of 11 cases; coverage 32/32 lines, 3/3
  functions), `ReaderScreenBridgeTest` (5) and `ReaderControllerTest` (7).
  The four baselines and the test without a capture recorded before the
  move pass unchanged, through the host library. Three baselines recorded
  after it, with a fake archive that accepts one password: the dialog,
  a blank password and a wrong one. Two tests without a capture: an accepted
  password returns it without leaving, and a dismissed dialog leaves without
  trying any. A negative check (a new user not forgotten in Rust, the
  archive's answer ignored in the controller, the overlay inverted on
  screen) failed the expected Rust, controller and screenshot tests. Adds
  the JNI transport and symbol, a host JNI smoke step and a coverage owner.
- Checks: recording three times gave the same images and verifying passed;
  full unit tests (151 classes, 794 tests, 0 failures, also with `--rerun`),
  `spotlessCheck`, every bound lane, core and Android clippy, rustdoc, the
  native workspace check, the format check, the symbol list, the fifteen
  screen smoke tests and an `arm64-v8a` APK that exports the new symbol. Not
  run: CI and a device run.

C5 slice 15 baselines: the page actions (`PageActions.kt`), recorded
before their steps move.
- `PageActionsScreenshotTest`, three baselines
  (`app/src/test/screenshots/page_actions/`): the sheet a long press on a
  reader page opens, a share whose page cannot be saved, and a page saved to
  the pictures directory (compact). Five tests without a capture: a share
  opens the chooser with the page's file, a copy puts it on the clipboard
  without a snackbar on Android 13 and later, a failed save says it cannot
  save and then that it saved (the original's order, kept), a page saved to
  a picked document says where, and a dismissed picker saves nothing.
- The reader's pages moved into a shared `MemoryPageLoader`; the reader's
  baselines pass unchanged with it. The chooser, clipboard, media store and
  document picker are Robolectric's. `FileProvider` keeps each authority's
  roots for the process while every test has another external cache, so
  the test drops them first; the actions hop from the IO dispatcher to the
  main thread, so the test idles the main looper while it waits.
- Checks: recording three times gave the same images and verifying passed;
  full unit tests (152 classes, 802 tests, 0 failures, also with `--rerun`),
  `spotlessCheck` and every bound lane.

C5 slice 15: the page actions' steps run in Rust. `PageActions.kt` shared a
page through the chooser, with the gallery's address when it had one, copied
it to the clipboard (saying so only before Android 13), saved it to the
pictures directory and saved it to a picked document. From Android 10 a saved
page was a pending media store item that was then published; before, the
save asked for storage access and prepared the directory first. A step that
did not happen said the page could not be saved, or that no app could open
it.
- Contract: `eh_domain::screen::page_actions` (V1, module `pageActions`),
  stateless; a request may hold 1 KiB. Each request is a tap or what the
  last step reported, as flags only; the image, its name and its path stay
  on Android. A failed write removes the added image and, as the original
  did, says both that it cannot save and that it saved.
- Android: `PageActionsController` runs the effects in order. A step that
  reports what happened is planned next and the rest of its plan is
  dropped, as a failed step ended the original's. `AppPageActionSources`
  keeps the original's calls: the temporary copy, the chooser, the
  clipboard, the permission request, the media store, the legacy pictures
  directory and the document picker. A failure picking or writing a
  document is logged and reported as no app, as before; a cancellation is
  not caught.
- Tests: Rust (8; a wire table of 35 cases; coverage 70/70 lines, 4/4
  functions), `PageActionsBridgeTest` (6) and `PageActionsControllerTest`
  (10). The three baselines and five tests without a capture recorded
  before the move pass unchanged, through the host library. A negative
  check (a failed write's "saved" dropped in Rust, the pending flag ignored
  in the controller, the copy always announced on screen) failed the
  expected Rust, controller and screenshot tests. Adds the JNI transport
  and symbol, a host JNI smoke step and a coverage owner.
- Failed attempt: strict Clippy rejected the plan's repeated "cannot save"
  arms and the wire cases' length. The arms became one and the cases three
  lists; the wire table is unchanged.
- Checks: full unit tests (154 classes, 818 tests, 0 failures, also with
  `--rerun`), `spotlessCheck`, every bound lane, core and Android clippy,
  rustdoc, the native workspace check, the format check, the symbol list,
  the sixteen screen smoke tests and an `arm64-v8a` APK that exports the
  new symbol. Not run: CI and a device run.

C5 slice 16 baselines: the gallery list's quick searches
(`GalleryListScreen.kt`), recorded before their steps move.
- `GalleryListScreenScreenshotTest`, fourteen baselines
  (`app/src/test/screenshots/gallery_list/`): the home list, the empty quick
  search sheet, its help, the add dialog, an empty name, an added quick
  search, a duplicate query, a duplicate name, three saved quick searches
  (compact and expanded), the delete confirmation, a cancelled delete, an
  opened quick search, and an image search, which cannot be one (compact
  unless named). Three tests without a capture: a confirmed delete removes
  the quick search and renumbers the rest, What's hot opens a quick search
  as another list instead of reloading, and dragging a quick search saves
  the new order.
- New test tools. `FakeSite` puts a fake site behind the app's two HTTP
  clients for one test, so the list loads through the real exchange plan
  and the Rust parser from a sample page (`app/src/test/site/`, four
  made-up galleries) and no test reaches the network. The clients are lazy
  properties of `EhApplication`; the rule swaps the value each holds and
  puts it back. `FixedTimeZone` shows dates in UTC. The download manager is
  started off the main thread first, as at startup, because it checks that.
  The host renders the side sheet and drawer handle `MainActivity` gives
  the screen.
- Observation: a quick search that saves progress is named after where the
  list resumes, one past the first gallery's id (`Homepage@3000002`);
  adding the same query from the same place again is a duplicate.
- Not covered yet: the toplist sheet, the search, the go-to actions and the
  paging. They get baselines with their slices; the sample page has no
  previous or next link, so the list loads one page.
- Checks: recording three times gave the same images and verifying passed;
  full unit tests (155 classes, 835 tests, 0 failures, also with
  `--rerun`), `spotlessCheck` and every bound lane.

C5 slice 16: the gallery list's quick searches run in Rust.
`GalleryListScreen.kt`'s quick search sheet loaded the saved quick searches
when it opened and showed its help. Adding one was refused for an image
search; otherwise a quick search with the same query and the same progress
was named as a duplicate, or a name was asked for (with whether to save the
progress), rejected when empty or taken, inserted, appended to the sheet and
the progress choice remembered. A swiped quick search asked first; deleting
it renumbered the rest and removed it from the sheet, and a cancel put the
row back. A tapped quick search opened another list from What's hot, or
replaced the list's query, refreshed it and showed the action button; either
way the sheet closed. A drag saved the new order when it changed.
- Contract: `eh_domain::screen::quick_searches` (V1, module
  `quickSearches`), stateless; a request may hold 1 KiB. Each request is a
  tap, a swipe, a drag or what the last step found: the list mode and flags
  only. The quick searches, the names and the database stay on Android; the
  image search check reuses `quick_search::creation_allowed`.
- Android: `QuickSearchesController` runs the effects in order through a
  `QuickSearchSheet` that keeps the original's calls (the duplicate lookup,
  the name dialog and its checks, the database, the list's query, the
  navigator and the sheet). The screen keeps one controller across
  compositions, so a swipe's confirmation is not restarted.
- Tests: Rust (8; a wire table of 19 cases; coverage 43/43 lines, 4/4
  functions), `QuickSearchesBridgeTest` (7) and `QuickSearchesControllerTest`
  (10). The fourteen baselines and three tests without a capture recorded
  before the move pass unchanged, through the host library. A negative
  check (insert and append swapped in Rust, the wrong row renumbered in the
  controller, the sheet left open on screen) failed the expected Rust,
  controller and screenshot tests. Adds the JNI transport and symbol, a
  host JNI smoke step and a coverage owner.
- Failed attempts: a controller made in every composition gave the swipe's
  callback a new identity each time, so its confirmation restarted until
  the test timed out; the screen now remembers the controller and reads the
  latest name through `rememberUpdatedState`. A controller test used a list
  mode the wire table does not hold and got no Rust answer; it uses one the
  table holds.
- Test fix: the first full run failed six reader and page action baselines
  with gray pages. `FakeImageLoader` set Coil's shared loader and never put
  it back, so a reader class that ran after the history or gallery list
  class in the same sandbox drew gray covers; the class order follows the
  order Gradle finds the compiled tests in, which changed with this slice's
  new classes. A suite running the history class before the reader class
  failed the same way; the rule now resets the loader after each test and
  that suite passes.
- Checks: full unit tests (157 classes, 852 tests, 0 failures, also with
  `--rerun`), `spotlessCheck`, every bound lane, core and Android clippy,
  rustdoc, the native workspace check, the format check, the symbol list,
  the seventeen screen smoke tests and an `arm64-v8a` APK that exports the
  new symbol. Not run: CI, a release build, the other two ABIs and a device
  run.

C5 slice 17 baselines: the gallery list's query (`GalleryListScreen.kt`),
recorded before its steps move.
- `GalleryListQueryScreenshotTest`, sixteen baselines
  (`app/src/test/screenshots/gallery_list/`): the titles of a toplist, What's
  hot, the subscriptions, an uploader, a tag and a category; the toplist
  sheet (compact and expanded) and a picked toplist; a searched home list;
  the action buttons on the home list, a toplist and What's hot; and the
  toplist's go-to dialog with its invalid number and out of range errors.
  Eleven tests without a capture check the address each step loads: a
  search from a category keeps the category, a search in the subscriptions
  stays there, a search from a toplist or What's hot opens another list,
  shuffle loads from a random place, refresh and a pulled list load from
  the start, last page loads the oldest galleries and a toplist's last
  page, and a chosen toplist page or date loads there.
- Test tools: `ListScreenHost` shows a list screen in the side sheet
  `MainActivity` gives it; the quick search tests now use it too.
  `RecordingNavigator` keeps the routes. `KeepRemembered` puts back the
  search category and options the list writes to the data store as it
  leaves. Toplist pages after the first shift the sample page's gallery ids,
  as the list loads pages ahead.
- Failed attempt: `KeepRemembered` first waited for every job in the data
  store's scope, including its reader, which never ends, so the run hung
  until it was stopped. It now waits only for the writes started during the
  test, with a time limit.
- Observation: the go-to hint shows the last page the list loaded ahead
  (page 7 of 200 here), not the page on screen, because loading a toplist
  page moves the shared query. The original does the same.
- Checks: recording three times gave the same images and verifying passed,
  as did the quick search tests on the shared host; full unit tests (158
  classes, 879 tests, 0 failures, also with `--rerun`), `spotlessCheck`
  and every bound lane.

C5 slice 17: the gallery list's query runs in Rust.
When the list's query changed, `GalleryListScreen.kt` remembered its
category (unless none was set) and put its keyword in the search field: an
uploader's quoted after `uploader:`, a tag's wrapped, any other as it is,
and an empty field for a toplist or no keyword. The title came from the
query in a fixed order: What's hot; a toplist's period (all time, past year,
past month, yesterday) or none; a tag, an uploader or a keyword; the app
name or "Homepage" on a plain home list, the subscriptions, otherwise a
single category or none. A picked toplist was remembered, loaded and the
sheet closed. A search kept the category, language and advanced options;
it stayed in the subscriptions there, opened another list from a toplist or
What's hot once the search bar had closed, and otherwise replaced the
query and refreshed. The action buttons were shuffle (home, uploader and
tag lists), refresh, go to and last page (not on What's hot). Shuffle loaded
from a random place, refresh and a pulled list from the start. Go to asked
a toplist for a page (rejecting a bad number or one outside 1 to 200) and
other lists for a date; last page loaded a toplist's page 200 or the oldest
galleries.
- Contract: `eh_domain::screen::gallery_list` (V1, module `galleryList`),
  stateless; a request may hold 16 KiB, as a toplist's keyword comes from an
  address. Each request is a step with only the facts it reads: the list
  mode, whether the keyword is empty, the toplist keyword for a toplist's
  title, the category, the advanced search flags, whether the home list
  takes the app name, and the entered or chosen page. The query, the search
  field, the dialogs and the list stay on Android. The toplist page range
  moved into `catalog_state::valid_toplist_page`, which the catalog's
  numbers now use as well.
- Android: `GalleryListController` runs the effects in order through
  `ListQuerySteps`, which keeps the original's calls (the search field,
  `Settings.recentToplist`, the query builder, the navigator, the range,
  the page and date dialogs). The title and the action buttons are planned
  once per query and worded on screen; tag translation stays on screen.
- Tests: Rust (11; a wire table of 42 cases; coverage 117/117 lines, 8/8
  functions; the catalog state follow-up 91/91 lines, 11/11 functions),
  `GalleryListBridgeTest` (7) and `GalleryListControllerTest` (10). The
  sixteen baselines and eleven tests without a capture recorded in the
  slice 17 baselines, and the quick search tests, pass unchanged through
  the host library. A negative check (two toplist titles swapped in Rust, a
  picked toplist not remembered in the controller, an uploader left
  unquoted on screen) failed the expected Rust, controller and screenshot
  tests. Adds the JNI transport and symbol, a host JNI smoke step and a
  coverage owner.
- Failed attempts: the Rust test builders were `const fn`, which a request
  holding a `String` cannot be; they are plain functions. The first wire
  table capture lost rows because the long test output was cut in the
  middle; it was taken again from a file.
- Checks: full unit tests (160 classes, 896 tests, 0 failures, also with
  `--rerun`), `spotlessCheck`, every bound lane, core and Android clippy,
  rustdoc, the native workspace check, the format check, the symbol list,
  the eighteen screen smoke tests and an `arm64-v8a` APK that exports the
  new symbol. `CatalogStateJniSmoke` is not in CI; run by hand against the
  host library it passed (855 cases). Not run: CI, a release build, the
  other two ABIs and a device run.

C5 slice 18 baselines: the gallery list's paging
(`GalleryListViewModel.kt`), recorded before it moves.
- `GalleryListPagingScreenshotTest`, two baselines
  (`app/src/test/screenshots/gallery_list/`): the home list scrolled to the
  end after it loaded every page, and a next page that failed with its retry
  button. Five tests without a capture check the addresses each load uses:
  the home list loads each next page after the last gallery of the one
  before; a failed page loads the same address again on retry; the last page
  loads the oldest galleries and then each page before them by its first
  gallery; a toplist loads the pages after the first by number; a chosen
  toplist page loads, then the pages on both sides of it once each; and the
  toplist's last page loads only the pages before it.
- Test tools: the home list's sample pages link to the pages before and
  after them as the site's do, from the newest to the fourth; toplist pages
  shift the gallery ids as before. The action button and dialog helpers
  moved from the query tests into `ListScreenHost`.
- Checks: recording three times gave the same images and verifying passed,
  as did the query and quick search tests on the shared helpers; full unit
  tests (161 classes, 903 tests, 0 failures, also with `--rerun`),
  `spotlessCheck` and every bound lane.

C5 slice 18: the gallery list's paging runs in Rust.
`GalleryListViewModel.kt`'s page source paged a toplist by number: a load
with a key set the query's page to it, the first load kept the query's
page, and the loaded page's keys were the numbers around it
(`CatalogNumbers.neighbors`). Any other list followed the site's links: a
load before a page set the query to the galleries before its key, a load
after to the galleries after it, a reload with a key started before it and
the first load used the query as it was; the loaded page kept the links the
site gave. The query moved and its address was built under one lock.
- Contract: `eh_domain::screen::list_paging` (V1, module `listPaging`),
  stateless; a request may hold 1 KiB. Each request is the kind of load
  (refresh, prepend or append), whether it has a key and whether the list is
  paged by number. A load before or after a page without a key is refused,
  as the paging library always gives one. The key, the query and the
  galleries stay on Android.
- Android: `moveForLoad` (`ListPaging.kt`) runs the effects through
  `ListPageSteps` and says whether the loaded page links by number or by
  the site's links; the view model's steps keep the original's calls
  (`page`, `setIndex`) under the same lock, and the neighbours still come
  from `CatalogNumbers`. The favourites' cloud list pages the same way and
  can reuse it when that screen moves.
- Tests: Rust (8; a wire table of 12 cases; coverage 19/19 lines, 2/2
  functions), `ListPagingBridgeTest` (5) and `ListPagingTest` (6). The two
  baselines and five tests without a capture recorded in the slice 18
  baselines, the query tests and the quick search tests pass unchanged
  through the host library. A negative check (a load after a page moved
  before it in Rust, a toplist sent one page further in `moveForLoad`, a
  page's links swapped in the view model) failed the expected Rust, paging
  and screenshot tests. Adds the JNI transport and symbol, a host JNI smoke
  step and a coverage owner.
- Not moved: the shared list's pull (`ui/main/GalleryList.kt`: reload when
  nothing is before the first page, otherwise retry) serves the favourites
  too and moves with them.
- Checks: full unit tests (163 classes, 914 tests, 0 failures, also with
  `--rerun`), `spotlessCheck`, every bound lane, core and Android clippy,
  rustdoc, the native workspace check, the format check, the symbol list,
  the nineteen screen smoke tests and an `arm64-v8a` APK that exports the
  new symbol. Not run: CI, a release build, the other two ABIs and a device
  run.

C5 slice 19 baselines: the favourites' query (`FavoritesScreen.kt`),
recorded before its steps move.
- `FavoritesQueryScreenshotTest`, ten baselines
  (`app/src/test/screenshots/favorites/`): the local favourites, empty and
  with two galleries; the cloud favourites and one cloud category; a
  searched cloud list; the category sheet signed in (compact and expanded)
  and signed out; and the action buttons of the local and the cloud lists.
  Nine tests without a capture check what each step loads or remembers: the
  cloud list keeps the category names and counts it loads; a category
  picked in the sheet loads and is remembered, and local favourites show
  without a request; a cloud search keeps the category; a local search
  finds the local favourites; shuffle opens a local favourite; refresh,
  last page and a chosen date load their addresses.
- Test tools: local favourites are stored in the host build's database and
  removed after each test; the cloud favourites page is the sample list
  page under a category panel. `ListScreenHost` can wait for other text
  than the sample's first gallery and opens a side sheet from an unlabelled
  button next to the avatar.
- Observation: a chosen date also sends `next=2`, as the catalog's seek
  transition always has.
- Checks: recording three times gave the same images and verifying passed,
  as did the gallery list tests on the shared host; full unit tests (164
  classes, 933 tests, 0 failures, also with `--rerun`), `spotlessCheck`
  and every bound lane.

C5 slice 19: the favourites' query runs in Rust.
`FavoritesScreen.kt` named the list after its category: a cloud category
by the name the site gave it, the local favourites (which also brought the
search bar back) or all cloud favourites; a keyword that was not blank
joined the name in the title. The local favourites searched on the device
and kept their place when they reloaded. The category sheet listed the
local favourites and, when signed in, all cloud favourites and the ten
categories, each picking its own category: the list loaded it, it was
remembered, the action button showed again and the sheet closed. A search
loaded the category with its keyword. Opening the search bar hid the
action button and cleared the selection; closing it showed the button.
The action buttons were shuffle on the local favourites, then go to,
refresh and last page: shuffle opened a random local favourite, go to
loaded from a picked date, refresh and a pulled list from the start, and
last page the oldest favourites.
- Contract: `eh_domain::screen::favorites` (V1, module `favoritesScreen`),
  stateless; a request may hold 1 KiB. Each request is a step with only the
  facts it reads: the category (local, all, or one of ten), whether the
  keyword is not blank, whether the user is signed in and whether the
  search bar opened. The names, counts, query, favourites and list stay on
  Android.
- Android: `FavoritesController` runs the effects in order through
  `FavoritesSteps`, which keeps the original's calls (the query builder,
  `Settings.recentFavCat`, the action button, the selection, the random
  local favourite, the date dialog). The heading, the sheet's rows and the
  action buttons are planned once per query or sign-in and worded on
  screen; the sheet still reads the names and counts each time it shows.
- Tests: Rust (9; a wire table of 23 cases; coverage 63/63 lines, 6/6
  functions), `FavoritesScreenBridgeTest` (6) and `FavoritesControllerTest`
  (8). The ten baselines and nine tests without a capture recorded in the
  slice 19 baselines pass unchanged through the host library. A negative
  check (shuffle offered on the cloud list in Rust, a picked category not
  remembered in the controller, a category named as the cloud on screen)
  failed the expected Rust, controller and screenshot tests. Adds the JNI
  transport and symbol, a host JNI smoke step and a coverage owner.
- Not moved here: selection and batch actions (download, delete, move),
  and the favourites' paging, which come next.
- Checks: full unit tests (166 classes, 947 tests, 0 failures, also with
  `--rerun`), `spotlessCheck`, every bound lane, core and Android clippy,
  rustdoc, the native workspace check, the format check, the symbol list,
  the twenty screen smoke tests and an `arm64-v8a` APK that exports the
  new symbol. Not run: CI, a release build, the other two ABIs and a device
  run.

C5 slice 20 baselines: the favourites' selection and batch actions
(`FavoritesScreen.kt`), recorded before their steps move.
- `FavoritesSelectionScreenshotTest`, seven baselines
  (`app/src/test/screenshots/favorites/`): one and all local favourites
  selected, the delete confirmation, the move dialog signed out (local
  favourites only) and signed in (the ten categories too), and the list after
  the main action button or the search bar closed the selection. Eleven tests
  without a capture check each step: a tap while selecting toggles a gallery
  and otherwise opens it; select all takes the loaded galleries; deleting
  local favourites removes them without a request, and deleting cloud ones
  sends their removal and reloads; moving local favourites to a category adds
  them on the site, then removes them, and a failed add keeps them; moving
  cloud favourites to local saves them, and between categories sends the move
  and reloads; moving to the same category sends nothing; download starts the
  download service once.
- Test tools: `FavoritesFixture.kt` holds the categories, the favourites page
  and the local favourites both favourites tests share, and `KeepFavorites`
  stores and removes them and puts back the settings and the search history.
  `ListScreenHost` taps the main action button and cancels a dialog.
- Observations: delete and move take the selection before they ask, so a
  cancelled delete or a move to the same category leaves nothing selected; a
  dismissed move dialog keeps it. Download's tip goes through `MainActivity`,
  which the test does not host, so the test checks the started service.
- Checks: recording three times gave the same images and verifying passed, as
  did the favourites' query and the gallery list tests on the shared host;
  full unit tests (167 classes, 965 tests, 0 failures, also with `--rerun`),
  `spotlessCheck` and every bound lane.

C5 slice 20: the favourites' selection and batch actions run in Rust.
`FavoritesScreen.kt` selected a gallery on a long press; while any was
selected a tap selected or deselected the gallery, otherwise it opened it.
The main action button opened or closed its menu and cleared the
selection. While galleries were selected the action button showed with its
menu open, a tap elsewhere did not close it, the drawer could not be
swiped open, and the buttons were select all (the loaded galleries),
download, delete and move. Download took the selection and downloaded it.
Delete took the selection, asked to confirm, planned the batch for the
list's category, ran it and reloaded the list when the plan said so. Move
asked where to (the local favourites and, when signed in, the ten
categories), took the selection, planned the batch to the picked category
and, unless the batch changed nothing, ran it and reloaded the list. A
failed batch showed its error and the steps went on.
- Contracts: `eh_domain::screen::list_selection` (V1, module
  `listSelection`, new), stateless; a request may hold 1 KiB. A tap, a
  long press, select all, the main action button and how the list shows
  carry only whether the list is selecting, whether the tapped item is and
  whether the menu opened. `DownloadsScreen.kt` selects the same way and
  can share it. `eh_domain::screen::favorites` gains the selection's
  buttons, download, delete and move, and the reports of a confirmed
  delete, a picked destination and a planned batch (whether it reloads the
  list). The batch itself is still planned by `eh_domain::favorite_batch`
  (`planFavoriteBatch`), and a picked row still becomes a category through
  `selectedBulkFavoriteDestination`.
- Android: `ListSelection` keeps the selected galleries by id and runs
  each selection effect; `planSelectionLook` gives how the list shows.
  `FavoritesController` runs the new effects through `FavoritesSteps`,
  which keeps the original's calls (taking the selection, the download,
  the confirmation and move dialogs, and the batch's database and site
  calls). The original gave the delete and the move each its own set of
  batch calls; they share one set now, and its guards still refuse the
  intents each button never plans, with the original's messages.
- Tests: Rust (list selection 6, favourites 12; wire tables of 12 and 35
  cases; coverage 28/28 lines, 3/3 functions and 76/76 lines, 6/6
  functions), `ListSelectionBridgeTest` (6), `ListSelectionTest` (4),
  `FavoritesScreenBridgeTest` (7) and `FavoritesControllerTest` (17). The
  slice 20 and slice 19 baselines and their checks pass unchanged through
  the host library. A negative check (in Rust, a tap on a selected gallery
  selecting it again and a move that changes nothing still running; in
  `ListSelection`, a deselect doing nothing; in the controller, the move
  planned as a delete; on screen, the local favourites named as the cloud
  in the move dialog) failed 4 Rust tests, 1 selection test, 3 controller
  tests and 8 screenshot tests. Adds the JNI transport and symbol, a host
  JNI smoke step and a coverage owner for `list_selection`.
- Not moved here: the favourites' paging and the shared list's pull, which
  come next; `DownloadsScreen`'s selection moves with that screen.
- Checks: full unit tests (169 classes, 985 tests, 0 failures), run twice,
  the second time with `--rerun` right after the test task; `spotlessCheck`,
  every bound lane, core and Android clippy, rustdoc, the native workspace
  check, the format check, the symbol list, the twenty-one screen smoke
  tests and an `arm64-v8a` APK that exports the new symbol. Not run: CI, a
  release build, the other two ABIs and a device run.
- Observation: Gradle applies `--rerun` to the task named just before it.
  Earlier slices ran `:app:testDefaultDebugUnitTest :app:spotlessCheck -q
  --rerun`, which reran only `spotlessCheck`, so their second unit test run
  reused the first run's results. From this slice the second run is
  `:app:testDefaultDebugUnitTest --rerun :app:spotlessCheck -q`; it took
  158 s and rewrote every report.

C5 slice 21 baselines: the favourites' paging (`FavoritesViewModel.kt`)
and the shared list's pull (`ui/main/GalleryList.kt`), recorded before
their steps move.
- `FavoritesPagingScreenshotTest`, three baselines
  (`app/src/test/screenshots/favorites/`): a cloud category's next pages,
  a next page that fails to load, and the end of the local favourites'
  pages. Five tests without a capture: a gallery that two pages list shows
  once; a failed page loads again on retry; last page loads the pages
  before it; a pull at the list's start reloads the category from the
  start; a pull while a page before the list failed loads that page again.
- `GalleryListPagingScreenshotTest` gains the same two pulls on the home
  list (9 tests; its two baselines are unchanged).
- Test tools: the category's pages link to each other as the site's do,
  and the oldest page repeats the newest page's first gallery. Forty-five
  more local favourites are stored one at a time, so each is newer than
  the one before, and removed after each test.
- Failed attempt: the first pull-retry tests made the page before the list
  unreachable before the list first loaded, so the first load stopped at
  that page and the tests timed out. They now break it only after the
  first load.
- Checks: recording three times gave the same images and verifying passed,
  as did the favourites' query and selection tests; full unit tests (170
  classes, 995 tests, 0 failures), run twice, the second time with
  `--rerun` right after the test task; `spotlessCheck` and every bound
  lane.

C5 slice 21: the favourites' paging and the shared list's pull run in
Rust. `FavoritesViewModel.kt` paged the local favourites twenty at a time
from the device: all of them, or those matching a keyword that was not
blank. A cloud category paged by the site's links as the gallery lists do
(a load before a page moved the query before its first gallery, a load
after it past its last, a first load with a key started before it),
dropped a gallery an earlier page of the same load had listed, and each
page it loaded remembered the categories' names and counts and their
total. `ui/main/GalleryList.kt`, which the gallery lists and the
favourites share, offered a pull only once the list's reload had settled;
a pull at the list's start asked the screen to reload, anywhere else it
loaded again what had failed, and the indicator showed until neither a
reload nor a load before the list ran.
- Contracts: `eh_domain::screen::list_pull` (V1, module `listPull`, new),
  stateless; a request may hold 1 KiB and carries only whether the reload
  has settled or whether the list is at its start.
  `eh_domain::screen::favorites` gains how a category pages, which local
  favourites load and what a loaded cloud page does. Each cloud load moves
  the query through `eh_domain::screen::list_paging` (by links), as the
  gallery lists' loads have since slice 18.
- Android: `FavoritesViewModel` builds the pager Rust picks and keeps the
  paging configs, the database's sources, the site request and the
  settings writes. `GalleryList` runs the pull's effects through
  `PullSteps` with `pullList`, which starts them at once, as the original
  set the indicator at once.
- Tests: Rust (list pull 5, favourites 13; wire tables of 6 and 42 cases;
  coverage 21/21 lines, 2/2 functions and 81/81 lines, 6/6 functions),
  `ListPullBridgeTest` (5), `ListPullTest` (3), `FavoritesScreenBridgeTest`
  (8) and `FavoritesControllerTest` (19). The slice 21 baselines, the
  gallery list's paging, query and screen baselines and the favourites'
  query and selection baselines pass unchanged through the host library.
  A negative check (in Rust, a pull at the start retrying and a cloud
  category keeping repeated galleries; in the view model, a load after a
  page moving before it and a local search loading every favourite) failed
  5 Rust tests and 10 screenshot tests (7 favourites paging, 2 gallery list
  pulls, 1 favourites query). Adds the JNI transport and symbol, a host JNI
  smoke step and a coverage owner for `list_pull`.
- Failed attempt: the first `ListPullTest` checked the indicator right
  after the loads settled, but `Dispatchers.Unconfined` queues the resumed
  steps until the test's own frame ends. `pullList` now returns its job
  and the test joins it.
- Formatting: `GalleryList.kt` and `FavoritesViewModel.kt` still had the
  original's four-space style. Touching them made `spotlessCheck` format
  each whole file (the ratchet), so most of their diff is indentation.
- `FavoritesScreen` has no steps left to move.
- Checks: full unit tests (172 classes, 1006 tests, 0 failures), run
  twice, the second time with `--rerun` right after the test task;
  `spotlessCheck`, every bound lane, core and Android clippy, rustdoc, the
  native workspace check, the format check, the symbol list, the
  twenty-two screen smoke tests and an `arm64-v8a` APK that exports the
  new symbol. Not run: CI, a release build, the other two ABIs and a
  device run.

C5 slice 22 baselines: the gallery comments (`GalleryCommentsScreen.kt`),
recorded before their steps move.
- `GalleryCommentsScreenshotTest`, seven baselines
  (`app/src/test/screenshots/gallery_comments/`): the comments, a
  comment's menu, the reply box, a comment being edited, the block
  confirmation, the vote details, and every comment once the older ones
  load. Twenty-three tests without a capture: no reply button when signed
  out; the author's menu offers an edit and a voted comment's offers to
  withdraw the vote; a reply posts the comment, empties the box and shows
  the list the site sends back; an edit posts the changed comment with its
  id; a failed edit keeps its draft until the reply button empties it, and
  the next post is a new comment; a failed reply keeps its draft; blocking
  a commenter stores the filter and hides their comments, and a cancelled
  block keeps them; a vote up votes, then reloads every comment, then says
  so; withdrawing and voting down say so; a failed vote and a vote whose
  reload fails both say the vote failed; copying copies the text; a failed
  load offers the older comments again; a pull reloads every comment; an
  author's name opens their uploads; an anchor scrolls to its comment and
  one to a missing comment does nothing; a gallery link opens the gallery,
  a link to this gallery's page opens the reader and any other link opens
  the browser.
- Test tools: `app/src/test/site/gallery_detail.html` is a gallery page
  whose comments each test builds; the app's engine parses it into the
  detail the screen reads. Votes go to the fake API, which answers as the
  site does, and a post adds the comment to the page. The filters a test
  stores are removed and the sign-in is put back.
- Failed attempts: the first anchor test found the last comment already on
  screen; three longer comments now push it below. The first failed-edit
  test waited for the reply's message while the failure's still showed,
  and a snackbar waits for the one before it; the test now lets the first
  one go.
- Checks: recording three times gave the same images and verifying passed;
  full unit tests (173 classes, 1036 tests, 0 failures), run twice, the
  second time with `--rerun` right after the test task; `spotlessCheck`
  and every bound lane.

C5 slice 22: the gallery comments run in Rust. `GalleryCommentsScreen.kt`
showed the reply button while signed in and not writing, and below the
comments left room for the open composer, or the composer's smallest height
once every comment showed. The reply button emptied a draft that edited a
comment before it opened the composer, and back closed it. Sending closed
the composer, cleared the focus and posted the draft; a post that went
through emptied the draft, showed the comments the site sent back and said
it was posted or edited, and a failed one kept the draft and said why. A
tapped comment offered its actions: copy; block, for a comment with an
author, once confirmed, which stored the filter, hid their comments and
said so; edit, which loaded the comment into the draft and opened the
composer; a vote, which voted, reloaded every comment and then said what
the vote did, or that it failed when either step failed; the vote details.
The more button and a pull reloaded every comment behind their indicators,
a failed load changing nothing. An author's name listed their uploads. A
tapped anchor scrolled to its comment, or did nothing when that comment was
not listed; any other link opened the reader for this gallery's pages,
else the app's screen for it, else the browser.
- Contracts: `eh_domain::screen::gallery_comments` (V1, module
  `galleryCommentsScreen`, new), stateless; a request may hold 1 KiB and
  carries only flags: signed in, writing, more to load, editing, failed,
  named, anchor and found. `eh_domain::gallery_actions` still lists a
  comment's actions, finds an anchor's comment and words a vote's result.
- Android: `GalleryCommentsController` runs the effects through
  `GalleryCommentsSteps`; each tap starts its steps at once in the
  screen's scope. A post, a vote and the reload after it report whether they
  failed, and Rust plans what follows. `planCommentsLook` gives the reply
  button and the room below the comments. Android keeps the comments, the
  draft, the gallery, the dialogs, the clipboard, the filter store and the
  site's requests; the post and the reloads run on the IO dispatcher, as the
  original's post, more button and pull did.
- Tests: Rust (9; a wire table of 35 cases; coverage 63/63 lines, 4/4
  functions), `GalleryCommentsScreenBridgeTest` (7) and
  `GalleryCommentsControllerTest` (17). The slice 22 baselines pass
  unchanged through the host library. A negative check (in Rust, a vote
  saying what it did without reloading and a reply keeping an edit's draft;
  in the controller, an anchor to a missing comment opening the link; on
  screen, blocking a commenter keeping only their comments) failed 3 Rust
  tests, 1 controller test and 5 screenshot tests. Adds the JNI transport
  and symbol, a host JNI smoke step and a coverage owner for
  `gallery_comments`.
- Failed attempt: core clippy rejected a Rust test helper that took a
  request by value (`needless_pass_by_value`); it takes a reference now.
- Still rendering only: how a comment shows its score and its last edit,
  and the links it marks (`commentLinks`, already Rust's).
- `GalleryCommentsScreen` has no steps left to move.
- Checks: full unit tests (175 classes, 1060 tests, 0 failures), run
  twice, the second time with `--rerun` right after the test task;
  `spotlessCheck`, every bound lane, core and Android clippy, rustdoc, the
  native workspace check, the format check, the symbol list, the
  twenty-three screen smoke tests and an `arm64-v8a` APK that exports the
  new symbol. Not run: CI, a release build, the other two ABIs and a device
  run.

C5 slice 23 baselines: the gallery actions every list shares
(`CommonOperations.kt`), recorded before their steps move.
- `CommonOperationsScreenshotTest`, seven baselines
  (`app/src/test/screenshots/common_operations/`): the long-press menu of
  a plain gallery and of a downloaded favourite, the label chooser, the
  favourite chooser for a new favourite and for a cloud favourite whose
  note the site sent, the removal confirmation and the label picker.
  Twenty-two tests without a capture: reading records the visit and opens
  the reader; a download without labels starts at once; a default label
  starts without asking; a missing default label asks, and a pick without
  the box forgets the default; a remembered pick becomes the default;
  existing downloads resume and new ones start, existing ones alone resume
  without asking and a forced download skips the labels; a removal keeps
  the file choice, a checked box is remembered and a cancelled removal
  keeps the download; several downloads are removed at once; a signed-out
  add saves a local favourite and removing a local favourite forgets it; a
  default category adds without asking, and a refused add changes nothing;
  a picked category sends the note, and picking local saves it locally;
  the chooser's remove row removes a cloud favourite; a move changes the
  label, a move to the default clears it and several downloads move at
  once.
- Test tools: the menu opens from the history screen; the steps only the
  detail and downloads screens start run from a bare host that calls them
  with its dialogs and activity. Downloads and labels are stored in the
  host build's database and handed to the download manager, the service
  starts are Robolectric's, and the fake site answers the favourite popup.
  Each test removes the history, favourites, downloads and labels it
  stored and puts back the settings the steps write.
- Checks: recording three times gave the same images and verifying passed;
  full unit tests (176 classes, 1089 tests, 0 failures), run twice, the
  second time with `--rerun` right after the test task; `spotlessCheck`
  and every bound lane.

C5 slice 23: the gallery actions every list shares run in Rust.
`CommonOperations.kt` offered a long-pressed gallery's actions in this order:
read; delete the download when downloaded, else download; remove from the
favourites when a favourite, else add; and move the download when
downloaded. Reading recorded the visit, then opened the reader. Adding or
removing a favourite said whether it worked once the change ran; a
dismissed chooser said nothing. A download asked for the notification
permission on Android 13 and later whatever the answer, resumed the
galleries already listed and, with no new gallery, only said they were
added; new galleries started in a usable default label, or without one when
forced or when there was no label to pick, else in the label picked from a
dialog whose box made it the default or forgot the default, then it said
so. A favourite change asked where to put the gallery only when
`eh_domain::entry_actions` said to, first loading a cloud favourite's note
when it was not loaded, then applied the slot and note picked, or else the
slot decided. A removal asked to confirm with a box to delete the files
that started as last time, remembered the box, then removed the download
with its files when checked; several downloads were removed together and
their files after them. A move asked for a label and moved the downloads,
leaving a gallery whose download was gone by then.
- Contracts: `eh_domain::screen::common_operations` (V1, module
  `commonOperations`, new), stateless; a request may hold 1 KiB and carries
  only flags: downloaded, favourited, adding, failed, notifications,
  existing, added, direct, default label, remember, chooser, fetch note,
  range, remove files and found. `eh_domain::entry_actions` still sorts
  the galleries and decides the label, the favourite slot and the picked
  rows.
- Android: `CommonOperations` runs the effects through
  `CommonOperationsSteps`; the shared functions keep their signatures and
  run it with the screen's dialogs, and the activity and navigator when the
  caller has them. A favourite change and the label, slot and removal
  dialogs report what they found, and Rust plans what follows. Android keeps
  the galleries, labels, settings, dialogs, the download service and the
  site's requests. `removeFromFavorites`, which only the menu used, is now
  the menu's removal step.
- Tests: Rust (10; a wire table of 39 cases; coverage 102/102 lines, 7/7
  functions), `CommonOperationsScreenBridgeTest` (6) and
  `CommonOperationsControllerTest` (18, with the host library for
  `entry_actions`). The slice 23 baselines pass unchanged through the host
  library, as do the favourites' selection tests. A negative check (in
  Rust, a remembered label forgotten; in the controller, a default label
  started without it; on screen, the downloaded check inverted) failed 2
  Rust tests, 1 controller test and 13 screenshot and interaction tests.
  Adds the JNI transport and symbol, a host JNI smoke step and a coverage
  owner for `common_operations`.
- Failed attempts: the rewritten `CommonOperations.kt` first went to a
  path under the repository that repeated its root, so the compile passed
  on the old file; it was moved over the real file and the stray directory
  removed. `bgWork` needs the dialogs as its context; the note load runs
  with them.
- Observed in full runs, not caused by this slice: under another
  project's heavy load, list tests timed out waiting for their first page
  and a timed-out cloud favourites test left the sign-in on, failing later
  gallery list and EH settings baselines; `DownloadScreenScreenshotTest`'s
  `atTheDefaultDirectoryTheWarningOnlyCancels` failed twice in full runs
  (a reset offered at the default directory) but passed seven times alone
  and after this slice's tests. Follow-up: find what makes the default
  directory differ from the location in a full run.
- `CommonOperations` has no steps left to move; `awaitSelectDate` and
  `showRestartDialog` are dialogs only.
- Checks: full unit tests (178 classes, 1113 tests, 0 failures), run twice
  in a row with `--rerun` right after the test task once the load
  dropped; `spotlessCheck`, every bound lane, core and Android clippy,
  rustdoc, the native workspace check, the format check, the symbol list,
  the twenty-four screen smoke tests and an `arm64-v8a` APK that exports
  the new symbol. Not run: CI, a release build, the other two ABIs and a
  device run.

Test fix: `DownloadScreenScreenshotTest` waits for the fields of the download
location it writes.
- `atTheDefaultDirectoryTheWarningOnlyCancels` failed in five of eight full
  runs while slice 24's baselines were checked, and twice in slice 23: the
  warning offered a reset at the default directory. Logging a failing run
  showed why. The location setter writes its five fields separately, as
  `Settings.edit` runs each delegate's own background write. The test waited
  for the location to read as the default directory, which it did at once:
  the stored location was unset, and an unset location reads as the default
  directory. The screen then read the location halfway through the writes,
  with the scheme written and the path not, as `.`, and offered the reset.
- `useLocation` now waits for the five fields it writes. Only the test
  changes.
- Found: the app's `downloadLocation` setter makes the same five unordered
  writes, so for a moment a reader can see a half-written location. It
  settles once they land. Follow-up; not changed here.
- Checks: full unit tests (178 classes, 1113 tests, 0 failures), run twice
  with `--rerun` right after the test task, in a worktree of this commit;
  `spotlessCheck` and every bound lane.

C5 slice 24 baselines: the gallery detail screen's load and toolbar
(`GalleryDetailScreen.kt`), recorded before they move.
- `GalleryDetailScreenshotTest`, ten baselines
  (`app/src/test/screenshots/gallery_detail/`): the loaded gallery on a
  phone and a tablet, a failed load opened from a list (the listed gallery
  with the error below its buttons) and from a link (the error alone), the
  overflow menu on a phone and a tablet, the add tag dialog with a tag
  added, the clear cache confirmation, the export's "download first"
  dialog and the snackbar a link to a page shows.
- Nineteen tests without a capture: a loaded page is cached and recorded
  in the history; a cached page asks the site nothing and is recorded; a
  failed load records the listed gallery, and a failed link load records
  nothing; the error retries; refresh loads the page again; share sends
  the link and remembers it for the clipboard check; a guest is asked to
  sign in before adding a tag; added tags are voted up together and the
  tags the site answers show; no tag, a cancelled dialog or a failed vote
  changes nothing; clearing the cache says so and a cancelled clear says
  nothing; "open with other app" opens the link; an unfinished download
  cannot export; an export writes the picked document and says so, a
  dismissed picker exports nothing, and a failed export removes the
  document and says so; the snackbar's read opens the reader at the page,
  and the first page offers no snackbar.
- Test tools: the fake site answers the gallery's page (the shared sample
  page, with a comment block and one page so its one preview is all the
  previews) and the tag vote; a guest's page has no API user. The export
  mounts Robolectric's external storage so the default download directory
  is used, stores a finished download with its archive there, and answers
  the document picker. Robolectric's `Os.sendfile` copies nothing, so the
  export checks the document exists, not its bytes. Removing the download
  in `@After` runs off the main thread while the main thread keeps
  running: the removal tells the screen's download state, which hears it
  on the main thread, and blocking that thread deadlocked the first run.
- Checks: recording three times gave the same images and verifying passed;
  full unit tests (179 classes, 1142 tests, 0 failures), run twice, the
  second time with `--rerun` right after the test task; `spotlessCheck`
  and every bound lane. Full runs before the download screen test's fix
  failed only that test.

C5 slice 24 state: the gallery detail screen's load and toolbar run in Rust.
- The load takes the cached page first, else fetches it, caches it and
  records it in the history, then shows it; a failed load records the
  gallery the list gave, when there is one, and shows the error, which
  retries by clearing itself. A shown page preloads its previews when the
  setting asks. Share sends the link and remembers it for the clipboard
  check; add tag asks a guest to sign in, else asks for tags and votes them
  up together, and a vote caches and shows the tags the site answers or
  says why it failed; refresh forgets the cached page and shows the listed
  gallery; clearing the image cache asks first; "open with other app" opens
  the link; an export needs a finished download, a picked document and the
  download's directory, and removes the document when it fails. A link to a
  page offers to read from it.
- Contracts: `eh_domain::screen::gallery_detail` (V1, module
  `galleryDetailScreen`, new), stateless; a request may hold 1 KiB and
  carries only flags: shown, cached, failed, listed, preload, loaded, guest,
  empty, finished, chosen, dirname, linked and read.
- Android: `GalleryDetailFlow` runs the effects through
  `GalleryDetailSteps`; the screen's steps hold the activity, the
  snackbars, the dialogs, the navigator and the gallery and error states.
  The tag actions in the detail body vote through the same step. Android
  keeps the gallery, the cache, the history, the dialogs, the download and
  the site's requests.
- What changed besides the owner: the load is an effect keyed on whether a
  detail and an error show, rather than an effect that enters the
  composition while neither does; it starts at the same moments. Add tag and
  clear cache start their coroutine before the page loads too, and Rust
  answers nothing; the read-from step runs for every gallery, and Rust
  answers nothing unless a link opened a page. A voted page is cached under
  its own gallery id, which is the screen's. An export failure logs under
  the steps class's tag.
- Tests: Rust (12; a wire table of 37 cases; coverage 65/65 lines, 4/4
  functions), `GalleryDetailScreenBridgeTest` (7) and
  `GalleryDetailControllerTest` (17). The slice 24 baselines pass unchanged
  through the host library. A negative check (in Rust, share without
  remembering the link; in the controller, the listed gallery's fact
  inverted; on screen, share doing nothing) failed 2 Rust tests, 1
  controller test and 4 screenshot and interaction tests. Adds the JNI
  transport and symbol, a host JNI smoke step and a coverage owner for
  `gallery_detail`.
- Failed attempts: the module was first named `galleryDetail`, which the
  gallery page parser's envelope already uses; it was renamed and the wire
  table regenerated. `imageRequest` needs a context, so the preload runs
  with the activity. Clippy rejected a test helper that listed the
  request's fields out of order.
- Checks: full unit tests (181 classes, 1166 tests, 0 failures), run
  twice, the second time with `--rerun` right after the test task;
  `spotlessCheck`, every bound lane, core and Android clippy, rustdoc, the
  native workspace check, the format check, the symbol list, the
  twenty-five screen smoke tests and an `arm64-v8a` APK that exports the
  new symbol. Not run: CI, a release build, the other two ABIs and a device
  run.

C5 slice 25 baselines: the gallery detail body's buttons, chips and rating
(`GalleryDetailContent.kt`), recorded before they move.
- `GalleryDetailBodyScreenshotTest`, six baselines
  (`app/src/test/screenshots/gallery_detail_body/`): the read button at a
  stored read progress, the removal dialog the download button shows for a
  stored download, the uploader filter's confirmation, the information
  sheet, the rating dialog, and the new rating with its snackbar.
- Fourteen tests without a capture: read opens the reader where reading
  stopped; read waits for the page, unless the gallery is downloaded; the
  download button starts a download and waits for the page; the category
  and uploader chips list the category and the uploader's galleries, and a
  private gallery or a disowned uploader lists and filters nothing;
  filtering the uploader adds the filter and a cancelled filter adds
  nothing; a rating sends the chosen rating and keeps the site's answer, a
  failed one says so, a guest is asked to sign in first and a dismissed
  dialog sends nothing.
- Test tools: the fake site answers the gallery's page and the rating; the
  download service is Robolectric's, which records what it was asked. A
  read progress needs the gallery stored first. The uploader chip is tapped
  at its end: its middle is in the block icon's touch target.
- Checks: recording three times gave the same images and verifying passed;
  full unit tests (182 classes, 1186 tests, 0 failures), run twice, the
  second time with `--rerun` right after the test task; `spotlessCheck`
  and every bound lane.

C5 slice 25 (Rust only): the gallery detail body's buttons, chips and rating
decide in Rust. The Kotlin screen keeps its own logic: the operator withdrew
the JNI and Kotlin wiring on 2026-12-14 and moved new work to the pure Rust
application, so only the owner lands.
- Read needs the loaded page or a download; download starts once the page is
  loaded, or asks before removing a stored download; the category chip lists
  a listed category only, the uploader chip lists and filters a named
  uploader only (not a private gallery or "(Disowned)"); the information
  sheet needs the page; rating asks a guest to sign in, sends the chosen
  rating, keeps the site's answer and says whether it failed.
- Contracts: `eh_domain::screen::gallery_detail_body` (V1, module
  `galleryDetailBody`, new), stateless; a request may hold 4 KiB and carries
  the loaded, downloaded, guest and failed flags, the category and the
  uploader.
- Tests: Rust (9; a wire table of 28 cases; coverage 49/49 lines, 6/6
  functions). Adds a coverage owner for `gallery_detail_body`; no JNI
  transport, symbol or smoke step.
- Failed attempts: `const fn` test helpers failed to compile (E0493) and
  became plain functions. Clippy rejected the request's four flags
  (`struct_excessive_bools`); it carries the same allow as the other screen
  requests.
- Checks: core and Android clippy, rustdoc, the format check, the screen
  coverage owners, the Rust unit tests (816), the native workspace check and
  every bound lane, after the allow. Full unit tests (182 classes, 1186
  tests, 0 failures), run twice, the second time with `--rerun` right after
  the test task, ran before the allow was added; the allow changes no code.
  Not run: CI, an APK and a device run.

## Earlier direction (2026-10-29)

Full Rust application development is **paused at the operator's request**, at
`253852b49`. Retain the accepted `native/` foundation and isolated pending work;
do not continue F0–F8 implementation or the queued favorite-policy integration.

The operator subsequently approved implementing the five bounded follow-up
migrations in the existing Android application, reusing `app/src/main/rust/`:
recovery mapping, download file rules, update packages, crop policy and comment
preprocessing. The original Android UI, platform services and storage remain in
place. This approval does not resume `native/` or its queued favorite-policy work.
Those five slices are implemented and host/ABI validated. After the follow-on
audit, the operator approved the next three groups: startup state projection,
search/pagination state, and label/entry-action planning. Implementation now uses
four additional domain owners (`download_startup`, `catalog_state`, `label_rules`,
`entry_actions`) and five JNI V1 endpoints in the original app. Validation passed:
607 Rust tests, 442 JVM tests per Android flavor, 100%
line/function coverage for each new owner, and four verified ARM64/x86_64 APKs.
Device test sources compile; no device was connected. Full evidence is recorded
in the migration audit. Recovery merge, reader interaction and thumbnail flow
remain later candidates.

After that review, the operator approved its first three groups. The third
batch now connects favorite date/last-page navigation, quick-search creation and
batched duplicate checks, shared list positions, label editor/settings menus,
and bulk favorites/local-favorite overlays. It adds `quick_search`, `list_order`
and `favorite_batch` owners while reusing the existing catalog/library/label
contracts. Validation passed: 620 Rust tests, 458 JVM tests per flavor,
100% production
line/function coverage for each new owner, and four verified ARM64/x86_64 APKs
with exact 130/129 exports. Device tests compile; no device was connected.
Recovery transaction merges, reader interactions and thumbnail flow remain later
work; `native/` development stays paused.

The operator then approved the fourth audit's first three groups. The fourth
batch now implements recovery formal merges/staging/finalization, reader
source/mode/discrete navigation, and thumbnail phases through three new domain
owners and three JNI V1 endpoints. Room retains the transaction and rechecks;
Android retains loader/animation/cache/filesystem effects. Reader navigation
objects retain their effective-mode identity, including equivalent default and
explicit preferences. Five old region definitions and their unused inversion
helper are replaced by the Rust region policy.

Validation passed: 634 Rust tests, 474 JVM tests per flavor, 100% independent
line/function coverage for all three new owners, 14 host JNI fixtures and four
verified ARM64/x86_64 APKs with exact 133/132 exports. Strict Clippy/rustdoc,
scoped Spotless and CI script checks passed; Android lint reported zero errors
and the same two existing warnings. Both device-test variants
compile; no device was connected, so actual Room rollback and UI/SAF runtime
cases remain unexecuted. A stale core/data DEX cache referenced the old workspace;
cleaning that module's generated output and rebuilding without the build cache
resolved it. All 1,781 frozen source/config hashes were unchanged during APK verification;
the 414 native files and prior three batches are preserved.

Next audit candidates are detail-preview integer paging, comment/tag/rating UI
policies, and settings/display rules. These are not part of the fourth batch;
full Rust application development stays paused.

Fifth batch (2026-12-11): the operator asked to migrate every remaining rule the
audit judged worthwhile. Three new owners (`preview_paging`, `gallery_actions`,
`display_rules`) and four JNI V1 endpoints now carry detail-preview paging,
comment/tag action menus, vote-status rows, comment anchors, rating buckets,
archive option labels and download sort flags. Favorite slot defaults/sums and
SessionController generations were evaluated and left in Kotlin. Validation:
652 Rust tests, 488 JVM tests per flavor, 100% line/function coverage per new
owner, 17 host JNI oracles, lint with the two existing warnings, and four
ARM64/x86_64 debug APKs with exact V1 exports (136/135 Java exports). Device
test sources compile; no device was connected.

Feature removal (2026-12-11): at the operator's request the download recovery
family (scan-and-recover, pending recovery items, reload metadata, restore
download items, clear download redundancy), QUIC support and extraneous-ad
blocking were removed with every owner, JNI export, resource, test, fixture
and gate that only served them. The `DOWNLOAD_RECOVERY_CANDIDATES` table is
dropped by a 24→25 auto-migration; the local-directory reader and the
`local_pages`, `qr` and `recovery*` Rust owners are gone. Validation: 585
Rust tests, 442 JVM tests per flavor, 15 host JNI fixtures, owner coverage
gates, Android-target Clippy and a passing `assembleRelease` with exact
exports. `native/` is unchanged.
See the 2026-10-29 audit and implementation record in the
[migration boundary audit](history/audits/rust-migration-2026-10-06.md).

Redundancy cleanup (2026-12-11): a CodeGraph plus identifier-frequency audit
removed production code with no production caller. This covered the Kotlin
QuickSearch match bridge and its `nativePlanQuickSearchMatchV1` export, the
legacy download comparator and filter chain, the test-only GitHub
release/artifact selection models and `selectUpdateBinary`, and the unused
`DownloadTask`/`SessionState` contracts. It also removed unused
WebView-navigator and scrollbar fork API, nine unreferenced strings, and
assorted helpers. The updater CBOR contract and goldens are unchanged.
Validation: Rust tests, host and Android Clippy, 433 JVM tests per flavor,
host JNI fixtures, owner coverage gates, lint and `assembleRelease` with
exact JNI exports.

Original full-application target, currently paused: entire project-owned
application in Rust, original UI and interactions preserved, one completed
feature per commit, parallel isolated work
approved. Existing app/data/user edits remain protected. This is not permission
for production cutover, network credentials, data migration on live files or
publishing/installing APKs.

## Accepted foundation (2026-10-07)

`native/` is a separate diagnostic application, not the original product UI.
Implemented: GameActivity/real AccessKit adapter binding, standalone build and
package checks for ARM64/x86_64/ARMv7; direct Rust navigation parser; original login
interaction reducer, measured layout contract and original-vector renderer;
source-bound resources and dependency provenance; one-owner raw Android input
hook and full UTF-16 transport; diagnostic one-shot runtime, local callback lease
checks, error/exit cleanup and independent native-buffer reset ownership.

Latest foundation gate: 55 native Rust tests; Python suites scripts42/parity30/
fork6; pure IME session100% line/function coverage; host/ARM64 Android all-target
Clippy clean; three-ABI debug APK and v1/v2 signature checks pass. Independent
review165c3850-149a-4dfd-8c44-23304459593d found no issues for bounded diagnostic
prototype only. Logs under ignored `native/build/logs/ime-*`. Source/fork archive
byte audit covers217 files, only two upstream sources changed.

**No device gates run.** Build/host/source tests do not prove original UI, IME,
TalkBack, secure text, autofill, typography, lifecycle, GPU or performance parity.

## Feature board

| Feature | Code / host evidence | Product / device gate | Commit policy |
| --- | --- | --- | --- |
| Existing Rust core and seven category rules | Already production-wired in original app; prior audit records retained | Original Android effect/device gates remain | Existing commits retained |
| Isolated Rust foundation | Accepted bounded diagnostic slice, gates above | Not production screen or cutover | Committed `858529fe3` |
| DataStore preference format and Rust file runtime | Accepted valid-UTF8 codec + synthetic host store: 38 actual JVM cases, 25 focused Rust tests, 9 checker tests; owner lines98.64%/functions98.08% | Android storage, malformed-UTF8 equivalence, settings defaults/UI/upgrade and device durability pending; no live paths | Committed `1931379ed`; no product completion claim |
| Original secure-text behavior | Accepted source-bound policy: 12 Rust tests, 17 whole-class pinned proofs, 24 drift/checker tests; owner lines98.50%/functions100% | Actual IME/edit/render/autofill and timer delivery still pending; helper is not password widget | Committed `af7c40ea9`; no product completion claim |
| Pinned JVM UTF8 replacement helper | Accepted standalone host foundation: 258,862 generated PreferenceMap value/set cases, 5 Rust tests, 14 proof/runtime tests; owner lines98.39%/functions100% | Original preference codec unchanged; Android libcore/device proof and production consumer integration open | Committed `f665e62eb`; no product completion claim |
| SQLite data compatibility | Accepted original23-schema/FTS host foundation: 5 Rust tests, 40 Python negatives, actual SQLite differential; owner lines/functions100%; independent parent recheck passed | No persistent engine, migrations, live DB, Room/device or destructive operations | Committed `1d7125e93`; no engine/product completion claim |
| Safe private preference descriptors and locks | Accepted exact rustix1.1.5 Linux/Android descriptor seam, stable crash-released lock inode, no-follow/FIFO rejection and anchored atomic fixture updates;125 aggregate Rust; runtime100%/lock99.20% line and100% function gates | Actual Android locks/storage, power loss, retained bare-fork descriptors, MSRV1.95 and full F1/settings/UI remain open | Own bounded filesystem feature commit; no product cutover |
| Favorite name/count snapshot policy | Reviewed isolated ten-key/default/read-only Number.intValue projections and owned exact-ten atomic plans;356 JVM records/9 favorite tests;69/69 lines14/14 functions; declaration excerpt P2 closed | Current-root reconciliation/replay/integration pending; per-index concurrency, persistence/flows/UI/Android/device/full F1 not accepted | Not committed; retain frozen original source and disclosed failures |
| Full F1–F8 application responsibilities | Pending; reuse existing Rust owners | All original behavior/data/device/cutover obligations open | One finished bounded feature per commit |

Secure-text integration gate (2026-10-07): prior P1 proof gaps and P2 toolbar
wording resolved; independent re-review6eedbd1b-32c0-41cf-9fa1-06f6db0f88f0
accepts source/policy seam only. Parent reran 67 native Rust tests, strict host
Clippy, source/checker/owner gates and three-ABI APK/signature validation. APK
not installed. Complete class proofs preserve original 13 class identities and
add four helpers/mode classes from the same pinned artifact; no Cargo/source
version substitution. Logs: ignored `native/build/logs/secure-final-*`.

Preferences integration gate (2026-10-07): duplicate effective-unset P1 fixed
and independently rechecked31faf9f9-4194-4d13-9dcd-e6c1dc4a0ca0; parent
registration/checker/evidence delta approvedfd13ad1d-f97e-4200-ae4a-0286f8b34329,
final formatted-zero checker fix approved536a57d7-1591-49d4-817c-500ec4359925.
Parent reran 97 aggregate native Rust tests, strict host Clippy, Python suites
42/30/6/24/9, exact JVM replay/owner coverage and three-ABI APK/signature checks.
Root application never calls fixture storage. Logs: ignored
`native/build/logs/preferences-final-*`. These checks do not accept Android
persistence, full F1, minimum-toolchain execution or original UI/device behavior.

JVM UTF8 integration gate (2026-10-07): original decoder/Oracle/golden/JDK/cache
identities unchanged, pinned absolute JVM launchers retained. Parent separately
preserves exact archived92 isolation inventory and live-checks77 original parser/
bytecode/fixture inputs; no rollback or relabeling of accepted preference proofs.
Rejected output directories/symlink/traversal cannot receive failure ledgers;
JSON errors remain payload-free. Parent integration review
c301a6ea-fcdd-4d1b-a1e2-76e9b71b3599 accepts standalone host foundation with no
P0/P1. Its clean-checkout oracle prerequisite P2 is fixed in native/README.md.
Parent reran 102 aggregate native Rust tests, strict all-target Clippy, exact
258,862-case JVM replay/owner coverage,14 proof tests, unchanged38-case preference
replay and three-ABI APK/v1-v2 validation. Logs: ignored
`native/build/logs/jvm-utf8-parent-*`. Original value/key decoding and all UI/
Android behavior remain unswitched; host JDK proof is not Android libcore proof.

Schema parent gate (2026-10-07): exact original Rust module/generated descriptors/
tests/SQL/source inventory/frozen fixtures copied; restored verifier retains
original SHA `af2ef2c6…`. Library registration and owned checker/docs manifests
explicitly rebound, not source/golden identity. Parent normalizes parser failures
and executes user_version from retained constant statement table after existing
integer/namespace validation; one direct negative added. Actual23-version compiled
Rust-to-SQLite differential,5Rust/40Python,100% owner gate,107aggregateRust,
strict all-target Clippy and three-ABI APK/v1-v2 pass. Earlier preferences38/
JVM UTF8258,862 replays remain exact. Logs: ignored
`native/build/logs/schema-parent-*`. Independent current-root integration review
ee53fc4a-2998-412d-889d-83b596a12fb6 found no issues and accepts host foundation
only. Missing Eh1–3, migrations/persistent engine and Android/Room/UI gates open.

Filesystem parent gate (2026-10-07): private proof packaging/binding P1s and
production-only coverage P2 closed by b0653c8c-34ca-4885-b4b5-ba6b3b20926c.
Current parent integrates exact reviewed owner/tests/Cargo bytes, preserving
current UTF8/schema modules and original codec byte region/JVM goldens. Exactly
one existing rustix1.1.5 target dependency/root edge; no package/version/checksum
or other-edge changes. Native-library registration and selected owned input
hashes reconciled; secure-text classes/cases and schema data unchanged. Three JSON
parse sites now normalize payload-free failures; direct negative raises checker
suite to12. Original codec checker9 retained. Source-only Python-B replay depends
on no generated cache; actual source/test mismatches and omitted bindings reject.

Parent125 aggregate Rust tests, focused52-command replay, repeated kernel/process
stress, exact preferences/JVM UTF8/23-schema regressions and all-target strict
Clippy completion passed. Dead-code warnings retained, not warning-free claim.
Runtime51/51lines5/5functions; production lock124/125lines14/14functions. Review
af0de463-887a-4177-95a2-b5b0f2733888 accepts source/host integration with notes.

ABI evidence correction: initial `--jobs 2` builder invocation was arm64-only;
its claimed three-ABI APK result explicitly withdrawn. Fresh command repeats
`--abi arm64-v8a --abi armeabi-v7a --abi x86_64 --jobs 2`, passes actual build,
GameActivity JNI staging, APK library/ELF/frame-class/signature/alignment/identity
checks. Exact argv/result/source/library/APK identity packet retained under
ignored `native/build/logs/preference-lock-parent-three-abi-proof.json`; old log
preserved. Targeted reviewer89e0e69d-e59c-495c-877a-463e5cdfd387 closes this P2;
new evidence is not retroactive pass. No install/device/runtime/power-loss,
arbitrary bare-fork, MSRV1.95, global-cache isolation, product/UI/full F1 acceptance.

Queued integration (paused): original favorite snapshot policy. Real pinned
compiler/JVM Number.intValue discovery supersedes parent's early nonInteger rejection
assumption; stored numeric kind/bits/wire remain unchanged. Fresh isolated review
fee6a7e2-764d-4821-9029-bb016f41d79f accepts bounded policy with notes; parent
adds exact original declarations73-74 while retaining historical omission,
targeted recheckb9c68002-055c-4994-b09a-71ab7c85c11c closes excerpt P2. Initial
rustup/network attempt, imported-test output violation, timeout, moving-root hash
assertion and generic-stdout misplacement remain disclosed failures. Snapshot
proof never relabeled current-root/UI/storage/device completion.

Resource failures
are not accepted work: temporary storage was exhausted, two workers paused or
failed before validation. Parent preserved partial source and moved only owned
generated caches to private disk storage; retained native runs recover and rerun
all gates before review/integration. No execution-mode fallback or user-data use.

Parent serializes integration and commits. Workers own disjoint isolated
snapshots; no shared root writes, commits, installs, credential use or live data.
Reports and gate logs remain outside tracked source. Exact completed commits are
reported through Git history; pending sub-features are not renamed completed.

References: [full responsibility map](roadmap.md), [original UI contract](ui-parity.md),
[ADR0008](adr/0008-full-rust-application.md), [checks](../README.md).
