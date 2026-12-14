# ADR 0012: The Repository Is the Rust Application

## Status

Accepted on 2026-12-14. Supersedes [ADR 0009](0009-compose-rendering-rust-core.md)
and [ADR 0010](0010-workspace-convergence.md); retires the JNI crate of
[ADR 0002](0002-ffi-crate.md); amends [ADR 0008](0008-full-rust-application.md)
and [ADR 0011](0011-rust-decides-http.md). It is not permission for production
cutover, live-data migration, network credentials or installing/publishing
APKs; ADR 0008's rules for those stand.

## Context

On 2026-12-14, during C5 (moving screen decisions into Rust behind the Compose
screens), the operator wrote: "我是要纯原生RUST的，为啥一直在改本体？后续的native文件夹会变成一个新项目。"
(I want pure native Rust; why keep changing the original application? The
native folder will become a new project.) Asked how to proceed, the operator
chose:

- Direction: stop wiring the original application and build the Rust
  application.
- C5 slice 25: keep only its Rust module (committed as `11c2e80c3`).
- The Rust core (`eh_domain`, `eh_net`, `eh_archive`, `eh_image`,
  `eh_codec_limits`) moves into the Rust application's workspace now.
- UI toolkit: "UI先用现有的，减少开发量，后续在决定迁移到哪些技术栈。" (Keep the
  existing renderer to save work; decide the final stack later.)
- Layout: "直接移除掉native文件夹啊，直接变成一个完整的目录结构和文件结构。"
  (Remove the native folder; make it the complete directory structure.)
- The original Kotlin application: removed from this branch.

## Decision

1. The repository root is the Rust application's Cargo workspace:

   | Path | Contents |
   | --- | --- |
   | `Cargo.toml`, `Cargo.lock` | The one workspace and lock (members `apps/*`, `crates/*`) |
   | `apps/ehviewer` | Composition root, `libeh_native.so` |
   | `crates/` | Core crates (`eh_*`) and application crates (`ehviewer-*`) |
   | `android/` | AGP packaging: the `GameActivity` loader, manifest, Gradle wrapper |
   | `vendor/` | Patched upstream crates (winit, zip, lzma-rust2, image-webp) |
   | `test_data/` | Offline fixtures several crates share |
   | `parity/` | Evidence lanes bound to the original application |
   | `scripts/` | Gates and tools: layout, naming, coverage, APK build |
   | `docs/` | Architecture, decisions, progress, UI contract |

2. The original Kotlin application (`app/`, `core/`, `build-logic/`,
   `benchmark/`, the Gradle build and its release workflows) is removed from
   this branch. `ORIGINAL_COMMIT` (`11c2e80c35a805be571d7fa0cdc7080082be9ae3`,
   in `parity/tools/original.py`) is the last commit that carries it and the
   reference for its sources, resources, schemas and screenshot baselines.
   Lanes and exporters read original files from that commit through Git, never
   from the working tree; CI checks out the full history.
3. `eh_ffi`, the Kotlin side of the V1 CBOR/JNI contracts, the host JNI smoke
   tests, the application's Cargo workspace and lock, and the shared-lock check
   are retired with it. The core crates keep their owners. Each
   `eh_domain::screen` module remains the owner of its screen's decisions; its
   wire table records what the original screen asked and the Rust answer. The
   Rust UI calls owners through typed APIs (ADR 0008).
4. The egui/`GameActivity` bootstrap is the interim renderer; the final
   toolkit is decided later. The original UI contract
   ([ui-parity.md](../ui-parity.md)) stays a hard requirement: stock egui
   widgets are not accepted as Material 3 equivalents.
5. `android/` holds the only JVM code: a loader and framework packaging. ADR
   0011's split (Rust decides, the platform executes) no longer has an Android
   executor; the transport for the Rust application is decided with its first
   network slice.
6. Gates per commit: every bound lane, `cargo test --workspace` and the Python
   gate tests twice (the second run uncached), clippy, rustdoc, the format and
   layout checks, and each owner's independent 95% line and function coverage.

## Consequences

- Building or testing the original application means checking out
  `ORIGINAL_COMMIT`. The Room KSP output that room-delegate and
  room-migrations can re-extract exists only in such a build; their frozen
  records are verified without it.
- The shipped application is still the original one, built from older
  commits; this branch produces only the debug bootstrap APK until a cutover
  decision.
- Lanes whose oracles run on a JVM (DataStore, Ktor cookies, secure text,
  room-paging) keep their pinned jars from the Gradle cache.
- History before `11c2e80c3` (C1–C5) is the record of the in-app migration;
  [docs/history](../history/) keeps its architecture and plans.
