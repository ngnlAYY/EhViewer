# EhViewer (Rust)

The EhViewer application: a Rust core under a Compose Multiplatform UI
([ADR 0013](docs/adr/0013-compose-multiplatform-ui.md),
[ADR 0003](docs/adr/0003-rust-application-repository.md)).

The UI is Compose Multiplatform (Kotlin), Android first, then iOS. Its
navigation host renders the Rust core's back stack, the modal drawer with its
labels in the device's locale, system and predictive Back and the restored
stack, and every destination has its screen. The UI follows the original
EhViewer Android application closely in its look, interactions and usage, and
looks good; it need not be pixel-identical. The screens' Roborazzi screenshot
baselines are compared with the original's, read from commit `11c2e80c3`
through `tools/parity/tools/original.py`; see [the UI contract](docs/ui-parity.md).

## Layout

| Path | Contents |
| --- | --- |
| `rust/` | The application library (`apps/ehviewer`, `libehviewer.so`), its crates, patched upstream crates and test data |
| `client/` | The Compose UI and generated bindings (`shared/`) and the Android application (`android/`) |
| `gradle/build-logic/` | Included Gradle build: the Cargo, bindings, formatting, coverage and APK verification plugins |
| `tools/` | Parity lanes (`parity/`) and workspace gates (`xtask/`, `cargo xtask`) |
| `docs/` | [Architecture](docs/architecture.md) (with the package table), [roadmap](docs/roadmap.md), [decisions](docs/adr/), [testing](docs/testing.md), [style](docs/style.md) |

## Requirements

- Rust: `1.100.1` stable, components and Android targets pinned in
  `rust-toolchain.toml`.
- JDK 25 LTS (`.java-version`) for Gradle and the JVM oracles, found through
  `JAVA_HOME`; Python 3.12 or newer for the remaining parity lanes, which also
  need a C compiler.
- `curl`, for `cargo xtask parity fetch`: it downloads the lanes' pinned jars
  and ICU ([`tools/parity/inputs.json`](tools/parity/inputs.json)) that are
  absent, the jars into the Gradle cache. It is the only step of the checks
  that needs the network for them.
- Android SDK 37, Build Tools 37.0.0 and NDK r30 LTS (`30.0.16248370`) for
  Android builds. The SDK resolves from the Android environment or
  `local.properties`.
- Gradle 9.9.4 (the wrapper at the root). Gradle tasks of `gradle/build-logic`
  run Cargo for the Rust library and cache `gobley-uniffi-bindgen` 0.3.7
  (`.gradle/uniffi-bindgen/0.3.7/`, built with `cargo install --locked`) for the
  Kotlin bindings ([ADR 0013](docs/adr/0013-compose-multiplatform-ui.md)).
- cargo-llvm-cov 0.8.6
  (`cargo install --locked cargo-llvm-cov --version 0.8.6`) for the Rust
  coverage check.

## Checks

The CI workflow (`.github/workflows/ci.yml`) runs these; every commit runs them
first, the unit tests twice.

The Gradle test task verifies the Roborazzi screenshots of the theme, the shared
components and the screens (`client/android/src/test/screenshots`, no tolerance)
and compares them with the original's baselines extracted from commit `11c2e80c3` (the
clone needs that commit). Record a changed baseline with
`-Proborazzi.test.verify=false -Proborazzi.test.record=true`.

```sh
cargo fmt --all -- --check
cargo fmt --manifest-path tools/xtask/Cargo.toml -- --check
cargo xtask layout
cargo xtask names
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

`rust/apps/ehviewer/licenses.tsv` records the exact version of every library the
application ships, so a dependency update that changes `Cargo.lock` is followed
by `cargo xtask licenses`.

Local checks build Android for `aarch64-linux-android` only: Android Clippy
with `--target aarch64-linux-android` and the NDK compilers, and the arm64-v8a
APK. The CI workflow runs Android Clippy and the APK for the three ABIs.

## Android debug APK

```sh
./gradlew :android:assembleDebug   # local checks (arm64-v8a)
./gradlew --no-daemon --max-workers=2 :android:assembleDebug -PnativeAbis=arm64-v8a,x86_64,armeabi-v7a   # CI
```

`:android:assembleDebug` runs the `cargoBuild<Variant><Abi>` tasks (backed by
the shared `CargoBuildService`) to build `libehviewer.so` for each requested ABI
with the Cargo profile `android-debug` (dev checks, `opt-level` 1 with
`opt-level` 2 for external dependencies, the codec crates and the reader;
release builds use `release`) and the NDK (`ANDROID_NDK_HOME`, or the
`ndkVersion` below the SDK).
`generateUniffiBindings` writes the Kotlin bindings, and `client/android/` adds
the manifest, resources, `MainActivity`, the application class, the JNI callback classes (cookie
removal, image decoding, `WebView` page events, activity results, the biometric
prompt), the download service class, the daily check worker class
(`androidx.work`), the shortcuts activity and the TLS verifier component from
`client/android/maven` (verified against `ApkContract` in
`gradle/build-logic`). The manifest requests `REQUEST_INSTALL_PACKAGES` and
declares the `FileProvider` with authority `<application id>.fileprovider` over
the cache directories (`res/xml/filepaths.xml`) that serves a downloaded update
package to the installer.

`:android:verifyDebugApk` (wired onto `:android:assembleDebug` by
`ehviewer.android-app` in `gradle/build-logic`) then validates the APK: the
native libraries of exactly the requested ABIs (ELF headers, 16-KiB segment
alignment, the JNI and UniFFI exports), real DEX class definitions, the Maven
framework artifact hashes (`client/android/build/framework-artifacts.tsv`) and
class inventory, compile SDK stubs and narrowly named D8 support classes; unknown
JVM origins are rejected. APK identity, SDK levels, merged permissions,
exported components, 16-KiB ZIP alignment and signatures are checked before it
publishes `build/android/ehviewer-rust.apk`. Signing uses the local Gradle debug
key; the APK verifies v1/v2.

Nothing is installed or launched. The application ID `moe.tarsin.ehviewer.rust`
cannot upgrade the original application.

## Android release APK

```sh
EHVIEWER_RELEASE=1 ./gradlew :android:assembleRelease   # arm64-v8a
EHVIEWER_RELEASE=1 ./gradlew :android:assembleRelease -PnativeAbis=arm64-v8a,x86_64,armeabi-v7a
```

`:android:assembleRelease` builds the optimized `release` variant (Rust profile
`release`: fat LTO, one codegen unit, stripped debug info, packed relocations in
the Android library; R8 and resource shrinking with
`client/android/proguard-rules.pro` and `res/raw/keep.xml`), signs it
automatically with the release signing config, and writes
`client/android/build/outputs/apk/release/android-release.apk`.
`:android:verifyReleaseApk` (run by `assembleRelease`) checks the native
libraries and exports and that the release DEX keeps every class the Rust
sources name.

Release signing reads credentials from the environment first, then Gradle
properties, then `local.properties`: `EHVIEWER_RELEASE_STORE_FILE`,
`EHVIEWER_RELEASE_STORE_PASSWORD`, `EHVIEWER_RELEASE_KEY_ALIAS`,
`EHVIEWER_RELEASE_KEY_PASSWORD` and optional `EHVIEWER_RELEASE_STORE_TYPE`
(or `ehviewer.release.storeFile`, `ehviewer.release.storePassword`,
`ehviewer.release.keyAlias`, `ehviewer.release.keyPassword`,
`ehviewer.release.storeType`). Relative store paths resolve from the repository
root. When no credentials are configured, the build creates and reuses a local
source-only keystore at `.gradle/signing/release.keystore` (PKCS12, RSA 4096,
alias `ehviewer`) via the `:android:ensureReleaseKeystore` task. Production
identity and cutover remain separate steps.

### Publishing a release

Publishing is the owner's decision. Raise `versionCode` and `versionName` in
`client/android/build.gradle.kts` (Android refuses to install a lower
`versionCode` over a higher one) and build with `EHVIEWER_RELEASE=1`; a build
without it follows the CI update channel by default. Sign with the same key as
the installed releases, which Android requires for an update; the generated
local keystore exists on one machine only, and which key releases use is the
owner's decision. Publish the APK as a release of the repository that
`Cargo.toml` names, with a tag equal to `versionName` character for character
(no added `v`): the updater offers the latest release whenever its tag differs
from the installed version name. Put the ABI (`arm64-v8a`, `x86_64`,
`armeabi-v7a`) in the name of each APK asset: the updater takes the first asset
whose name contains the device's ABI, else the first asset
([ehviewer-updater](rust/crates/ehviewer-updater/README.md)).

## Device runs

Min SDK 23 and target SDK 37 are build settings, not device evidence. The
[roadmap](docs/roadmap.md) lists the open device checks. Credentials never go
through logs; see [input gates](docs/ui-parity.md#android-input-gates).

## License

GPL-3.0-or-later; see [LICENSE](LICENSE) and [NOTICE](NOTICE).
