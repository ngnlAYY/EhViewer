# ehviewer (application)

Composition root of the Rust application and the UniFFI library the Compose UI
binds. It owns process entry, service wiring, and the typed FFI surface only;
product and business rules live in the workspace crates.

| Target | Output | Use |
| --- | --- | --- |
| library `ehviewer` (`cdylib` + `staticlib` + `rlib`) | `libehviewer.so`, static library for iOS | Loaded by `MainActivity` in `client/android/`; Gradle builds it, and `gobley-uniffi-bindgen` generates Kotlin bindings from it |

## Modules

- `services`: `Services::start(&dyn Host)` composition root, runtime/process
  lifecycle, background tasks, crash/logging wiring, media caches, and
  Android host bridges (`android.rs` + platform submodules).
- `screens`: host implementations of every `ehviewer-screens::env` trait over
  `Services`, with blocking SQLite/FS work offloaded via `blocking.rs`.
- `ffi`: UniFFI objects, records, enums, callbacks, and view-model adapters
  (`Shell`, screen handles, `ImageLoader`, `Appearance`, `launch.rs`).
- `entry`, `daily_check_worker`: Android native entry-point handling and daily
  background worker registration.

## Dependencies

Depends on all domain/data/engine/storage/archive/image/reader/screens crates,
plus `uniffi` and `android_logger` (the only workspace crate depending on them).

## Checks

Tests run on host in temporary directories against loopback HTTP/tag fixtures
(`cargo test --locked --workspace --all-features`); crash/log isolation tests
run in `tests/crash.rs`. Android targets are verified via `aarch64-linux-android`
Clippy and `tools/scripts/export_licenses.py --check`.
