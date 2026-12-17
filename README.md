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
| `rust/apps/ehviewer` | Composition root and UniFFI library `ehviewer` (`libehviewer.so`, and a static library for iOS) |
| `rust/crates/ehviewer-{domain,net,http,engine,data,spider,reader,download,updater,archive,image,codec-limits}` | Rules and screen logic, the site, the HTTP transport, the site engine, the data services around it, the page fetcher, the reader page loaders, the download manager, the application updater, archives, images, codec limits |
| `rust/crates/ehviewer-{database,storage,preferences}` | Room schemas, SQLite access, DataStore files |
| `rust/crates/ehviewer-i18n` | The string catalog: typed keys, the resources of every shipped locale, formatting, plural rules and locale resolution |
| `rust/crates/ehviewer-effects` | The platform effects the screens request: a typed port, its events and rules, a desktop implementation |
| `rust/crates/ehviewer-screens` | The screen models: back stack over the shell, per-screen work, platform answers by ticket, saved state, and the model of every screen (sign-in, gallery lists and search, detail, comments, progress, reader, downloads, favorites, history, settings) |
| `rust/crates/ehviewer-{signin,text-input,android}` | Sign-in rules, secure-text policy, Android adapter |
| `rust/vendor/` | Patched upstream crates: zip, lzma-rust2, image-webp |
| `rust/test_data/` | Offline fixtures several crates share |
| `client/shared/` | Kotlin Multiplatform library: the Compose UI and the generated UniFFI bindings |
| `client/android/` | The Android application module: manifest, resources, `MainActivity`, platform classes |
| `gradle/build-logic/` | Included Gradle build: the Cargo, bindings, formatting and coverage plugins |
| `tools/parity/` | Evidence lanes bound to the original application |
| `tools/scripts/` | Gates and tools |
| `docs/` | [Architecture](docs/architecture.md), [roadmap](docs/roadmap.md), [progress](docs/progress.md), [decisions](docs/adr/), [testing](docs/testing.md), [style](docs/style.md) |

## Requirements

- Rust: the nightly, components and Android targets pinned in
  `rust-toolchain.toml`.
- Python 3.12 or newer for the gates and lanes; a JDK (`.java-version`) for
  Gradle and the JVM oracles.
- Android SDK 37, Build Tools 37.0.0 and NDK 29.0.14206865 for Android builds.
  The SDK resolves from `--sdk`, the Android environment, or `local.properties`.
- Gradle 9.5.1 (the wrapper at the root). Gradle tasks of `gradle/build-logic` run Cargo
  for the Rust library and `gobley-uniffi-bindgen` 0.3.7 (installed with
  `cargo install --locked`) for the Kotlin bindings
  ([ADR 0013](docs/adr/0013-compose-multiplatform-ui.md)).

## Checks

The CI workflow (`.github/workflows/ci.yml`) runs these; every commit runs them
first, the unit tests twice; the coverage scripts run again once the tests
catch up with the rewrite.

The Gradle test task verifies the Roborazzi screenshots of the theme and the
shared components (`client/android/src/test/screenshots`, no tolerance) and compares
them with the original's baselines extracted from commit `11c2e80c3` (the
clone needs that commit). Record a changed baseline with
`-Proborazzi.test.verify=false -Proborazzi.test.record=true`.

```sh
cargo fmt --all -- --check
python3 -B tools/scripts/check_source_layout.py
python3 -B tools/scripts/check_names.py
python3 -B -m unittest discover -s tools/scripts/tests -t .
python3 -B -m unittest discover -s tools/parity/tests
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
RUSTDOCFLAGS='-D warnings' cargo doc --locked --workspace --all-features --no-deps
python3 -B tools/parity/jvm-utf8/verify.py          # also writes the oracle a test replays
cargo test --locked --workspace --all-features
python3 -B tools/scripts/export_licenses.py --check
./gradlew --no-daemon --max-workers=2 :android:testDebugUnitTest   # Compose tests on Robolectric, with the screenshot verification
./gradlew --no-daemon --max-workers=2 spotlessCheck               # ktfmt Google style of the Kotlin and Gradle sources
# Parity lanes
python3 -B tools/parity/tools/export_signin_baseline.py --output tools/parity/fixtures/signin --check
bash tools/parity/secure-text/check_host.sh --coverage
python3 -I tools/parity/datastore-serializer/verify.py
python3 -I tools/parity/ktor-cookies/verify.py
bash tools/parity/database-schema/verify.sh
python3 -B tools/parity/icu-like/verify.py
python3 -B tools/parity/java-regex/verify.py
python3 -I tools/parity/room-paging/verify.py
python3 -I tools/parity/room-delegate/export.py --check
python3 -I tools/parity/room-migrations/export.py --check
# Coverage: every production source with code at 95% lines and functions
python3 -B tools/scripts/check_coverage.py --run
python3 -B tools/scripts/check_kotlin_coverage.py --run   # Kover: 95% of the lines of every Kotlin source file
```

Local checks build Android for `aarch64-linux-android` only: Android Clippy
with `--target aarch64-linux-android` and the NDK compilers, and the arm64-v8a
APK. The CI workflow runs Android Clippy and the APK for the three ABIs.

## Android debug APK

```sh
python3 -B tools/scripts/build_apk.py --abi arm64-v8a   # local checks
python3 -B tools/scripts/build_apk.py --abi arm64-v8a --abi x86_64 --abi armeabi-v7a --jobs 2   # CI
```

The script runs `./gradlew :android:assembleDebug -PnativeAbis=...`: the
`cargoBuild<Variant><Abi>` tasks build `libehviewer.so` for each requested
ABI with the Cargo profile `android-debug` (dev checks, `opt-level` 1 with
`opt-level` 2 for external dependencies and codec crates; release builds use
`release`) and the NDK (`ANDROID_NDK_HOME`, or the `ndkVersion` below the SDK),
`generateUniffiBindings` writes the Kotlin bindings, and `client/android/` adds the
manifest, resources, `MainActivity`, the JNI callback classes (cookie
removal, image decoding, `WebView` page events, activity results, the
biometric prompt), the download service class, the daily check worker class
(`androidx.work`), the shortcuts activity and the TLS verifier component from
`client/android/maven` (pinned by hash in `tools/scripts/build_apk.py`). The manifest
requests `REQUEST_INSTALL_PACKAGES` and declares the `FileProvider` with
authority `<application id>.fileprovider` over the cache directories
(`res/xml/filepaths.xml`) that serves a downloaded update package to the
installer.

The script then validates the APK: the native libraries of exactly the
requested ABIs (ELF headers, 16-KiB segment alignment, the JNI and UniFFI
exports), real DEX class definitions, the Maven framework artifact hashes
(`client/android/build/framework-artifacts.tsv`) and class inventory, compile SDK
stubs and narrowly named D8 support classes; unknown JVM origins are
rejected. APK identity, SDK levels, merged permissions, exported components,
16-KiB ZIP alignment and signatures are checked before it writes
`build/android/ehviewer-rust.apk`. Signing uses the local Gradle debug key; the
APK verifies v1/v2.

Nothing is installed or launched. The application ID `moe.tarsin.ehviewer.rust`
cannot upgrade the original application.

## Device runs

Min SDK 23 and target SDK 37 are build settings, not device evidence. Debug
builds ran on one phone (Android 15, zh-CN; see `docs/progress.md`): the first
screen, the device and application locales, CJK text, touch, the drawer, Back
and the stack after recreation and process death, the gallery lists with the
search bar, the gallery detail, a download, the reader of a network gallery,
of a download and of an archive opened from a file, the downloads, favorites,
history and settings screens, and the home list in landscape. The IME,
selection and autofill, TalkBack, predictive Back, low memory, other Android
versions, a sign-in with credentials and the screenshot comparison are unrun
on a device.
Credentials never go through logs; see [input gates](docs/ui-parity.md#android-input-gates).

## License

GPL-3.0-or-later; see [LICENSE](LICENSE) and [NOTICE](NOTICE).
