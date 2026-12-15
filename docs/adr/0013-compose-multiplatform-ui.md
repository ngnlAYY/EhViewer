# ADR 0013: The UI is Compose Multiplatform over the Rust core

- Status: Accepted

## Context

The owner chose Compose Multiplatform (Kotlin) for the UI and kept the Rust
core. Behaviour, rules, data and platform adapters are Rust
([ADR 0004](0004-typed-screen-apis.md)); the screen models of
`ehviewer-screens` hold each screen's state and work independent of any UI
toolkit.

## Decision

- **UI.** The UI is Compose Multiplatform (Kotlin) with Material 3. Android
  comes first, then iOS. There is no desktop target and no JVM anywhere in the
  product: Android runs the Kotlin on ART, iOS on Kotlin/Native. Gradle needs a
  JDK to build; nothing of it ships.
- **Written fresh.** The Compose UI is not ported from the original's Compose
  sources. The original stays the reference for look and behaviour: its
  screenshots and the baselines of [ui-parity](../ui-parity.md).
- **No logic in Kotlin.** Compose screens render the view data of the screen
  models and send their inputs. Kotlin holds UI and thin platform glue only: the
  activity, the Java and Kotlin classes whose natives Rust registers, and the
  theme source of the platform.
- **Bindings.** UniFFI generates the Kotlin API; Gobley (the
  `dev.gobley.cargo`, `dev.gobley.uniffi` and `dev.gobley.rust` Gradle
  plugins, 0.3.7, which pins `uniffi_bindgen` =0.29.4 and so `uniffi` =0.29.4
  on the Rust side) builds the library for the Android ABIs, links it for the iOS
  targets and generates the bindings from the built library. Kotlin on Android
  uses UniFFI's JNA runtime. The boundary is coarse: the UI reads a typed view
  snapshot per change, sends its inputs as calls and learns of a change through
  a callback interface. Nothing crosses it per frame.
- **The UniFFI library is `apps/ehviewer`.** One `libehviewer.so` serves a
  process: the services, the JNI natives the platform classes call (the download
  service, the daily check worker, the activity intents, the effects' callbacks)
  and the UniFFI surface share its statics. A second library would run a second
  copy of every static and of the services. The surface is the `ffi` module of
  the application crate, typed plain Rust with UniFFI derive macros, no
  string-coded or serialized values; the crate also builds as `staticlib` for
  the iOS link. A crate between the screens and the application would only
  forward.
- **Layout.** One Gradle build at the repository root (wrapper 9.5.1).
  `shared` is the Kotlin Multiplatform library: the shared Compose UI and the
  generated bindings, with the `androidTarget` and the `iosArm64` and
  `iosSimulatorArm64` targets. `android` is the Android application module
  (application ID `moe.tarsin.ehviewer.rust`): the manifest, resources, the
  activity and the platform classes. AGP 9 does not combine
  `com.android.application` with `kotlin.multiplatform` in one module, so
  the application is its own module over `shared`. The iOS targets cannot build
  on Linux: the Linux build leaves them out (`kotlin.native.ignoreDisabledTargets`)
  and the iOS build waits for macOS.
- **Toolchain.** Gradle 9.5.1, AGP 9.2.1, Kotlin 2.4.0, Compose Multiplatform
  1.11.0, JDK 25, compileSdk and targetSdk 37, minSdk 23, NDK 29.0.14206865,
  build tools 37.0.0.
- **AGP compatibility flags.** Gobley 0.3.7 works with Kotlin 2.4.0 and AGP
  9.2.1 only through three deprecated AGP 9 switches in `gradle.properties`:
  `android.builtInKotlin=false`, `android.newDsl=false` and
  `android.sourceset.disallowProvider=false`. Its Cargo plugin finds the
  Android target only as the legacy `KotlinAndroidTarget` of
  `androidTarget()` over `com.android.library`; the AGP 9 library plugin
  for Kotlin Multiplatform (`com.android.kotlin.multiplatform.library`) fails
  with "Android JVM targets are added, but Android Gradle Plugin is not found".
  It adds the generated `jniLibs` directory as a provider to the Android source
  set, which AGP 9 refuses unless the third switch is off; the Gobley tasks carry
  the dependency, which the build output confirms (the arm64 library is in the
  APK). AGP 10 removes the three switches. Their end is one of: a Gobley release
  that supports the AGP library plugin, or Gradle tasks of the repository that run
  Cargo and the bindings generator. Which one is decided when AGP 10 or Gobley
  moves.
- **Theme.** The theme is Compose's Material 3: dynamic color on Android 12 and
  later and a baseline scheme otherwise; the wallpaper seed scheme of the
  original for Android 8.1 to 11 comes with the theme step. `ehviewer-theme`
  (Material 3 values in Rust) has no user once the UI is Kotlin; it stays with its
  parity lanes until that step decides whether to remove it, which is its own
  step.
- **Rust UI crates.** `ehviewer-text-input::secure_text` stays with its lane
  until the sign-in screen decides whether its rules serve the password field.
  The host platform `Desktop` of `apps/ehviewer` serves the tests.
- **Gates.** Gradle builds the debug APK. `scripts/build_apk.py` runs the build
  and checks the result: identity, SDK levels, permissions, exported components,
  native libraries (ABIs, exports, 16-KiB alignment), the DEX inventory (the
  application's reviewed classes and classes of hash-recorded artifacts of
  reviewed Maven groups), the manifest, resources and signature. Kotlin unit
  tests run with Robolectric.

## Consequences

- The Rust screen models stay the owner of behaviour; each Compose screen is
  one step of the [roadmap](../roadmap.md) and is accepted against the original's
  screenshots.
- Every UniFFI type is part of the contract between two build systems; a change
  of the `ffi` module changes the generated Kotlin.
- JNA adds `libjnidispatch.so` to each ABI and a reflective call per FFI call;
  the coarse boundary keeps that off any frame path.
- The device gates of ADR 0002 (IME, selection, TalkBack, system bars, predictive
  Back, rotation, restore, low memory, screenshots) apply to the Compose UI and
  are unrun.
