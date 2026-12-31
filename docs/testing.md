# Testing

## Checks

```sh
cargo xtask check                  # every check; the end names the failed ones
cargo xtask check layout clippy    # some of them
cargo xtask check --list
```

Every commit runs all of them first, and the unit tests a second time, uncached:
`cargo xtask check test` and `./gradlew :android:testDebugUnitTest --rerun`.

| Check | What it runs |
| --- | --- |
| `format` | rustfmt over the workspace and `tools/xtask` |
| `layout` | `cargo xtask layout`: the [source layout rules](architecture.md#source-layout-rules), and that the crates of `rust/vendor` are the ones built |
| `names` | `cargo xtask names`: the [naming rules](style.md) |
| `docs` | `cargo xtask docs`: links and translations |
| `licenses` | `cargo xtask licenses --check` |
| `tools` | Clippy and tests of `tools/xtask`, tests of the parity tools |
| `clippy` | Clippy for the host |
| `clippy-android` | Clippy for Android with the compilers of the NDK |
| `rustdoc` | The crates' documentation, without a warning |
| `test` | The Rust tests, after the JVM oracle some of them replay is written |
| `parity` | The [parity lanes](../tools/parity/README.md), after their pinned inputs are fetched |
| `coverage` | `cargo xtask coverage --run`: see [Coverage](#coverage) |
| `build-logic` | Tests of the Gradle plugins in `gradle/build-logic` |
| `client` | Kotlin format, tests with screenshots, coverage, and the debug APK with its verification |

`tools/xtask/src/check.rs` holds their commands. The CI workflow
(`.github/workflows/ci.yml`) runs every check on each push, with `--all-abis`:
`clippy-android` and `client` then build for the three ABIs, and otherwise for
arm64-v8a only. What the checks need is under
[Requirements](building.md#requirements).

Until the rewrite is complete, a new screen may land before its tests, and its
files fail both coverage checks until the tests follow.

### Files the checks compare

- `rust/apps/ehviewer/licenses.tsv` records the exact version of every Rust crate
  linked into the application, and the APK carries their license texts, the
  application's [LICENSE](../LICENSE) and [NOTICE](../NOTICE), and libwebp's
  license under `META-INF/licenses/`. A dependency update that changes
  `Cargo.lock`, and a change to `LICENSE` or `NOTICE`, is followed by
  `cargo xtask licenses`.
- `client/android/src/test/screenshots` holds the Roborazzi screenshots of the
  theme, the shared components and the screens. The Gradle test task verifies them
  without tolerance and compares them with the original's, read from commit
  `11c2e80c3` through `tools/parity/tools/original.py` (the clone needs that
  commit). `-Proborazzi.test.verify=false -Proborazzi.test.record=true` records a
  changed one.
- `docs/i18n` holds the [translations](style.md#translations). A changed English
  document fails `cargo xtask docs` until its translations follow.
- `ehviewer-preferences` tests replay a JVM oracle, which
  `cargo xtask parity jvm-utf8` writes from the inputs of
  `cargo xtask parity fetch`. `ehviewer-data` tests replay
  `tools/parity/java-regex/expected.tsv`, which is committed.

## Layers

- Unit tests live in `<module>/tests.rs` beside the code; integration tests
  live in the `tests/` directory of their package and import the crate by name.
- Tests are offline, deterministic and parallel-safe. They make no network
  requests. Fixtures shared by several crates live in `rust/test_data/`.
- Test names describe behaviour.
- Screen logic is tested through its typed API: construct a state, apply
  actions, assert the effects and the view.
- The Compose UI is tested with Robolectric (`client/android/src/test`) over view
  data the test builds and a fake `ShellSession`; the Rust library does not
  load on the host.
- [Parity lanes](../tools/parity/README.md) check behaviour against the original
  application's sources, JVM oracles and frozen records.
- Credentials never appear in test output or logs.

## Coverage

Every production source file that defines a function or has coverage records
must reach at least 95% line and 95% function coverage on its own. Test-only
modules and `ehviewer-testing` are not measured, and
`tools/xtask/src/coverage.rs` lists the device-only files it exempts, each with
its reason:

```sh
cargo xtask coverage --run
```

Every Kotlin source file with code must reach at least 95% line coverage under
the Robolectric tests (Kover); `gradle/build-logic` (`KotlinCoverageVerifier`)
exempts the activity, the process's Rust session and image requests, and the
Java classes whose natives Rust registers:

```sh
./gradlew checkKotlinCoverage
```

Kover reports lines per file; a file of `expect` declarations or bodiless
interfaces has no record.

## Device runs

Min SDK 26 and target SDK 37 are build settings, not device evidence. Every device
run needs fresh permission; the [roadmap](roadmap.md) lists the open device checks.
Credentials never go through logs; see
[input gates](ui-parity.md#android-input-gates).
