# Testing

## Layers

- Unit tests live in `<module>/tests.rs` beside the code; integration tests
  live in `rust/crates/<name>/tests/` and import the crate by name.
- Tests are offline, deterministic and parallel-safe. They make no network
  requests. Fixtures shared by several crates live in `rust/test_data/`.
- Test names describe behaviour.
- Screen logic is tested through its typed API: construct a state, apply
  actions, assert the effects and the view.
- The Compose UI is tested with Robolectric (`client/android/src/test`) over view
  data the test builds and a fake `ShellSession`; the Rust library does not
  load on the host.
- Parity lanes under `tools/parity/` check behaviour against the original
  application's sources, JVM oracles and frozen records.
- Credentials never appear in test output or logs.

## Coverage

Every production source file that defines a function or has coverage records
must reach at least 95% line and 95% function coverage on its own. Test-only
modules are not measured, and `tools/xtask/src/coverage.rs` lists the few
device-only or drawing files it exempts, each with its reason:

```sh
cargo xtask coverage --run
```

Every Kotlin source file with code must reach at least 95% line coverage under
the Robolectric tests (Kover); `gradle/build-logic` (`KotlinQualityPlugin`)
exempts the activity, the process's Rust session and the Java classes whose
natives Rust registers:

```sh
./gradlew checkKotlinCoverage
```

## Before a commit

The commands are in the README. Every gate runs, the unit tests twice (the
second time uncached). A gate that was not run, and every failed attempt, is
recorded in [progress](progress.md). Every device run needs fresh permission.
Until the rewrite is complete, new screens land before their tests: the
coverage scripts run again once the tests catch up, and each commit records
them as not run.

`ehviewer-preferences` tests replay a JVM oracle:
`cargo xtask parity jvm-utf8` writes it first. `ehviewer-data` tests
replay `tools/parity/java-regex/expected.tsv`, which is committed.
