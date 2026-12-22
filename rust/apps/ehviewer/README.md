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
  galleries are written behind their callers; `Services::flush` waits for
  them. The `Desktop` host exists for the crate's tests only.
- `screens`: host implementations of the `ehviewer-screens::env` traits over
  `Services`. Long database and file work runs on the blocking pool through
  `blocking.rs`; some short reads and writes run on the calling thread.
- `ffi`: UniFFI objects, records, enums, callbacks, and view-model adapters
  (`Shell`, screen handles, `ImageLoader`, `Appearance`, `launch.rs`).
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
`licenses.tsv`.
