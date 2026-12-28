# Roadmap

The target is a complete application: a Rust core under a Compose
Multiplatform UI ([ADR 0013](adr/0013-compose-multiplatform-ui.md)), Android
first, then iOS. The UI follows the original EhViewer Android application
closely in its look, interactions and usage, and looks good; the contract and
the source inventory are in [ui-parity.md](ui-parity.md). The original is the read-only
reference at commit `11c2e80c3` (`tools/parity/tools/original.py`).

## Next

The steps run in this order. Kotlin paths are under
`client/shared/src/commonMain/kotlin/moe/tarsin/ehviewer/rust/` unless they name
`client/android/`; original paths are under
`app/src/main/kotlin/com/hippo/ehviewer/` (or name their package) at `11c2e80c3` (`git show 11c2e80c3:<path>`). Each commit is one bounded
feature: it runs every gate of the README "Checks", the unit tests twice (the
coverage scripts only from step 7 on), and keeps or adds the small Rust or
Robolectric test that shows its fix. A screenshot baseline changes only for an
intended UI change, after the new image was looked at next to the original's.

### 1. Reader details

One commit.

- A locked archive shows the wavy spinner of `ReaderBody.Opening` behind the
  password dialog instead of an empty page. Original:
  `ui/reader/ReaderScreen.kt:132-157`.
- The page indicator (`ui/reader/ReaderOverlays.kt`, stroke and fill layers)
  and the brightness and color filter values (`ui/reader/ReaderSettings.kt`)
  roll their digits with `ui/component/RollingNumber.kt`. Original:
  `eu/kanade/tachiyomi/ui/reader/PageIndicatorText.kt:38-53`,
  `ui/reader/ColorFilterSetting.kt:40-85`.
### 2. Reader zoom motion

One commit. `ui/reader/ZoomState.kt` animates a double-tap zoom and the reset
(`Animatable` scale and offset), flings a pan with a decay from the release
velocity and zooms with a double tap followed by a drag. The specs (durations,
easing, zoom steps, overzoom) are read from the sources jar of
`me.saket.telephoto:zoomable:0.19.0`, the original's library. Original:
`ui/reader/PagerViewer.kt:240-245`, `ui/reader/WebtoonViewer.kt:58-83`,
`ui/reader/DoubleTapZoom.kt:11-31`. `ZoomStateTest` covers the motion with the
test clock.

### 3. Downloads grid tap

One commit. A tap on a cover of the grid opens the reader with a history
record whatever the selection: `DownloadsModel::tap_grid(gid)` calls
`open_reader(gid, true)`, `ffi` exposes it and the grid of
`ui/screen/DownloadsScreen.kt` calls it; `toggle_grid` clears the selection
and the action menu. Original: `ui/screen/DownloadsScreen.kt:667-676`.

### 4. Licenses

One commit.

- Each library row shows its authors as a `bodyMedium` line between the
  title row and the license badges: `Library` in
  `rust/crates/ehviewer-screens/src/env/libraries.rs` gains `authors`,
  `tools/xtask/src/licenses.rs` writes an authors column from
  `cargo metadata` into `rust/apps/ehviewer/licenses.tsv`, and
  `ui/settings/LicensesScreen.kt` draws it.
- The page also lists the Kotlin and Android libraries the APK ships, as the
  original's AboutLibraries list of its Gradle dependencies did: a
  `gradle/build-logic` task writes the runtime classpath of `android` (name,
  version, license, web page, developers from each POM) to a committed
  `rust/apps/ehviewer/licenses-android.tsv` and checks it like
  `cargo xtask licenses --check`; `libraries.rs` reads both lists. Original:
  `ui/settings/LicenseScreen.kt:34-47`, the `aboutLibraries` block of
  `app/build.gradle.kts`.

### 5. Splash screen and startup

One commit. The system splash stays on screen while the services start, as the
original's: `androidx.core:core-splashscreen` (the original's 1.2.0),
`installSplashScreen().setKeepOnScreenCondition` in
`client/android/.../MainActivity.kt` fed by the shell's phase, and a
`Theme.EhViewer.Splash` (parent `Theme.SplashScreen`, the launcher
foreground as the animated icon, `postSplashScreenTheme` the current theme)
on the activity in `AndroidManifest.xml`. `ui/EhNavHost.kt` composes the
`Scaffold` only once the phase is ready; a failed start shows a full-screen
`ErrorTip` with the failure text. Original: `ui/MainActivity.kt:211-223`,
`res/values/styles.xml` `AppTheme.Splash`. `EhNavHostTest` follows the
starting and failed phases.

### 6. Third parity audit

A workflow of at most eight agents compares every screen with the original
once more: settings (hub, EH, privacy, advanced, download, about, filter, my
tags, user config, licenses), sign-in and the `WebView` sign-in, history, the
search bar with the filter, quick searches, image search and the avatar, the
comments and the progress screen, the application root (drawer, snackbars,
toasts, startup dialogs, the application lock), favorites and downloads, and,
after steps 1 to 5, the lists, the detail and the reader. Each area agent
reads both sides and lists differences in look, interaction and usage; a
verification agent keeps only those it confirms in both sources and that
[ui-parity.md](ui-parity.md) does not record as accepted. The confirmed list
is saved under `build/` and fixed in one commit per area. The step ends with
an audit that confirms nothing above low impact.

### 7. Tests and coverage

The tests catch up with the rewrite.

- Run `cargo xtask coverage --run` and
  `./gradlew checkKotlinCoverage` and list every file below 95%.
- Rust: tests per crate until every production source reaches 95% of its
  lines and functions.
- Kotlin: Robolectric tests over the fake sessions until every file reaches
  95% of its lines; only the exemptions the script lists stay exempt.
- Screenshots of the screens the original has baselines for and this
  application lacks or has fewer of: `favorites` (20 in the original),
  `history` (8), `common_operations` (7), `security` (3), the rest of
  `gallery_list` (32 against 17) and `avatar` (9 against 6). Each is
  compared with the original's baseline of the same name, pixel-identical
  where the original-baseline tests can hold it and by eye otherwise, and
  recorded in [ui-parity.md](ui-parity.md).
- From then on the coverage scripts run with every commit and the line in
  [testing](testing.md) about new screens landing before their tests goes.

### 8. CI

The owner pushes the branch (an outward action that needs the owner). CI then
runs what the local checks leave out: Android Clippy and the APK for
`x86_64-linux-android` and `armv7-linux-androideabi`, and the coverage
gate. Failures there are fixed like any other gate's.

### Waiting on the owner

| Step | Delivers | Original reference | Completion evidence |
| --- | --- | --- | --- |
| Device checks | The checks of the list below, which no host test reaches | none | A device run with fresh permission, only when the owner asks for one |
| Cutover | Production identity, signing, upgrade from the original's data | none | The owner's explicit permission |
| iOS | The Kotlin/Native build on macOS (the static libraries `UniffiBindingsPlugin` builds for `aarch64-apple-ios` and `aarch64-apple-ios-sim`, and the `ehviewer` cinterop), an Xcode host application, and the iOS platform adapter for the services: directories, TLS trust, the cookie store and the sign-in `WKWebView`, document pickers, background downloads, notifications, the daily check; the `iosMain` actuals that show nothing yet (`WebViewArea`) | none | An iOS build of the shared UI; offline adapter tests; device runs with fresh permission |

Open device checks:

- Release APK: every path that reaches Java by name after shrinking (sign-in
  `WebView`, download service and notifications, daily check, platform
  effects, image decoder, TLS verifier).
- Start: the environment read over JNI, whose failure ends the start: the
  version of the `WebView` package, which the User-Agent carries as its Chrome
  version, and the locale list.
- Sign-in with credentials: password and `WebView` sign-in, the desktop-site
  switch, cookie persistence and removal, sign-out, the site change, favorite
  changes and batches, cloud favorite paging, my tags and user config.
- TLS and transport: a public chain accepted; with a user-installed CA and an
  intercepting server, refused; a revoked or untrusted chain rejected. In the
  release APK:
  - Preferably API 34 or later, without a user CA: the list,
    thumbnails, reader pages from several Hentai@Home hosts, an original
    download, sign-in and the update check work; the `EhViewerRust` log has one
    `TLS: N system roots, 0 unreadable` line with `N` over 100 and no `refused`
    line. Note any delay of the first load.
  - The same device with a test CA installed as a user CA and an intercepting
    system proxy: the connections fail, the screens say that the server's
    certificate was refused, a failed password sign-in shows no `WebView`
    hint, and the log says `no system root vouches for the chain`; with the
    proxy removed and the CA still installed they work. As the control, the
    proxy setup is first shown to be trusted by a client that accepts user
    roots.
- Storage Access Framework: tree grant across restart, reboot and revocation,
  file operations on two providers, large and many-page writes, document export
  and import.
- Downloads and background work: the foreground service and its notifications
  (and the API 35 data-sync timeout), no wake lock, the daily check's schedule
  and notice with the process killed.
- Entry points and effects: launchers, app links, archive and share intents,
  shortcuts, choosers, custom tab, clipboard, pickers, permission prompts,
  settings screens, application lock, language change, package install and
  update.
- Reader: scrolling and first frame, zoom, keys and slider, orientation,
  brightness, system bars, color filter, share, copy and save, leaving while a
  page decodes.
- UI and input: IME, selection, autofill, the password reveal timing, TalkBack,
  font scaling, RTL, predictive Back, low memory, dynamic and wallpaper color,
  the screenshot comparison.
- Platforms: Android 8 to 14 (image formats, notification and settings screens
  that depend on the API level), x86_64 and armeabi-v7a.

## Rules

- One finished, bounded feature per commit.
- Credentials never cross into Rust logs.
- Every device run needs fresh permission.
- No cutover, live-data access, network credentials or APK installation or
  publication without the owner's explicit permission.
