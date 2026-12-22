# ADR 0003: The repository is the Rust application

- Status: Accepted

## Context

The Rust application needs one workspace, one lockfile, one set of gates and
one place for its documentation.

## Decision

- The repository root is one Cargo workspace. Members are `rust/apps/*` and
  `rust/crates/*`; patched upstream crates live in `rust/vendor/`.
- `rust/apps/ehviewer` is the composition root: the library `ehviewer`
  (`libehviewer.so`, and a static library for iOS).
- `client/android/` is the Android application module of the Gradle build at the root
  ([ADR 0013](0013-compose-multiplatform-ui.md)); its debug APK has the
  application ID `moe.tarsin.ehviewer.rust`, so it cannot replace the original
  application.
- The original Android application is a read-only reference. Commit
  `11c2e80c3` carries it; the `tools/parity/` lanes read its sources, resources
  and Roborazzi screenshot baselines from that commit through
  `tools/parity/tools/original.py`, never from the working tree.
- CI has two jobs: `check` (formatting, layout, naming, Clippy, rustdoc,
  tests, parity lanes, coverage) and `apk` (the debug APK). Both check out the
  full history.
- Every production source with code reaches 95% line and function coverage on its own
  (`cargo xtask coverage --run`).
- Each commit passes every gate; the unit tests run twice, the second time
  uncached.

## Consequences

- Building or testing the original application means checking out
  `11c2e80c3`. Lanes that need such a build take it as an explicit option;
  their frozen records verify without it.
- Moving a bound source requires rebinding its lane in the same commit.
- The third-party files of the lanes are pinned in `tools/parity/inputs.json`;
  `cargo xtask parity fetch` downloads the absent ones, and lanes with a JVM
  oracle require only the JDK's major version.
