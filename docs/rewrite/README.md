# Rust Rewrite

This directory is the maintainer guide for the Rust-first EhViewer rewrite.
The live application keeps Android lifecycle and UI integration in Kotlin while
business rules and CPU-intensive work run in Rust. The full-stack target moves
state, persistence and effect execution into Rust while the existing Compose
screens render ([ADR 0009](adr/0009-compose-rendering-rust-core.md)); Rust
rendering is deferred. See [Full Rust migration](full-rust.md).

## Documents

- [Progress](progress.md): current full-application feature board, completed slices
  and still-unrun product/device gates.

- [Architecture](architecture.md): layers, dependency direction, and boundary
  ownership.
- [Style](style.md): formatting, naming, documentation, and comment rules.
- [Testing](testing.md): the critical-feature test pyramid and the mandatory
  95% coverage gates.
- [Migration](migration.md): the slice-by-slice workflow and rollback rules.
- [ADR 0001](adr/0001-rawzip-reader.md): bounded streaming ZIP metadata for
  the transitional archive reader.
- [ADR 0002](adr/0002-ffi-crate.md): versioned JNI/CBOR ownership in the target
  `eh_ffi` crate without changing exported Java symbols.
- [ADR 0003](adr/0003-session-lifecycle.md): Rust-planned session restore,
  authentication handoff, guest entry, and logout with serialized Android effects.
- [ADR 0004](adr/0004-coordinated-mvp-rollout.md): atomic, independently reversible
  activation of the migrated Rust MVP modules and their cross-module device contract.
- [ADR 0005](adr/0005-gallery-navigation.md): versioned, legacy-compatible parsing
  of gallery detail and reader-page navigation references.
- [ADR 0006](adr/0006-reader-fetch-policy.md): pure Reader Fetch policy with
  Android-owned effects, strict post-selection behavior, and deterministic cleanup.
- [ADR 0007](adr/0007-single-rust-core-selection.md): Rust is the sole production
  core; no runtime switch or Kotlin fallback.
- [ADR 0008](adr/0008-full-rust-application.md): full Rust application target,
  including UI.
- [ADR 0009](adr/0009-compose-rendering-rust-core.md): Compose renders over
  Rust-owned state and effects first; Rust rendering deferred.

## Non-Negotiable Gates

Every migrated critical feature must:

1. live behind a documented, versioned contract;
2. compile and test without Android when it is domain logic;
3. pass format, lint, rustdoc, and Kotlin style checks;
4. reach at least 95% line and function unit-test coverage in its Rust package;
5. retain an explicit rollback path until Android integration is verified.
