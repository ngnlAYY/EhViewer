# ADR 0009: Compose Renders, Rust Owns Application State and Effects

## Status

Superseded on 2026-12-14 by [ADR 0012](0012-rust-application-repository.md):
the operator stopped wiring the Compose screens and removed the original
application from this branch. Accepted on 2026-12-12. The operator chose "Compose 只负责渲染" after the stack
review recorded below, and added: "先使用 Compose 只负责渲染，节省开发时间。后续可以换成Rust来渲染"
(render with Compose first to save development time; rendering may move to Rust
later). This amends the UI sequencing of [ADR 0008](0008-full-rust-application.md)
and narrows the Kotlin ownership list of [ADR 0007](0007-single-rust-core-selection.md).
It is not permission for production cutover, live-data migration, network
credentials or installing/publishing APKs. [ADR 0011](0011-rust-decides-http.md)
amends the transport part of §2: Rust decides HTTP, and Android executes each exchange.

## Context

ADR 0008 targeted a Rust renderer first (egui/eframe on `GameActivity`). Original
Material3 UI/interaction fidelity is a hard requirement, so every Compose control,
motion, list virtualization, text field, IME and accessibility behavior would have
to be rebuilt before any feature reached users. The 2026-12-12 review (subagent
reports; upstream claims came from search results and still need re-checking when
a toolkit is selected) found:

- egui/eframe: the only pure-Rust option already running on the API 23 baseline,
  but immediate-mode with no Material3 widgets; IME depends on the vendored winit
  hook. About 1k lines of the native workspace touch egui.
- Slint: closest Material styling, but documented minimum API 26 (drops the API 23
  flavor) and Android accessibility not yet released.
- Freya, Dioxus native, Makepad, Xilem/Masonry and iced: experimental or missing
  Android IME/accessibility.
- Flutter: minimum API 24; Compose Multiplatform and Android Views add nothing
  for an Android-only application.
- The existing Compose screens are the original UI by definition.

## Decision

1. **Rendering.** The existing Jetpack Compose screens render the application.
   Composables receive immutable state snapshots and emit user intents. They keep
   only presentation-local state without business meaning: scroll and list
   positions, animation, focus, ripple and text-field composition.
2. **Rust ownership.** Rust owns screen and application state machines, navigation
   decisions, persistence (Room databases through `ehviewer-storage`, settings
   through `ehviewer-preferences`), HTTP/session/cookie policy and transport,
   download and background policy, reader/image/archive pipelines and update
   handling. Rust decides; Kotlin executes effects that need Android objects
   (lifecycle, notifications, foreground service/`WorkManager`, SAF, permissions,
   WebView login and cookie handoff, clipboard, share and intents) and reports the
   result back. Kotlin must not re-decide or keep a fallback implementation.
3. **Renderer-agnostic contracts.** State and intent contracts carry no Compose,
   Android or JNI types. User-visible text is a message key plus arguments,
   images are handles, and time/locale formatting is a renderer concern only
   where Android resources decide it. A later Rust renderer must be able to
   consume the same contracts unchanged.
4. **Rust renderer deferred, not abandoned.** The egui/`GameActivity` bootstrap in
   `native/` is frozen as the reference spike for future Rust rendering: it keeps
   compiling and its existing gates keep running, but receives no new screens.
   Selecting Rust rendering again reopens the toolkit choice (egui, Slint once API
   23 and TalkBack are covered, or another option) as a new decision.
5. **Bridge.** Contracts cross into Kotlin through the existing `eh_ffi` JNI/CBOR
   V1 facade ([ADR 0002](0002-ffi-crate.md)). No binding generator is adopted
   now: UniFFI's Kotlin bindings add the JNA runtime. Revisit only with measured
   bridge cost.
6. **Workspace convergence.** The UI-independent `native/` crates
   (`ehviewer-database`, `ehviewer-storage`, `ehviewer-preferences` and the
   SignIn reducer) become callable from the application's Rust core
   (`app/src/main/rust`). How the two Cargo workspaces and lockfiles converge is
   decided and recorded in the first integration slice; the shipped lock is the
   one evidence lanes must eventually bind. Decided in
   [ADR 0010](0010-workspace-convergence.md).
7. **One SQLite owner per database file.** Room uses `AndroidSQLiteDriver`
   (platform SQLite); `ehviewer-storage` bundles its own SQLite. Two SQLite copies
   in one process do not share POSIX lock state and can corrupt a file they both
   open. A database moves from Room to Rust in one atomic slice covering every DAO,
   `Flow`/paging consumer and migration of that database; Room and Rust never open
   the same file in the same process.

Unchanged: API 23 and API 26 flavors, ADR 0007's single production architecture
with no runtime switch or Kotlin business fallback, copied fixtures only (never the
user's live database or downloads), transactional upgrades with crash/rollback
evidence, independent 95% owner gates, one finished bounded feature per commit,
and recorded failed attempts and unrun gates.

## Consequences

- UI fidelity is met by reusing the original composables. Refactoring a screen to
  render-only must not change its pixels or interactions; screenshot/interaction
  tooling is selected at the first screen slice.
- ADR 0008's renderer device gates (egui CJK IME, AccessKit TalkBack, winit
  lifecycle) no longer block product work; platform IME and TalkBack remain
  Android's, through Compose.
- Most Kotlin removal happens in view models, bridges/coordinators, `EhDB`/Room,
  DataStore glue, Ktor clients, spider and download managers. Composables and
  Android effect adapters remain Kotlin by design and are not incomplete Rust
  migration.
- The slice plan is re-ordered in [Full Rust migration](../roadmap.md).
