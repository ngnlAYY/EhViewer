# ehviewer (application)

Composition root of the Rust application and the UniFFI library the Compose UI
binds. It owns process entry, service wiring, and the typed FFI surface only;
product and business rules live in the workspace crates.

| Target | Output | Use |
| --- | --- | --- |
| library `ehviewer` (`cdylib` + `rlib`) | `libehviewer.so` | Loaded by `MainActivity` in `client/android/`; Gradle builds it, and `gobley-uniffi-bindgen` generates Kotlin bindings from it |

## Modules

- `services`: the `Services::start(&dyn Host)` composition root, the runtime
  and process lifecycle, background tasks, crash and logging wiring, media
  caches and the Android host (`android.rs`). Changed settings and visited
  galleries and learned gallery versions are written behind their callers;
  `Services::flush` waits for them. The `Desktop` host exists for the crate's
  tests only.
- `services::state::versions`: the wishes to delete an earlier download once a
  newer version of its gallery has finished, kept with what is known of gallery
  versions in `files/versions.preferences_pb`, which neither a backup nor a
  database export holds. They are carried out from the download list's current
  state, once the list is prepared, when one is stored and when a download ends
  or leaves the list, in every process that has the services. A finished newer
  download deletes the earlier one with its files; a failed or removed one, or
  a removal of the earlier one, drops the wish. A wish deletes only the
  download it was made about, told apart by the time it was added.
  The composition root also gives the download library this store's earlier
  versions and the info cache, so a download of a newer version takes the pages
  the earlier downloads hold.
- `services::state::versions::Judgements` (`Services::judgements`): judges
  whether a newer version of a gallery can be updated from the downloads of its
  earlier ones, at the pace of the version checks, one judgement of a gallery at
  a time; and lists those downloads.
- `screens`: host implementations of the `ehviewer-screens::env` traits over
  `Services`. Long database and file work runs on the blocking pool through
  `blocking.rs`; some short reads and writes run on the calling thread.
- `ffi`: UniFFI objects, records, enums, callbacks, and view-model adapters
  (`Shell`, screen handles, `ImageLoader`, `Appearance`, `launch.rs`). The
  downloads, history and favorites snapshots carry the mark of a newer version
  on their rows and the progress of the running check for newer versions. The
  downloads and detail snapshots also carry the pill or card that offers an
  update and the update dialog, answered through `EntryUpdate`. A `Reader`
  takes the viewer's size, gives each ready page its layout size and whether it
  has a sharper image, and `page_sharper` decodes and lends that image on the
  calling thread.
- `entry`, `daily_check_worker`: the native entries of the activity, the
  download service and the daily check worker.

## Dependencies

The workspace crates of its row in
[the architecture's package table](../../../docs/architecture.md), plus `uniffi`
and, on Android, `android_logger` and `jni`. Tests use `ehviewer-testing`.

## Checks

Tests run on the host in temporary directories against loopback HTTP fixtures
(`cargo test --locked --workspace --all-features`); crash and log isolation
tests run in `tests/crash.rs`. Android targets are checked with Clippy for
`aarch64-linux-android`, and `cargo xtask licenses --check` checks
`licenses.tsv` and the license texts the APK carries.
