# Building

## Requirements

- Rust `1.100.1` stable through `rustup`; `rust-toolchain.toml` pins it with
  its components and Android targets.
- JDK 25 LTS (`.java-version`), found through `JAVA_HOME`.
- Android SDK 37, Build Tools 37.0.0 and NDK r30 LTS (`30.0.16248370`). The SDK
  resolves from the Android environment or `local.properties`, the NDK from
  `ANDROID_NDK_HOME` or the `ndkVersion` below the SDK.
- Gradle comes with the wrapper at the root. Its tasks run Cargo and build
  `gobley-uniffi-bindgen` 0.3.7 once, into `.gradle/uniffi-bindgen/0.3.7/`.

The [checks](testing.md#checks) also need:

- Python 3.12 or newer and a C compiler, for the parity lanes.
- `curl`, for `cargo xtask parity fetch`: it downloads the lanes' pinned jars
  and ICU ([`tools/parity/inputs.json`](../tools/parity/inputs.json)) that are
  absent. It is the only step of the checks that needs the network for them.
- cargo-llvm-cov 0.8.6 (`cargo install --locked cargo-llvm-cov --version 0.8.6`),
  for the Rust coverage.

## Debug APK

```sh
./gradlew :android:assembleDebug   # local checks (arm64-v8a)
./gradlew --no-daemon --max-workers=2 :android:assembleDebug -PnativeAbis=arm64-v8a,x86_64,armeabi-v7a   # CI
```

The APK is `build/android/ehviewer-rust.apk`, signed with the local Gradle debug
key. Nothing is installed or launched.

`:android:assembleDebug` runs the `cargoBuild<Variant><Abi>` tasks, which build
`libehviewer.so` for each ABI with the Cargo profile `android-debug`: the checks
of the dev profile, with the external crates, the codecs, the reader and the
archives optimized. `generateUniffiBindings` writes the Kotlin bindings, and
`client/android/` adds the manifest, the resources and the platform classes.

`:android:verifyDebugApk` then checks the APK before it is published there: the
native libraries of exactly the requested ABIs (ELF headers, 16 KiB alignment, the
JNI and UniFFI exports), real DEX classes of known origin, the Maven artifacts by
their hashes, and the APK's identity, SDK levels, merged permissions, exported
components, ZIP alignment and signature. The expected values are in `ApkContract`
of `gradle/build-logic`.

## Release APK

```sh
EHVIEWER_RELEASE=1 ./gradlew :android:assembleRelease   # arm64-v8a
EHVIEWER_RELEASE=1 ./gradlew :android:assembleRelease -PnativeAbis=arm64-v8a,x86_64,armeabi-v7a
```

The APK is `client/android/build/outputs/apk/release/android-release.apk`: the
Cargo profile `release` (fat LTO, one codegen unit, no debug information) and R8
with resource shrinking (`client/android/proguard-rules.pro`, `res/raw/keep.xml`).
`:android:verifyReleaseApk` checks the native libraries and that the release DEX
keeps every class the Rust sources name. A build without `EHVIEWER_RELEASE`
follows the CI update channel by default.

### Signing

The credentials come from the environment first, then from Gradle properties, then
from `local.properties`:

| Environment | Property |
| --- | --- |
| `EHVIEWER_RELEASE_STORE_FILE` | `ehviewer.release.storeFile` |
| `EHVIEWER_RELEASE_STORE_PASSWORD` | `ehviewer.release.storePassword` |
| `EHVIEWER_RELEASE_KEY_ALIAS` | `ehviewer.release.keyAlias` |
| `EHVIEWER_RELEASE_KEY_PASSWORD` | `ehviewer.release.keyPassword` |
| `EHVIEWER_RELEASE_STORE_TYPE` (optional) | `ehviewer.release.storeType` |

A relative store path starts at the root of the repository. Without credentials
the build creates a local keystore at `.gradle/signing/release.keystore` (PKCS12,
RSA 4096, alias `ehviewer`) and uses it again.

### Publishing

Publishing is the owner's decision.

1. Raise `versionCode` and `versionName` in `client/android/build.gradle.kts`.
   Android refuses to install a lower `versionCode` over a higher one.
2. Build the release APK with `EHVIEWER_RELEASE=1` and sign it with the key of the
   installed releases, which Android requires for an update. The keystore the build
   creates by itself exists on one machine only.
3. Publish the APK as a release of the repository that `Cargo.toml` names, with a
   tag equal to `versionName` character for character, without an added `v`: the
   updater offers the latest release whenever its tag differs from the installed
   version name.
4. Put the ABI (`arm64-v8a`, `x86_64`, `armeabi-v7a`) into the name of each APK
   asset. The updater takes the first asset whose name contains the ABI of the
   installed build, else the first asset
   ([ehviewer-updater](../rust/crates/ehviewer-updater/README.md)).

The application ID `moe.tarsin.ehviewer.rust` cannot upgrade the original
application.
