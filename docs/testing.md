# Testing

## Checks

The CI workflow (`.github/workflows/ci.yml`) runs these. Every commit runs them
first, the unit tests twice (the second time uncached).

```sh
cargo fmt --all -- --check
cargo fmt --manifest-path tools/xtask/Cargo.toml -- --check
cargo xtask layout
cargo xtask names
cargo xtask docs
cargo clippy --locked --all-targets --manifest-path tools/xtask/Cargo.toml --target-dir target/xtask -- -D warnings
cargo test --locked --manifest-path tools/xtask/Cargo.toml --target-dir target/xtask
python3 -B -m unittest discover -s tools/parity/tests
./gradlew --no-daemon --max-workers=2 -p gradle/build-logic test
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
RUSTDOCFLAGS='-D warnings' cargo doc --locked --workspace --all-features --no-deps
cargo xtask parity fetch             # the lanes' pinned inputs
cargo xtask parity jvm-utf8          # also writes the oracle a test replays
cargo test --locked --workspace --all-features
cargo xtask licenses --check
./gradlew --no-daemon --max-workers=2 spotlessCheck :android:testDebugUnitTest checkKotlinCoverage
# Parity lanes
cargo xtask parity datastore-serializer
cargo xtask parity ktor-cookies
bash tools/parity/database-schema/verify.sh
python3 -B tools/parity/icu-like/verify.py
python3 -B tools/parity/java-regex/verify.py
python3 -I tools/parity/room-paging/verify.py
python3 -I tools/parity/room-delegate/export.py --check
python3 -I tools/parity/room-migrations/export.py --check
# Coverage: every production source with code at 95% lines and functions
cargo xtask coverage --run
```

Local checks build Android for `aarch64-linux-android` only: Android Clippy
with `--target aarch64-linux-android` and the NDK compilers, and the arm64-v8a
APK. The CI workflow runs Android Clippy and the APK for the three ABIs.

CI runs both coverage checks on every push. Until the rewrite is complete, a new
screen may land before its tests, and its files fail them until the tests follow.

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
