# Rust application bootstrap

**Not a feature-complete EhViewer replacement.** This is an isolated foundation
for the [full Rust rewrite](../docs/rewrite/full-rust.md). Product UI must match
the [original presentation and interaction contracts](../docs/rewrite/ui-parity.md).
Stock egui controls are not accepted as equivalent Material3 widgets.

Since [ADR 0009](../docs/rewrite/adr/0009-compose-rendering-rust-core.md)
(2026-12-12) the existing Compose screens render the application over Rust-owned
state and effects. The UI-independent crates here (`ehviewer-database`,
`ehviewer-storage`, `ehviewer-preferences`, the SignIn reducer and secure-text
policy) are product owners on that path. The egui/`GameActivity` parts
(`apps/ehviewer`, `ehviewer-ui`, `ehviewer-android`, the text-input IME
transport, `android/`, `vendor/winit`) are frozen as the reference spike for a
later Rust renderer: they keep compiling and their gates keep running, without
new screens.

## Layout

Virtual Cargo workspace: `apps/ehviewer` is the composition root (library
`eh_native`, loaded as `libeh_native.so`); `crates/` holds `ehviewer-ui`,
`ehviewer-signin`, `ehviewer-text-input`, `ehviewer-preferences`,
`ehviewer-database`, `ehviewer-storage` and `ehviewer-android`. Layers, dependency direction and
enforced layout rules: [docs/architecture.md](docs/architecture.md). Each package
has its own README.

## Current implementation

- Rust egui/eframe diagnostic UI and direct in-process `eh_net` URL parsing.
- Android GameActivity/Glow entry; one project-owned Java class only loads the
  native library and inherits platform lifecycle/input integration.
- Explicit `accesskit_winit/accesskit_android` plus embedded AccessKit framework
  DEX in the Rust dependency. Cargo's resolved target features are checked.
  Enabling eframe's generic AccessKit feature alone selects Android's no-op
  adapter; that configuration is rejected.
- Pure Rust original sign-in interaction reducer and 18 regressions. It owns
  no credentials, HTTP, cookies or session authority. **It is not yet connected
  to a product SignIn renderer/authentication runtime.**
- Source-bound original sign-in layout, vector/license, 12 locales, errors and
  theme references under `parity/`. Text is raw resource XML, not a claim that
  Android locale/escape resolution has been reproduced.
- Original-vector Rust renderer and source-drift/code-generation check. Diagnostic asset view only, not the product sign-in page or pixel equivalence.
- Pure Rust source-anchored logical-dp placement, 19 regressions, measured-widget boundary and one shared expanded scroll. Density rounding and real Material measurements remain unaccepted.
- Pinned Compose secure-text metadata policy, 12 Rust regressions and 17 complete class proofs with 24 drift/checker tests. Preserves 1500ms reveal, UTF-16/codepoint quirks, mode/platform/focus rules and redacted state. Not wired into product renderer or IME; clipboard, undo, autofill and timer-delivery acceptance remain open. See `parity/secure-text/README.md`.
- C3 slice 1: DataStore Preferences 1.2.1 as shipped. The codec follows `PreferencesSerializer` over protobuf-lite's stream parser (first key position and last value, strict keys, JVM replacement decoding of values and set members, unknown fields dropped, the parser's end-of-input and group tolerances, `MutablePreferences.equals`) and reproduces the JVM's bytes; `PreferencesFile` is `DataStoreImpl` over `FileStorage` in one process (cached read, write only when changed, `<file>.tmp` synced and renamed, no lock file or directory sync, the same cache state after a failed write or rename) plus the `SharedPreferencesMigration` merge. 183 pinned serializer cases replayed. C3 slice 2 moves `Settings` and the `Remembered` store onto it through `eh_ffi`: updates and initialization start from an uncached read of the file, and writes count the coordinator's version. Kotlin's `RustPreferencesDataStore` keeps `DataStoreImpl`'s locks, cache states and data flow. 10 store tests; owners `preferences.rs` 132/132, `wire.rs` 233/233 and `store.rs` 111/112 lines, all functions. See `parity/datastore-serializer/README.md`.
- Bounded std-only pinned-JVM UTF8 replacement decoder, 258,862 real generated PreferenceMap value/set cases, 5 Rust regressions and 14 proof/runtime tests. One-MiB input/output bounds and redacted errors; the preferences codec uses it for string values and set members, keys stay strict UTF-8. Host JDK proof is not Android libcore/device parity. See `parity/jvm-utf8/README.md`.
- Source-bound original Room schemas/FTS contracts: EhDatabase4–25 and SearchDatabase1–2, 24 exact immutable descriptors with Room identity and legacy identity, 7 Rust tests, 42 Python negatives and actual compiled-Rust-to-SQLite differential. Preserves identities, LONG/type/nullability, indices/FKs/triggers/ordering and redacted diagnostics. No SQLite Rust engine, migration, application DB path or Room/device parity. See `parity/database-schema/README.md`.
- F1 slice 1: bundled-`SQLite` (`rusqlite` 0.44.0, `SQLite` 3.55.0) read-only identification of Room database copies by exact `user_version` and Room identity for every retained version; 8 Rust tests, owner 84/84 lines and 12/12 functions. Quiescent copies open `immutable` (no sidecars, unchanged bytes); committed WAL frames are read without checkpointing. Room's legacy identity hash is accepted (derived per version with room-compiler 2.8.4's algorithm, cross-checked against generated code for EhDatabase 24/25 and SearchDatabase 2); Room's missing-identity schema validation fails closed. F1 slice 3 reads quick searches, filters and download labels with the verbatim SQL and column mapping of the Room-generated DAOs (Kotlin `toInt()` wrapping, `FilterMode` ordinals), current version only, 7 Rust tests. F1 slice 4 reads galleries, history, local favorites and reading progress through the non-paging `GalleryDao`/`HistoryDao`/`LocalFavoritesDao`/`ProgressDao` queries (`SimpleTagsConverter`, `Double.toFloat()` ratings, Room's empty-result defaults), 8 Rust tests. F1 slice 5 reads downloads, their `@Relation` galleries/artists (one read transaction, Room's 999-key relation batches), label/artist counts and download directories, 11 Rust tests; owners downloads 109/109, inspection 84/84, library 80/80, lists 45/45, query 64/64 and getters 44/44 lines, all functions covered. F1 slice 6 registers Android's ICU `LIKE` on every storage connection (port of SQLite 3.55.0 `icuLikeCompare`, Unicode 16.0.0 simple folding; equal to ICU 76 for every code point and to the C code on 1,510 differential cases) and reads search suggestions and label searches. F1 slice 7 ports room-paging 2.8.4's `LimitOffsetPagingSource` for the history/local-favorite lazy lists (with the `GALLERIES_FTS MATCH` title; equal to the pinned jars on 3,250 oracle cases), offset pages and `FilterDao.load`, and builds the bundled engine without `SQLITE_ENABLE_FTS3_PARENTHESIS` like AOSP (repository `.cargo/config.toml`; connections fail closed otherwise). F1 slice 8 opens writable copies of the current version configured like the platform build and Room 2.8.4 (foreign keys off then on for EhDatabase only, legacy ALTER TABLE, secure delete, busy timeout 3,000 ms, WAL/NORMAL or TRUNCATE/FULL, tracker pragmas) and writes quick searches, filters and download labels through the generated insert/update/delete/fill statements, one `BEGIN IMMEDIATE` transaction per DAO call, plus the `EhDB` operations built from them; owners `lists/writes.rs` and `room_writes` 100%, `writer` 93/96 lines and all functions (unreached: the engine refusal, a journal mode applied without error but different, and a busy timeout already at 3,000 ms after the platform default). F1 slice 9 writes galleries, history, local favorites and reading progress through the generated adapters, including Room's upsert (insert, then update only for a failure Room reads as uniqueness) and the `EhDB` operations that keep referenced galleries (`runCatching` deletes under `NO ACTION` foreign keys, `PROGRESS` cascading); owner `library/writes.rs` 100%. F1 slice 10 writes downloads, download artists and directory names (`DownloadsDao` insert/update/upsert/delete, `DownloadArtistDao`, `DownloadDirnameDao`) and the `EhDB` download operations, under the label (`ON UPDATE CASCADE ON DELETE SET NULL`), gallery and artist (`ON DELETE CASCADE`) foreign keys. F1 slice 11 writes `SearchDatabase` (`SearchDao.insert`/`clear`/`deleteQuery` and the search bar's delete-then-insert), so every Room DAO write method of both databases is ported. F1 slice 12 ports `EhDB.exportDB` (`wal_checkpoint(FULL)`, `VACUUM`, then a copy of the main file into the caller's sink). F1 slice 13 ports Room's trigger-based invalidation tracker (`TEMP` triggers marking `room_table_modification_log`, synced on subscribe and before each write, refreshed after each commit, `GALLERIES_FTS` sharing `GALLERIES`) with the observed tables of every original Flow query and paging source. F1 slice 14 ports Room's schema validation (`TableInfo`/`FtsTableInfo` reads and `equals` from room-runtime 2.8.4 bytecode) against the generated open delegates, which a new room-delegate lane extracts from KSP output with SHA-256 binding, and adopts a current copy without `room_master_table` like Room's `checkIdentity` (validate, `onPostMigrate`, identity, in one exclusive transaction). F1 slice 15 runs Room's open-time writes from `user_version`: creation at version 0 (`createAllTables`, validation of pre-existing tables), every registered auto-migration and the manual `Schema17to18` along Room's greedy path (`dropFtsSyncTriggers`, the generated statements, `foreignKeyCheck`, validation, `onPostMigrate`, identity), each in one exclusive transaction rolled back on failure; the room-migrations lane's extractor was fixed to read the generated `connection.execSQL` statements it had silently skipped. F1 slice 16 ports `EhDB.importDB`: a scratch copy opened like the live database (migrated or created), merged in the original order with the live core's label/download/quick-search planners (`eh_domain`, reused by path), then deleted; finished steps stay on failure. F1 slice 17 ports what `SQLiteConnection.open` does to a read-write connection (AOSP API 26 to `main`): the device page size, full auto-vacuum for files without pages, `journal_size_limit` 524,288, `wal_autocheckpoint` 100 and `android_metadata` with the device locale, taken with the journal mode from a caller-supplied `Platform`; the ICU collators stay unregistered (no Room SQL names them). C2 slice 1 makes the application's search history the first consumer: `eh_ffi` opens `search_database.db` through `ehviewer-storage`, reused by path ([ADR 0010](../docs/rewrite/adr/0010-workspace-convergence.md)). C2 slice 2 moves `eh.db`: `EhDB` calls `ehviewer-storage` through `eh_ffi`, and Kotlin keeps only Room's change dispatch and room-paging's `PagingSource` contract over Rust's tracker and pages. See `crates/ehviewer-storage/README.md`.
- Original core/UI + default/marshmallow debug runtime dependency graphs bound offline; selected versions/source hashes under `parity/fixtures/signin/`.
- Minimal vendored winit0.30.13 raw Android input hook; one existing queue owner, borrowed callback before normal dispatch. Original source/license retained, bounded patch/provenance under `vendor/winit/docs/`. Global Cargo registry is unchanged.
- Rust full-buffer/UTF-16 selection/composition transport and local tagged callback leases with ordered local action snapshots, redacted Debug and fail-closed bounded queue. No native-session provenance or zeroization guarantee.
- Android diagnostic IME page reaches SDK editor configuration, complete text/action route and repaint. Only dummy multiline text; not the original secure field or authentication. Local action snapshots cannot recover the SDK's overwritten actions or atomic text/action ordering.
- Android prototype `run()` is one-shot per process, including failed first invocation: re-entry rejects before eframe's cached event loop can bind a new app to its old handler. App drop releases retained GUI context/session and best-effort resets owned SDK buffer. Native reset ownership survives local errors; idle frames do not reset another widget's buffer. Suspended/OS-destroyed device lifecycle remains unaccepted.
- Separate prototype APK identity, no network/storage/install permissions.
  Framework receiver protection permission can be present after manifest merge.

No Compose, Room, Ktor or old application/JNI business facade is built into this
target. Third-party AndroidX, Kotlin runtime, GameActivity and AccessKit framework
internals remain dependencies, not hidden project-owned Kotlin business logic.

Not implemented: actual authentication, HTTP, application persistence, catalog/product UI,
reader, downloads, background services and complete localization/platform effects.
Diagnostic UI still uses English/default fonts. URL inspection never opens a gallery.

## Checks

Use repository-pinned Rust toolchain and SDK. Tests never open production data.

```sh
cargo fmt --manifest-path native/Cargo.toml --all --check
python3 -B native/ci/checks/source_layout.py
python3 -B -m unittest discover -s native/ci/checks
# Generate/check the pinned synthetic JVM fixture before aggregate Rust tests.
# Keep the same JVM_UTF8_BUILD environment for Cargo if overridden.
python3 -B native/parity/jvm-utf8/verify.py
cargo test --locked --manifest-path native/Cargo.toml --workspace --jobs 2
cargo clippy --locked --manifest-path native/Cargo.toml --workspace --all-targets --jobs 2 -- -D warnings
# Repeat Clippy with --target aarch64-linux-android, x86_64-linux-android and
# armv7-linux-androideabi; android-activity's C++ glue needs CC_/CXX_/AR_<target>
# and CARGO_TARGET_<TARGET>_LINKER pointing at the NDK clang/clang++/llvm-ar.
python3 -B -m unittest scripts.tests.test_build_native scripts.tests.test_check_native_coverage scripts.tests.test_export_signin_artwork scripts.tests.test_check_shared_lock
python3 -B scripts/check_shared_lock.py
python3 -B scripts/export_signin_artwork.py --check
python3 -B -m unittest discover -s native/parity/tests
python3 -B native/parity/tools/export_signin_baseline.py --repo . --output native/parity/fixtures/signin --check
mkdir -p native/build/coverage
cargo llvm-cov --locked --manifest-path native/Cargo.toml --workspace --lib --tests --json --output-path native/build/coverage/coverage.json --jobs 2
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-signin/src/layout/mod.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-ui/src/signin/artwork/mod.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-text-input/src/ime/mod.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-database/src/delegate/mod.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-database/src/migrations/mod.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-preferences/src/datastore/preferences.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-preferences/src/datastore/store.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-preferences/src/datastore/wire.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-storage/src/backup/mod.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-storage/src/backup/import.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-storage/src/downloads/mod.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-storage/src/downloads/writes.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-storage/src/framework_open/mod.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-storage/src/icu_like/mod.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-storage/src/inspection/mod.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-storage/src/invalidation/mod.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-storage/src/library/mod.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-storage/src/library/writes.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-storage/src/lists/mod.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-storage/src/lists/writes.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-storage/src/paging/mod.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-storage/src/query/mod.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-storage/src/room_values/mod.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-storage/src/room_open/mod.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-storage/src/room_writes/mod.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-storage/src/suggestions/mod.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-storage/src/suggestions/writes.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-storage/src/validation/mod.rs
python3 -B scripts/check_native_coverage.py native/build/coverage/coverage.json --owner native/crates/ehviewer-storage/src/writer/mod.rs
python3 -B native/vendor/winit/tests/android_input_handler.py -v
bash native/parity/secure-text/check_host.sh --coverage
python3 -I native/parity/datastore-serializer/verify.py
python3 -I native/parity/ktor-cookies/verify.py
bash native/parity/database-schema/verify.sh
python3 -B native/parity/icu-like/verify.py
python3 -I native/parity/room-paging/verify.py
python3 -I native/parity/room-delegate/export.py --check
python3 -I native/parity/room-migrations/export.py --check
```

Latest host integration (2026-12-12, apps/crates layout): 236 workspace Rust tests (each inline test now runs once, where the single package counted 125; schema tests add two, storage inspection eight, lists ten, library eight, downloads eleven, suggestions six, ICU LIKE eight, paging nine, writer three, Room adapters two, list writes six, library writes five, download writes four, search writes two, export two, invalidation ten, delegates two, validation ten, migrations nine, import five and framework open three), 12 layout-gate tests, strict host and three-ABI Android all-target Clippy and the arm64-v8a debug APK/v1-v2 signature checks pass; nothing installed. The three-ABI APK build was not re-run after the move. JVM decoder owner coverage is 61/62 executable lines and 6/6 functions; schema owner is 18/18 lines and 5/5 functions. Original UI/device and preferences integration gates remain open.

Login, layout, artwork, pure IME-session, storage inspection, secure-text policy, preference codec and file store, JVM decoder and schema lookup owners each have an independent 95% line/function gate. Android callback/SDK effect execution remains separate and is not covered by host percentages. Neither merged averages,
test counts nor source fixtures prove branch/effect/device/pixel equivalence.

Desktop execution needs working X11/Wayland and OpenGL/EGL. X11 needs distribution-
matched XKB/XCB libraries; do not mix versions. Headless tests consume upload
batches without claiming actual rendering. Use `cargo run --locked --manifest-path
native/Cargo.toml --bin eh_native` only with a suitable display.

## Android debug APK

Linux host; SDK 37, Build Tools 37.0.0, NDK 29.0.14206865, Cargo and JDK/Gradle.
SDK resolves from `--sdk`, Android environment, or root `local.properties`.

```sh
python3 -B scripts/build_native.py --abi arm64-v8a --abi x86_64 --abi armeabi-v7a --jobs 2
# Single-ABI iteration:
python3 -B scripts/build_native.py --abi arm64-v8a
```

The separate `native/android/` AGP project packages framework DEX/resources and
the thin loader. Gradle invokes Cargo, but never builds the old app. Prefab
GameActivity glue is disabled because android-activity owns its patched glue.
Cargo/entry checks always run, including inherited workspace manifest/environment
changes; Cargo performs its own incremental compilation. JNI staging contains
exactly requested ABIs, never accumulated old outputs.

Builder validates target features, GameActivity exports, ELF ABI headers, real
DEX class definitions, Maven framework artifact hashes/class inventory, compile
SDK stubs and narrowly named D8-generated support classes. Unknown JVM origins
and old application classes are rejected. Class provenance/loader review are
build boundaries, not a proof of every third-party method's behavior.

APK identity, SDK levels, merged permissions, 16-KiB ZIP alignment and signatures
are checked before publishing `native/build/android/ehviewer-rust-bootstrap.apk`.
Only packaged native copies are stripped. Signing uses standard local Gradle
debug key, not production signing configuration. Current APK verifies v1/v2;
v3 is not enabled and is not claimed.

Nothing is installed or launched. ID `moe.tarsin.ehviewer.rust.prototype` cannot
upgrade the old app; its sandbox and current user edits remain untouched.

## Acceptance still blocked

Min SDK 23 / target 37 are build contracts, not device evidence. Prototype
requires OpenGL ES 3; original GPU/device coverage has not been established.
CJK fonts/IME, selection/autofill, TalkBack, lifecycle, system bars, predictive
Back, touch arbitration, rotation/restore, low memory and original UI screenshots
remain unrun. GameActivity + a compiled real AccessKit adapter does not waive them.

Source audit additionally confirms Android winit password-purpose/cursor-area no-ops.
The new raw TextEvent/TextAction route is connected only to a diagnostic page; it
bypasses neither secure/autofill policy nor Android font/bidi/inset gates. SDK native
text/action slots coalesce, lack focus IDs and are not transactional. Lone UTF-16
surrogates fail native decoding; mid-surrogate offsets have no exact renderer scalar
boundary. Original effective password action remains unverified. Characterize or
replace this platform seam before routing credentials or canonical session effects. AccessKit password semantics are not virtual autofill.
Do not enable a stock egui password field as the original secure-field replacement.
See [input gates](../docs/rewrite/ui-parity.md#android-input-gates).

Initial NativeActivity/DEX-free prototype is retired. Its earlier build/signature
and desktop screenshot records are historical, not evidence for current APK.
Separate Cargo workspace/lockfile keeps UI work isolated from the live JNI core.
Existing Rust owners remain canonical; no Kotlin fallback/backend selector exists.
