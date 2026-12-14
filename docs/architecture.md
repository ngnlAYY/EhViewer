# Architecture

The repository is the Cargo workspace of the `EhViewer` Rust application
([ADR 0008](adr/0008-full-rust-application.md),
[ADR 0012](adr/0012-rust-application-repository.md)). It never replaces the
shipped original application without an explicit cutover decision. The egui
composition root, UI, Android adapter, IME transport, `android/` and
`vendor/winit` are the interim renderer; the final toolkit is decided later.

## Layout

```text
.
├── Cargo.toml            virtual workspace: members, shared package fields,
│                         dependency pins, lints, profiles, vendor patches
├── Cargo.lock            the one lock, offline-reproducible (--locked)
├── apps/ehviewer/        composition root; library ehviewer → libehviewer.so
├── crates/               libraries, one bounded responsibility each
├── android/              AGP packaging project (loader, DEX, manifest, wrapper)
├── vendor/               winit with the raw Android input hook; the zip,
│                         lzma-rust2 and image-webp patches of the core
├── test_data/            offline fixtures several crates share
├── parity/               evidence lanes bound to the original application
├── scripts/              gates and tools (layout, naming, coverage, APK build)
├── docs/                 this document, decisions, progress, UI contract
├── build/, target/       ignored outputs
└── .cargo/config.toml    build environment every cargo run in the repository uses
```

## Packages

| Package | Layer | Responsibility | Workspace dependencies |
| --- | --- | --- | --- |
| [apps/ehviewer](../apps/ehviewer/README.md) | composition root | Process entry, eframe start, adapter injection | ui, android, text-input |
| [ehviewer-ui](../crates/ehviewer-ui/README.md) | presentation | Diagnostic page, `ImeProbe` port, original artwork renderer | `ehviewer-net` |
| [ehviewer-signin](../crates/ehviewer-signin/README.md) | domain | SignIn reducer and logical-dp layout | — |
| [ehviewer-text-input](../crates/ehviewer-text-input/README.md) | domain | IME session transport, secure-text policy | — |
| [ehviewer-theme](../crates/ehviewer-theme/README.md) | presentation data | The original's Material 3 colors, independent of any UI toolkit | — |
| [ehviewer-database](../crates/ehviewer-database/README.md) | domain data | Room schema descriptors, open delegates, migrations | — |
| [ehviewer-storage](../crates/ehviewer-storage/README.md) | storage adapter | Bundled `SQLite` access to Room databases | database, `ehviewer-domain` |
| [ehviewer-preferences](../crates/ehviewer-preferences/README.md) | storage adapter | DataStore 1.2.1 codec, single-process file store, JVM UTF-8 | — |
| [ehviewer-android](../crates/ehviewer-android/README.md) | platform adapter | Android SDK IME bridge implementing `ImeProbe` | ui, text-input |
| [ehviewer-domain](../crates/ehviewer-domain/README.md) | domain | Rules, screen decisions, versioned contracts | signin |
| [ehviewer-net](../crates/ehviewer-net/README.md) | domain | URL shapes, requests, HTML/JSON parsing, cookies, HTTP decisions | `ehviewer-domain` |
| [ehviewer-archive](../crates/ehviewer-archive/README.md) | domain | CBZ writing/validation, bounded ZIP/TAR reading | `ehviewer-codec-limits` |
| [ehviewer-image](../crates/ehviewer-image/README.md) | domain | Pixel, crop, GIF, region and animated WebP algorithms | `ehviewer-codec-limits` |
| [ehviewer-codec-limits](../crates/ehviewer-codec-limits/README.md) | domain | Thread-scoped allocation limits for codec input | — |

## Dependency direction

```text
apps/ehviewer ──► ehviewer-android ──► ehviewer-ui
      │                 │
      │                 └──────────► ehviewer-text-input
      ├──► ehviewer-ui
      └──► ehviewer-text-input
ehviewer-storage ──► ehviewer-database, ehviewer-domain
ehviewer-ui ──► ehviewer-net ──► ehviewer-domain ──► ehviewer-signin
ehviewer-archive, ehviewer-image ──► ehviewer-codec-limits
ehviewer-signin, ehviewer-database, ehviewer-preferences, ehviewer-theme,
  ehviewer-codec-limits: no workspace dependencies
```

- Domain crates depend on no UI toolkit or platform API; the core crates depend
  only on one another and on the SignIn reducer.
- `ehviewer-ui` defines ports (currently `diagnostics::ImeProbe`) and never
  depends on a platform crate. Platform crates implement ports; only the
  application composes them.
- Only `apps/ehviewer` depends on eframe, the `GameActivity` backend, the
  AccessKit Android adapter and logging. No crate depends on an application.
- Each rule has one owner crate; owners are not copied. In-process callers use
  typed APIs. The `ehviewer_domain::screen` steps keep their versioned CBOR requests
  and wire tables, which record the original screens' requests.
- Versions are pinned once in `[workspace.dependencies]` where members share
  them; the core crates still pin their own crates.io dependencies (a
  follow-up). The lockfile stays offline-reproducible (`--locked`).

New slices add use-case ports beside the domain crate that owns them, adapters in
a platform or storage crate, and wiring only in `apps/ehviewer`.

## Source layout rules

`python3 -B scripts/check_source_layout.py` enforces these rules; its
regressions are in `scripts/tests/test_source_layout.py`.

- Members are exactly `apps/*` and `crates/*`. Each has a `README.md` and
  inherits `[lints] workspace = true`.
- A crate `src/` root holds only `lib.rs` or `main.rs`. Top-level modules are
  directories (`name/mod.rs`); nested leaves are `name.rs`. A module never
  exists as both forms.
- No `#[path]` attribute in crate sources or tests. Integration tests live in
  `crates/<name>/tests/` and import the crate by name.
- Directory names state their responsibility; `common`, `helpers`, `misc`,
  `shared`, `util` and `utils` are rejected.
- Production lines (before the first `#[cfg(test)]` module) are limited to 600
  per file and 500 per `mod.rs`. Files whose first line starts with
  `// Generated` are exempt; their exporters check them.
- Exceptions live only in `scripts/source-layout.baseline`. The baseline is
  shrink-only: growth, shrinkage without lowering the row, and stale rows all
  fail.

Current baseline exceptions:

| File | Production lines | Limit | Exit condition |
| --- | --- | --- | --- |
| `crates/ehviewer-signin/src/layout/mod.rs` | 821 | 500 | Split by section when the product SignIn renderer lands |
| `crates/ehviewer-archive/src/production_tar/mod.rs` | 617 | 500 | Split by format when the reader is next touched |
| `crates/ehviewer-archive/src/reader/mod.rs` | 707 | 500 | Split by format when the reader is next touched |
| `crates/ehviewer-domain/src/comic_info/mod.rs` | 625 | 500 | Split parse and render when ComicInfo is next touched |
| `crates/ehviewer-domain/src/contracts/mod.rs` | 749 | 500 | Split by contract family when next touched |
| `crates/ehviewer-domain/src/download/mod.rs` | 667 | 500 | Split queue and progress when downloads are wired |
| `crates/ehviewer-image/src/webp/mod.rs` | 531 | 500 | Split decoding and limits when next touched |

## Lints

`[workspace.lints]` denies `missing_docs`, `unsafe_code`, `rust_2018_idioms`,
`unused_lifetimes`, Clippy `all` and `pedantic`. Any suppression stays at the
narrowest item scope; crate-wide allows are not used.

## Evidence lanes

Lanes under `parity/` bind sources by path and hash. The original
application's files are read from `ORIGINAL_COMMIT` through
`parity/tools/original.py`, never from the working tree. Std-only lanes
(secure-text, jvm-utf8, database-schema) compile owner sources with rustc through
a harness rlib that carries the real crate name and is passed with `--extern`, so
the crate's integration tests compile unchanged. The datastore-serializer lane
runs a JVM oracle whose corpus the preferences tests replay. The material3-colors
lane reads the Maven sources jars of the Material 3 and Compose UI versions the
original resolved, pinned by hash, and checks them against the AAR's class bytes. Moving a bound
source requires rebinding its lane in the same commit; the retired preferences
and preference-lock lanes are historical.
