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
- **Bindings.** UniFFI generates the Kotlin API with `gobley-uniffi-bindgen`
  0.3.7, which writes Kotlin Multiplatform bindings for Android (JNA) and
  Kotlin/Native and pins `uniffi_bindgen` =0.29.4, so `uniffi` =0.29.4 on the
  Rust side. The boundary is coarse: the UI reads a typed view snapshot per
  change, sends its inputs as calls and learns of a change through a callback
  interface. Nothing crosses it per frame.
- **The UniFFI library is `rust/apps/ehviewer`.** One `libehviewer.so` serves a
  process: the services, the JNI natives the platform classes call (the download
  service, the daily check worker, the activity intents, the effects' callbacks)
  and the UniFFI surface share its statics. A second library would run a second
  copy of every static and of the services. The surface is the `ffi` module of
  the application crate, typed plain Rust with UniFFI derive macros, no
  string-coded or serialized values; the crate also builds `staticlib` on macOS
  when requested for the iOS link. A crate between the screens and the application would only
  forward.
- **Screen surfaces.** The surface is the navigator's. `Shell` is the surface
  of the application root: its snapshot holds the back stack (per entry an id
  that is never reused, a typed `Destination` enum with its arguments, the
  title of the top bar in the shell's locale and whether it is the root), the
  drawer, the root's state and the services' phase; its inputs are calls; its
  listener has `changed()` and `entry_changed(entry)`. A screen's surface is
  one `uniffi::Object` handle per entry, found by the entry id of the stack:
  `snapshot()` returns a record built from the model's view data, each input is
  a method, and `entry_changed(entry)` tells Kotlin to read it again. The
  handle reaches its model through `Access`. Rust pumps the models after an
  input and when something for them arrives (`scope::wake`), never on a timer:
  a source of changes outside the models announces them. Types that hold
  `usize`, borrowed or trait-object fields are mirrored as records and enums in
  `ffi`; `uniffi` stays in `rust/apps/ehviewer`. The saved stack is a typed record of destinations
  that Kotlin keeps in the platform's saved state; a screen adds the state its
  model keeps as a typed field of the saved entry when its handle lands. A
  screen's Kotlin side takes an `EntryView`: the handle as its generated
  interface and the snapshot it shows, which `ShellSession` returns by entry id,
  so the tests drive the screen with a fake. Kotlin reads a screen's first
  snapshot where the screen enters the composition and every later one on the
  default dispatcher: the notices that come during a read end in one read. A
  long list crosses as a `RowPatch`, the rows that changed since the revision
  Kotlin holds, and `RowStore` places them. The long-press actions, the search
  bar and the account button of a screen are handles of their own
  (`EntryActions`, `EntrySearch`, `EntryAccount`) that every screen that has
  them shares. A platform `WebView` is created and attached by its Rust
  adapter; the screen only gives it the window area it fills (`expect/actual`
  `WebViewArea`: the Android actual reports the area in pixels, the iOS actual
  shows nothing yet). Kotlin keeps the one session of the process (the
  navigator exists once per process), renders the snapshot, follows the
  drawer's open state the snapshot says and reports the drawer's settling, and
  sends system and predictive Back to `back()`. The application root owns the
  snackbar host: a screen that has something to say hands the text to Rust as
  a tip (`LocalTip`), and Rust queues it with the shell's own snackbars (the
  metered-network warning, the clipboard offer, the update notices) and
  numbers the one that shows; the host reports how it ended and its height,
  which floating buttons add to their bottom padding (`snackbarPadding`). The
  platform supplies only the toast, the page the assistant sees and the
  activity's resumed state (`RootPlatform`).
- **Layout.** One Gradle build at the repository root (wrapper 9.9.4).
  `client/shared` (`:shared`) is the Kotlin Multiplatform library
  (`com.android.kotlin.multiplatform.library`): the shared Compose UI and the
  generated bindings, with the `androidLibrary` target and the `iosArm64` and
  `iosSimulatorArm64` targets. `client/android` (`:android`) is the Android application module
  (application ID `moe.tarsin.ehviewer.rust`, AGP's built-in Kotlin): the
  manifest, resources, the activity and the platform classes. AGP 9 does not
  combine `com.android.application` with `kotlin.multiplatform` in one module, so
  the application is its own module over `:shared`. `gradle/build-logic` is the included
  build with the repository's plugins. The iOS targets cannot build on Linux: the
  Linux build leaves them out (`kotlin.native.ignoreDisabledTargets`) and the
  iOS build waits for macOS.
- **Toolchain.** Gradle 9.9.4, AGP 9.5.3, Kotlin 2.5.0, Compose Multiplatform
  1.11.0, JDK 25, compileSdk and targetSdk 37, minSdk 23, NDK 30.0.16248370,
  build tools 37.0.0.
- **Rust in Gradle.** The repository owns the tasks that build the Rust
  library and generate the bindings; they are typed tasks of `gradle/build-logic`
  (`ehviewer.rust-jni-libs`, `ehviewer.uniffi-bindings`), and no Gradle plugin
  of a third party runs Cargo.
  - `cargoBuild<Variant><Abi>` (module `:android`) runs `cargo build --locked -p
    ehviewer --lib --target <triple>` with the NDK's compilers and linker, one
    cacheable task per variant and ABI of `-PnativeAbis` (default
    `arm64-v8a`). Its inputs are `Cargo.lock`, `rust-toolchain.toml`, `.cargo/**`, every
    `Cargo.toml` and production sources below `rust/crates`, `rust/apps`, and
    `rust/vendor`, the `EHVIEWER_*` variables the library embeds and, unless
    they name both the commit and its time, the commit of `HEAD`; its output is `libehviewer.so` in a generated `jniLibs`
    directory that the Variant API adds to the variant
    (`sources.jniLibs.addGeneratedSourceDirectory`). The NDK is
    `ANDROID_NDK_HOME` or the `ndkVersion` below the SDK of `sdk.dir`.
    `libjnidispatch.so` comes from the JNA AAR.
  - `installUniffiBindgen` (module `shared`) runs `cargo install --locked
    gobley-uniffi-bindgen --version =0.3.7` into
    `.gradle/uniffi-bindgen/0.3.7/`, or copies a binary of that version from
    Cargo's bin directory. The published crate carries its lockfile, so the
    generator's dependencies are fixed by the crate's version. A member crate of the workspace would put the
    generator's dependency tree into the application's `Cargo.lock`, its
    licenses list and every workspace gate for a tool that never ships.
  - `generateUniffiBindings` runs the generator in library mode over a host
    build of `libehviewer` (`cargoBuildHostLibrary`; the metadata is the same on
    every target, so the bindings need neither the NDK nor an iOS toolchain),
    with the settings of `rust/apps/ehviewer/uniffi.toml` and the Kotlin version of
    the build. It writes the `commonMain`, `androidMain` and `nativeMain` sources
    and the C header below `client/shared/build/generated/uniffi`; the source sets
    take the directories as generated sources, so nothing generated is checked
    in.
  - `cargoBuildIosArm64` and `cargoBuildIosSimulatorArm64` build the static
    library for `aarch64-apple-ios` and `aarch64-apple-ios-sim`; the
    `ehviewer` cinterop of each iOS target reads the generated header and links
    that library (`client/shared/src/nativeInterop/cinterop/ehviewer.def`). The tasks
    run on macOS only and are skipped elsewhere; they have not run.
  - The generated Kotlin needs JNA (Android), `kotlinx-coroutines-core` and
    `atomicfu` at run time; `shared` declares them.
- **Theme.** The theme is Compose's Material 3 with the original's colors:
  dynamic color on Android 12 and later, the scheme materialkolor 4.1.1 seeds
  from the wallpaper's colors on Android 8.1 to 11, the baseline dark scheme and
  the expressive light scheme otherwise, black surfaces in the dark scheme when
  `black_dark_theme` is set. Typography and shapes are Material 3's defaults and
  the motion scheme is the expressive one with the effects spring for spatial
  motion. The dark mode (`theme_2`), `black_dark_theme` and
  `harmonize_category_color` reach Kotlin as `ThemeSnapshot` of the
  `Appearance` object of the `ffi` module; each row's category badge
  reaches it with its color from `ehviewer_domain::gallery_rules`.
  The Material 3 libraries are the original's: `org.jetbrains.compose.material3`
  1.9.0 in common code, resolved to Material 3 1.5.0-alpha19 on Android through
  the Compose BOM 2026.05.00.
- **Colors in the core.** The Material 3 values (colors, typography, shapes,
  motion, dynamic and wallpaper schemes, CAM16, HCT) are the Compose library's;
  the core holds the badge color of each category, which `gallery_rules` owns.
  The harmonized badge color depends on the theme's primary container, which
  exists in Compose only, so the chip computes it with materialkolor's `Hct`.
- **Screenshots.** Roborazzi 1.82.0 with Robolectric 4.18.1 native graphics
  (Android 16, a 411x891 dp window at xhdpi) records a baseline for the theme and
  every shared component under `client/android/src/test/screenshots`; the unit tests
  verify them with no tolerance. The comparison with the original's baselines is
  recorded in [ui-parity](../ui-parity.md).
- **Icons.** The core icon set is used; the extended icons the UI needs are
  drawn in `EhIcons`, because the extended set adds thousands of classes to the
  debug APK. `IconsTest` compares a part of them with the library's icons pixel
  for pixel.
- **Password field.** The sign-in screen's password field is Compose's
  `OutlinedSecureTextField` with the last typed character revealed, the control
  the original uses.
- **Host.** The host platform `Desktop` of `rust/apps/ehviewer` serves the tests.
- **Images.** The drawer's header image is a Compose Multiplatform resource of
  `client/shared` (`client/shared/src/commonMain/composeResources/drawable-{mdpi,hdpi,xhdpi,xxhdpi}`,
  the original's `sadpanda_low_poly.webp` files), drawn with `painterResource`
  from the generated `moe.tarsin.ehviewer.rust.ui.resources.Res`. Android
  resources behind an `expect/actual` would need an iOS asset catalog and a
  second declaration of the same image; a common resource builds on both
  targets from one set of files and keeps the drawer in common code. The
  library target sets `androidResources.enable`, so the files travel as the
  library's Android assets, which the Robolectric tests and the APK carry;
  `ehviewer.android-app` (`:android:verifyDebugApk`) accepts the generated `ui/resources` classes.
- **Thumbnails.** An image reaches Compose as decoded pixels. The Rust core
  fetches, caches on disk and decodes every thumbnail (the cache, a downloaded
  gallery's own file, the codecs and their limits are the core's);
  `Shell::images()` answers a request by the thumbnail's key through a listener
  with width, height and the address of the premultiplied RGBA, readable until
  the call returns, and the request has a ticket that cancels it. The UI builds
  its bitmap inside the call, so the main thread turns no pixels into an image. The shared `ThumbnailLoader` (`ui/image`) keeps the decoded
  images in an LRU memory cache whose size is the budget Rust reports (a quarter
  of the heap, 15% on a low-RAM device, the original's sizing), turns the
  pixels into an `ImageBitmap` per platform (`PixelImage`; on Android its
  upload to the GPU starts at once) and passes the platform's trim levels on. `ThumbnailImage` shows nothing while it loads,
  fades the image in over 300 ms unless the cache had it, shows the failure
  icon when the load failed, and cancels the request when its item leaves the
  composition. A card crops a picture to fill itself when the picture's width
  over its height lies between 0.5 and 0.8 and shows any other whole
  (`cardScale`), so a wide or a long picture keeps its sides. The covers of the
  lists, of the downloads and of the detail page and the previews of the detail
  page sit on cards of one shape (0.67); a card of the thumbnail grids takes
  the shape of its picture between 0.5 and 1.5 once it loads
  (`GalleryGridThumbnail`). A sprite preview shows its cell without the last
  column and row. The reader reuses the loader. The alternative, a file path in
  the disk cache that Compose decodes, would need a decoder per platform for the
  formats the core already decodes, would not reach a downloaded gallery's
  stored page or an archive, and would put the core's decoding limits out of
  its hands; the pixels are copied once, into the bitmap, and nothing crosses
  per frame.
- **Reader pages.** The loader of `ehviewer-reader` fetches the page (a
  gallery's site page, a downloaded file or an archive entry) and decodes it,
  shrinking it by the largest power of two that keeps both sides at or above
  the display's target box. The pixels of a still page go to the UI's
  `PageRenderer` on the decoder's thread as the decode ends: the UI copies
  them once into the bitmaps it draws, hardware bitmaps where the decoder says
  so, and Rust keeps none and tells the renderer when the image is neither
  cached nor shown. A tall page (a webtoon strip) becomes strips of at most
  4096 rows, so no texture exceeds the GPU's limit. The viewer draws such a
  page in the frame it finds it ready. The pixels of any other page, an
  animation or one the platform does not take, stay in Rust:
  `Reader::pin_image` pins the page's image in the page cache,
  `Reader::page_pixels` and `Reader::page_frame` lend its premultiplied
  pixels to a sink by their address, `Reader::image_released` gives the pin back when the viewer stops
  drawing that image and `Reader::page_released(index)` when the page leaves
  the viewer, which also ends the page's request, so the cache cannot free an
  image under the viewer and a page nobody draws goes back to waiting. The
  snapshot says which pages are ready, loading or failed and the size each
  page takes while its pixels are away: that of its last image, or of the
  nearest decoded page for a page never decoded. The viewer calls
  `page_visible` for a page that enters it and again when the page falls back
  to waiting; the loader decodes that page, decodes the pages around the shown
  one before the viewer asks, and preloads the bytes of its neighbours in the
  direction of reading. Zoom and pan are a transform of the viewer. The pixels
  cross the boundary once per page, never per frame. A path to the decoded
  file would not reach an archive entry or a page not yet on disk, and would
  leave the decoding limits and the page budget with the platform.
- **Gates.** Gradle builds and verifies the debug APK (`./gradlew assembleDebug`):
  `:android:verifyDebugApk` checks identity, SDK levels, permissions, exported components,
  native libraries (ABIs, exports, 16-KiB alignment), the DEX inventory (the
  application's reviewed classes and classes of hash-recorded artifacts of
  reviewed Maven groups), the manifest, resources and signature, and publishes
  `build/android/ehviewer-rust.apk`. Kotlin unit
  tests run with Robolectric and verify the screenshots. `./gradlew spotlessCheck` holds the Kotlin and
  Gradle sources of `client/shared`, `client/android` and `gradle/build-logic` to ktfmt's Google style.
  Kover measures the unit tests over `:shared` and `:android`;
  `./gradlew checkKotlinCoverage` requires 95% of the lines of every source
  file with code (Kover reports lines per file; a file of `expect` declarations
  or bodiless interfaces has no record), except the device-only code
  [testing](../testing.md#coverage) lists. The UI takes the session
  (the shell and the theme settings) as the `ShellSession` interface, so the
  tests drive it with a fake.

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
