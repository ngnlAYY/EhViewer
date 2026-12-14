# ADR 0010: The Application Workspace Reuses native/ Crates by Path

## Status

Superseded on 2026-12-14 by [ADR 0012](0012-rust-application-repository.md):
the core crates moved into the one workspace at the repository root and the
application workspace was removed, so there is no second lock to converge.
Accepted on 2026-12-12 in the first integration slice (C2 slice 1,
`search_database.db`), as [ADR 0009](0009-compose-rendering-rust-core.md) §6
requires.

## Context

The shipped Rust core is the Cargo workspace in `app/src/main/rust`: the
`ehviewer_rust` staticlib that corrosion builds for the APK (release adds
`-Z build-std` and `panic=immediate-abort`). The persistence owners
(`ehviewer-database`, `ehviewer-storage`) are members of the `native/`
workspace, which also holds the frozen egui/`GameActivity` spike with its own
dependency graph (egui, the vendored winit, android-activity), its layout gate,
coverage owners and parity lanes. `native/` already reuses `ehviewer-domain` and
`ehviewer-net` from the application workspace by path.

Options considered:

1. One workspace. The shipped lock would take the spike's graph, or the spike
   would need excluding; the workspace root, corrosion paths and CI move.
2. Move the storage crates into `app/src/main/rust/crates`. Their gates and
   lanes would split from the rest of `native/` or be duplicated.
3. Path dependencies across the two workspaces, each keeping its lockfile, with
   a check that the overlap resolves identically.

## Decision

1. **Path dependencies.** `eh_ffi` depends on `ehviewer-database` and
   `ehviewer-storage` by path, optionally, under its `jvm` feature. The crates
   stay members of `native/` only; their tests, layout gate, coverage owners and
   parity lanes keep running there.
2. **Two lockfiles, one shared closure.** `app/src/main/rust/Cargo.lock` ships.
   Every crate name in the dependency closure of `ehviewer-storage` and
   `ehviewer-database` that both locks contain resolves to the same versions,
   sources and checksums; `scripts/check_shared_lock.py` checks it in CI. A name
   in only one closure is allowed, because Cargo locks optional dependencies by
   workspace membership and enabled features. When the locks disagree,
   `native/Cargo.lock` moves to the shipped version; only when a frozen spike
   crate needs a newer one does the shipped lock move up, within the same major
   version. The first alignment did both: `native/` took the shipped `serde`,
   `syn` 2, `proc-macro2`, `quote`, `memchr`, `smallvec` and
   `unicode-ident`; the shipped lock took `bitflags` 2.13.2 (egui 0.36.2
   requires `^2.13`) and the `cc` 1.6.0 that `native/` builds the bundled
   SQLite with.
3. **One SQLite build.** Both workspaces compile the bundled SQLite 3.55.0
   without `SQLITE_ENABLE_FTS3_PARENTHESIS`, like AOSP: the repository's
   `.cargo/config.toml` sets `LIBSQLITE3_FLAGS`, and
   `app/src/main/cpp/CMakeLists.txt` sets it again for corrosion so the Gradle
   build does not depend on where Cargo runs. `ehviewer-storage` refuses
   connections otherwise.
4. **Android C toolchain.** The `cc` crate takes `CC_<triple>`/`AR_<triple>`
   from the NDK: corrosion sets them from CMake, and CI's Android Clippy step
   exports them.

## Consequences

- The APK links `rusqlite` 0.44.0 and `libsqlite3-sys` 0.41.0. The process holds
  two SQLite copies (the platform's, through Room, and the bundled one); ADR 0009
  §7 keeps each database file with one of them.
- `native/` evidence runs on the shipped versions of the shared closure, but not
  on the shipped build profile: release `build-std` and `panic=immediate-abort`
  are covered only by APK builds and device runs.
- Merging the workspaces is reconsidered when the spike is retired or Rust
  rendering is selected again.
