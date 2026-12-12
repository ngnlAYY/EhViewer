# Native workspace architecture

`native/` is the isolated Cargo workspace of the full Rust application
([ADR 0008](../../docs/rewrite/adr/0008-full-rust-application.md), re-sequenced by
[ADR 0009](../../docs/rewrite/adr/0009-compose-rendering-rust-core.md)). It is not
built by the original Android application and never replaces it without an
explicit cutover decision. Under ADR 0009 the Compose screens render first: the
UI-independent crates (database, storage, preferences, SignIn reducer,
secure-text policy) are product owners, while the egui composition root, UI,
Android adapter, IME transport, `android/` and `vendor/winit` are a frozen
reference spike for a later Rust renderer.

## Layout

```text
native/
├── Cargo.toml            virtual workspace: members, shared package fields,
│                         dependency pins, lints, profiles, winit patch
├── apps/ehviewer/        composition root; library eh_native → libeh_native.so
├── crates/               libraries, one bounded responsibility each
├── android/              AGP packaging project (loader, DEX, manifest)
├── vendor/winit/         vendored winit with the raw Android input hook
├── parity/               source-bound evidence lanes and frozen records
├── ci/checks/            repository-local gates (source layout)
├── docs/                 this document
└── build/                ignored outputs
```

## Packages

| Package | Layer | Responsibility | Workspace dependencies |
| --- | --- | --- | --- |
| [apps/ehviewer](../apps/ehviewer/README.md) | composition root | Process entry, eframe start, adapter injection | ui, android, text-input |
| [ehviewer-ui](../crates/ehviewer-ui/README.md) | presentation | Diagnostic page, `ImeProbe` port, original artwork renderer | — (egui, `eh_net`) |
| [ehviewer-signin](../crates/ehviewer-signin/README.md) | domain | SignIn reducer and logical-dp layout | — |
| [ehviewer-text-input](../crates/ehviewer-text-input/README.md) | domain | IME session transport, secure-text policy | — |
| [ehviewer-database](../crates/ehviewer-database/README.md) | domain data | Room schema descriptors | — |
| [ehviewer-storage](../crates/ehviewer-storage/README.md) | storage adapter | Bundled `SQLite` access to Room database copies | database (rusqlite, `eh_domain`) |
| [ehviewer-preferences](../crates/ehviewer-preferences/README.md) | storage adapter | DataStore codec, host runtime, directory lock, JVM UTF-8 | — (rustix) |
| [ehviewer-android](../crates/ehviewer-android/README.md) | platform adapter | Android SDK IME bridge implementing `ImeProbe` | ui, text-input |

## Dependency direction

```text
apps/ehviewer ──► ehviewer-android ──► ehviewer-ui
      │                 │
      │                 └──────────► ehviewer-text-input
      ├──► ehviewer-ui
      └──► ehviewer-text-input
ehviewer-storage ──► ehviewer-database
ehviewer-signin, ehviewer-database, ehviewer-preferences: no workspace dependencies
```

- Domain crates depend on no workspace crate, UI toolkit or platform API.
- `ehviewer-ui` defines ports (currently `diagnostics::ImeProbe`) and never
  depends on a platform crate. Platform crates implement ports; only the
  application composes them.
- Only `apps/ehviewer` depends on eframe, the `GameActivity` backend, the
  AccessKit Android adapter and logging. No crate depends on an application.
- `eh_net` and `eh_domain` are the existing canonical Rust owners in
  `app/src/main/rust/crates/net` and `crates/domain`, reused by path. Existing Rust owners are not copied; no Kotlin fallback exists.
- Versions are pinned once in `[workspace.dependencies]`; members use
  `workspace = true`. The lockfile stays offline-reproducible (`--locked`).

New slices add use-case ports beside the domain crate that owns them, adapters in
a platform or storage crate, and wiring only in `apps/ehviewer`.

## Source layout rules

`python3 -B native/ci/checks/source_layout.py` enforces these rules; its
regressions are in `native/ci/checks/test_source_layout.py`.

- Members are exactly `apps/*` and `crates/*`. Each has a `README.md` and
  inherits `[lints] workspace = true`.
- A crate `src/` root holds only `lib.rs` or `main.rs`, which only declare
  modules and re-export. Top-level modules are directories (`name/mod.rs`);
  nested leaves are `name.rs`. A module never exists as both forms.
- No `#[path]` attribute in crate sources or tests. Integration tests live in
  `crates/<name>/tests/` and import the crate by name.
- Directory names state their responsibility; `common`, `helpers`, `misc`,
  `shared`, `util` and `utils` are rejected.
- Production lines (before the first `#[cfg(test)]` module) are limited to 600
  per file and 500 per `mod.rs`. Files whose first line starts with
  `// Generated` are exempt; their exporters check them.
- Exceptions live only in `native/ci/checks/source-layout.baseline`. The
  baseline is shrink-only: growth, shrinkage without lowering the row, and stale
  rows all fail.

Current baseline exceptions:

| File | Production lines | Limit | Exit condition |
| --- | --- | --- | --- |
| `crates/ehviewer-preferences/src/datastore/preferences.rs` | 680 | 600 | Split codec and runtime after rebinding the codec byte-region proof |
| `crates/ehviewer-signin/src/layout/mod.rs` | 821 | 500 | Split by section when the product SignIn renderer lands |

## Lints

`[workspace.lints]` denies `missing_docs`, `unsafe_code`, `rust_2018_idioms`,
`unused_lifetimes`, Clippy `all` and `pedantic`. Any suppression stays at the
narrowest item scope; crate-wide allows are not used.

## Evidence lanes

Lanes under `native/parity/` bind sources by path and hash. Std-only lanes
(secure-text, jvm-utf8, database-schema) compile owner sources with rustc through
a harness rlib that carries the real crate name and is passed with `--extern`, so
the crate's integration tests compile unchanged. The preference-lock lane builds
a private Cargo harness with `[lib] name = "ehviewer_preferences"`. Moving a
bound source requires rebinding its lane in the same commit.
