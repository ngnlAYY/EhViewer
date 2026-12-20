# Roadmap

The target is a complete application: a Rust core under a Compose
Multiplatform UI ([ADR 0013](adr/0013-compose-multiplatform-ui.md)), Android
first, then iOS. The UI follows the original EhViewer Android application
closely in its look, interactions and usage, and looks good; the contract and
the source inventory are in [ui-parity.md](ui-parity.md). The original is the read-only
reference at commit `11c2e80c3` (`tools/parity/tools/original.py`).

## Current workspace

One workspace ([architecture](architecture.md)) holds:

- Rules and the site: `ehviewer-domain` (core rules and contracts),
  `ehviewer-screen-rules` (stateless screen decision rules and shell state
  machines), `ehviewer-net` (URL shapes, requests, HTML/JSON parsing, cookies, HTTP decisions), `ehviewer-http` (the
  transport), `ehviewer-engine` (site operations) and `ehviewer-data` (the data
  services around the engine, the daily check and its schedule).
- Galleries and files: `ehviewer-spider` (the page fetcher and read cache),
  `ehviewer-reader` (page loaders), `ehviewer-download` (the download manager
  and the service decisions), `ehviewer-archive`, `ehviewer-image` and
  `ehviewer-codec-limits` (archives, image algorithms, allocation limits).
- State: `ehviewer-database`, `ehviewer-storage` and `ehviewer-preferences`
  (Room schemas, SQLite access, DataStore files).
- Interface pieces: `ehviewer-signin` (sign-in reducer, layout and the
  `WebView` sign-in page's rules) and `ehviewer-text-input` (secure-text
  policy). The theme, typography and shapes are Compose Material 3 in `client/shared/`;
  the Rust core holds only the settings the theme reads and the category badge
  colors, through `ehviewer::ffi`.
- `ehviewer-screens`: the screen models, the stateful layer between the
  screen decisions of `ehviewer-domain` and the Compose UI: the back stack
  over the shell, each screen's work and its platform answers, independent of any
  UI toolkit.
- `ehviewer-effects`: the platform effects the screens request (copy, share,
  open a URL or a settings screen, pickers, permissions, authentication, the
  window and the language) as a typed port with its events, the rules the
  implementations share and a desktop implementation.
- `ehviewer-android`, the platform adapters: application directories and
  device facts, platform TLS trust, the `WebView` cookie store and the sign-in
  page's `WebView`, document
  storage and the download location through the Storage Access Framework, the
  foreground download service with its notifications, the daily check as
  `WorkManager` work with its notification, the platform image decoder, and the
  entry points (activity intents and app shortcuts), and the Android
  implementation of the platform effects.
- `rust/apps/ehviewer` composes them. At startup the application builds one set of
  services per process (the activity, the download service and the daily check
  worker share it), restores the session, refreshes the tag dictionary,
  prepares the download list, cleans its directories and schedules the daily
  check. Its `ffi` module is the UniFFI surface the Compose UI binds: the
  navigator's snapshot (the back stack with typed destinations, the drawer with
  its labels in the device's locale, the application root and whether the
  services started), the drawer, Back, URLs, intents, the saved stack and the
  locale as inputs, a change callback that names the entries that moved, and a
  handle for the screen of each entry.
- `client/shared/` is the Kotlin Multiplatform library (the navigation host with its
  drawer, every screen, the theme, the generated bindings) and `client/android/` the Android
  application: the manifest, resources, `MainActivity`, the download service,
  the daily check worker, the shortcuts activity and the `WebView` and effects
  result classes.
  The Gradle tasks of `gradle/build-logic` build the Rust library with Cargo and
  generate the bindings; `./gradlew :android:assembleDebug` builds the debug APK
  for the requested ABIs and `:android:verifyDebugApk` checks it.

Every adapter is tested on the host against fakes, temporary directories and
loopback servers. The debug build runs on one phone, where every screen, the
network, a download and the readers of a network gallery, a download and an
archive were checked; the device checks still open are listed per step in
[progress](progress.md).

## Next

The steps run in this order. Kotlin paths are under
`client/shared/src/commonMain/kotlin/moe/tarsin/ehviewer/rust/` unless they name
`client/android/`; original paths are under
`app/src/main/kotlin/com/hippo/ehviewer/` (or name their package) at `11c2e80c3` (`git show 11c2e80c3:<path>`). Each commit is one bounded
feature: it runs every gate of the README "Checks" twice (the coverage scripts
only from step 7 on), keeps or adds the small Rust or Robolectric test that
shows its fix, and adds its entry to [progress](progress.md). A screenshot
baseline changes only for an intended UI change, after the new image was looked
at next to the original's.

### 1. Reader details

One commit.

- Releasing the page slider leaves it detached from the pager and the bars
  shown: the release `pointerInput` moves from the root `Box` of
  `ui/reader/ReaderScreen.kt` to the `Box` around `PagerViewer` and
  `WebtoonViewer`, so only a touch on the viewer calls `touchReleased()`
  (`ehviewer-screens` `reader/navigate.rs` `touch_released`, `page_shown`).
  Original: `ui/reader/ReaderScreen.kt:309-312`,
  `ui/reader/SliderPagerDoubleSync.kt:29-34,61-80`.
- The status bar icons follow the reader's background in every state:
  `StatusBarIcons(background == Color.White)` runs in `ReaderScreen` before
  the `when` over the body; `ReadingContent` keeps its override while the bars
  show. Original: `ui/reader/ReaderScreen.kt:122-130`.
- A locked archive shows the wavy spinner of `ReaderBody.Opening` behind the
  password dialog instead of an empty page. Original:
  `ui/reader/ReaderScreen.kt:132-157`.
- The page indicator (`ui/reader/ReaderOverlays.kt`, stroke and fill layers)
  and the brightness and color filter values (`ui/reader/ReaderSettings.kt`)
  roll their digits with `ui/component/RollingNumber.kt`. Original:
  `eu/kanade/tachiyomi/ui/reader/PageIndicatorText.kt:38-53`,
  `ui/reader/ColorFilterSetting.kt:40-85`.
- The page sheet slides down before its action runs: `act` in
  `ui/reader/ReaderSheets.kt` awaits `state.hide()` first, or
  `reader/actions.rs` keeps `Dialog::Page` until `dismiss_dialog`. Original:
  `ui/reader/ReaderScreen.kt:263-283`,
  `eu/kanade/tachiyomi/ui/reader/ReaderPageSheet.kt:48`.
- The webtoon zooms about the touch point on both axes:
  `translationY = zoom.offset.y` in the `graphicsLayer` of
  `ui/reader/Viewers.kt`, clamped to the list's height. Original:
  `ui/reader/WebtoonViewer.kt:56-83`.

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
  The last full pass had 533 Rust sources and 43 Kotlin files at 95% or more;
  the Kotlin UI has 111 files since.
- Rust: tests per crate until every production source reaches 95% of its
  lines and functions.
- Kotlin: Robolectric tests over the fake sessions until every file reaches
  95% of its lines; only the exemptions the script lists stay exempt.
- Screenshots of the screens the original has baselines for and this
  application lacks or has fewer of: `favorites` (20 in the original),
  `history` (8), `common_operations` (7), `security` (3), the rest of
  `gallery_list` (32 against 16) and `avatar` (9 against 6). Each is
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
| Device checks | The checks no host test reaches: the Storage Access Framework location, the daily check, the `WebView` sign-in and its cookies (they need credentials), the updater's install, and the device checks listed per step in [progress](progress.md) | none | A device run with fresh permission, only when the owner asks for one |
| Cutover | Production identity, signing, upgrade from the original's data | none | The owner's explicit permission |
| iOS | The Kotlin/Native build on macOS (the static libraries `UniffiBindingsPlugin` builds for `aarch64-apple-ios` and `aarch64-apple-ios-sim`, and the `ehviewer` cinterop), an Xcode host application, and the iOS platform adapter for the services: directories, TLS trust, the cookie store and the sign-in `WKWebView`, document pickers, background downloads, notifications, the daily check; the `iosMain` actuals that show nothing yet (`WebViewArea`) | none | An iOS build of the shared UI; offline adapter tests; device runs with fresh permission |

### N2 status

| Item | State |
| --- | --- |
| Files and SAF | Done: `ehviewer-android::{documents, saf, location, records}` |
| HTTP transport | Done: `ehviewer-http` with the platform TLS trust |
| Cookies | Done: the `WebView` cookie store behind the cookie jar |
| Notifications | Done: the download service's notifications and the daily check's notice |
| Background work | Done: the foreground download service and the daily check job |
| Platform effects | Done: `ehviewer-effects` and `ehviewer-android::effects`; `Services::effects` and `Services::take_events` hand them to the screens |
| WebView sign-in page | Done: the page's rules (`ehviewer-signin::web_page`) and the activity's `WebView` over the native surface (`ehviewer-android::webview`); the Compose WebView sign-in screen gives it its window area |
| Device runs | Partly run on one phone: the services' start, the platform TLS trust with the verifier's CRL hosts, the tag translation download, the dynamic shortcuts' registration, the HTTP transport behind the lists, the detail and the reader, the download service with a finished download in the application's own directory, and the archive view intent ([progress](progress.md)). Open: the Storage Access Framework location, the daily check, the `WebView` sign-in and its cookies (they need credentials), the updater's install; a run needs fresh permission |
| Screen wiring | Done: the notification permission request and the navigation after a sign-in (the application root), every queued entry the navigator takes (the activity intents for site links, archives, shared text and the download notification, the daily check's link, the app shortcuts, which open no screen and start their download command as soon as the services run), each opening its screen with its arguments, the settings screens' `Services::request_news`, `Services::set_gallery_site` and `Services::set_save_crash_log` calls, through `Configuration` |

### Screen models status

`ehviewer-screens` holds the screen models. A slice ends by registering its
screen in the navigator's factory.

| Slice | State |
| --- | --- |
| Navigation core: back stack over the shell, work scopes, platform answers by ticket, saved stack, URL opening | Done |
| Sign-in and session controller | Done |
| Gallery list: loading, paging, query moves, pull, page and date dialogs, title, toplist sheet, saved query | Done |
| Gallery list: search bar, search filter, quick searches, image search | Done |
| Gallery detail: load and cache, toolbar, tag votes, archive export, read-from offer, body buttons and chips, uploader filter, rating, favorite changes, previews with paging, concurrency and aggressive preload; progress screen | Done |
| Gallery detail: comments screen (load, show all, votes, post and edit, the preview on the body), the favorite toggle, removing a download, the page of a link, deleting the document of a failed export | Done |
| Gallery detail: torrent list (magnet link), archive list with funds and the archive request | Done |
| Reader: opening a gallery or an archive, the password dialog, page states, slider and viewer sync, tap zones and keys, settings with their window effects, page actions, the reading progress on leaving | Done |
| Downloads: list and cards, filter and sort, selection, queue commands, removal and move, groups and labels, default label, search suggestions, restoring list | Done: the label drag reorders through `DownloadsModel::move_label`, and the default group's name a label is checked against is the catalog text `default_download_label_name` in the shell's locale, which `ffi` hands to `set_reserved_label` |
| Favorites: category sheet, local and cloud paging, search, action buttons, selection, download, delete and move batches with their dialogs, saved query | Done |
| History: paged list and its prefetch, keyword search with the search bar, clearing after a confirmation, swipe to delete, detail on tap, saved keyword | Done |
| Gallery action sheet of a long press (gallery list and history): read, download with the notification permission and label choice, favorite with slot and note, remove and move the download | Done: read opens the reader at once on the gallery the row holds |
| Settings: the hub, the EH, privacy, advanced, download and about pages as typed rows over the stored settings, the application lock, and their host services (log dump, database export and import, backup before an update, package install, download location changes) | Done: the package install continues on its own when the screen that allows installs closes |
| Settings rest: the filter page (grouped list, add dialog, flips, confirmed deletion), my tags and user config in the `WebView` (the user config page's apply control and cookie flush on leaving), the licenses page over the application's own dependency list (`cargo xtask licenses`); the EH and about rows navigate to them | Done |
| Application root: the sign-in gate and the navigation after a sign-in, the drawer's registrations, the notification permission request, the URL prompt, Back over the drawer, the screen and the stack, the drawer's header image and the screen titles from the catalog | Done: the shell's snackbars and toasts through the root host, the screens' tips, the startup checks (download location, app links, update with its install), the clipboard offer and the metered-network warning, with the settings they follow (`Effects::app_links_unverified`, `Configuration::download_location_valid`), the shared image's hash (`Effect::HashImage` through `Searches::image_hash`, then the image search's gallery list) |

### Compose screens status

| Screen | State |
| --- | --- |
| Sign-in | Done: compact, medium and expanded layouts, the error and visibility icons, the failure dialog and the spinner over `SignInScreen` of `ffi`; baselines pixel-identical to the original's |
| WebView sign-in | Done: the window area for the activity's `WebView`, whose page events and cookies Rust's page rules decide; the iOS host shows nothing yet |
| My tags and user config | Done: the bar with the back arrow, the title and the apply action over the window area for the activity's `WebView` (`SitePageScreen` of `ffi`), the apply tip as a snackbar; no original baselines exist for these pages |
| Gallery list (home, subscriptions, What's hot, toplists, links): list and thumbnail modes, pull to refresh, paging, the page and date dialogs, the toplist sheet, the long-press action sheet with the favourite circle and the label, move and removal dialogs, the go-to-page dialog, system Back folding the action buttons with the predictive gesture, the thumbnail loader of `ui/image` | Done |
| Settings: the hub, EH, privacy, advanced, download and about pages, the filter page and the licenses page (`client/shared/.../ui/settings`, with the preference widgets and the dialogs) | Done, pixel-identical to the original's settings baselines |
| Downloads: the cards and the grid of covers with the running downloads' progress, selection with the action button's select all, start, stop, remove and move, the sort, state, grouping, removal, move and default label dialogs, the side sheet of labels (add, rename, swipe to delete, drag to reorder, the default label, the grouping) over `DownloadsScreen` of `ffi` and `ui/screen/Downloads*`; the original has no baseline of this screen | Done |
| Favorites: the local favorites and the cloud categories in list and thumbnail modes, the category side sheet with the counts, the search bar with the avatar, paging, the date jump, the action buttons, the selection with its select-all, download, delete and move actions and the delete and move dialogs (`FavoritesScreen` of `ffi`, `client/shared/.../ui/screen/FavoritesScreen`) | Done |
| Search bar, search filter, quick searches, image search and the avatar with the image limits: `component/SearchBarScreen` (shared by the lists; its offset follows the list's scroll), the suggestions and history, the quick search side sheet, the filter chips, `ImageSearchScreen` and `AccountButton` | Done |
| Gallery detail, comments and page-link progress: the detail with toolbar, info card, actions, rating, tags with votes, previews with paging, favorite slots, archives and torrents, the read-from offer; the comments with composer, votes and edit; the progress screen | Done; the progress baselines are pixel-identical to the original's, the others compared by eye ([ui-parity.md](ui-parity.md)) |
| Reader (gallery and archive): pager and webtoon/continuous viewers with zoom, pan and tap zones, the bars and slider, the settings and page sheets, the password dialog, the system bar and window effects, still pages as pixels the platform's `PageRenderer` keeps and the others as decoded pixels from `Reader::page_pixels` | Done |
| Application root surfaces: the snackbar host over every screen with the floating buttons' padding, the download location, app links and new version dialogs, the toast, the assistant's page (`ProvideAssistContent`) and the lifecycle that drives the clipboard check (`client/shared/.../ui/RootSurfaces.kt`, `RootPlatform.kt`) | Done; the gallery detail provides its gallery's web page; the screens' notices and the read-from offer go through the root host (`LocalTip`, `LocalSnackbarOffer`) |
| History (`ui/screen/HistoryScreen` over `HistoryScreen` of `ffi`): the shared search bar with the clear all button, the visited galleries as the list's cards (with the reading progress in the page count), swipe to delete, the clearing question, the empty state, a tap opening the detail and a long press the gallery action sheet; the list margin follows the window's width | Done |

## Rules

- One finished, bounded feature per commit.
- Every gate runs twice before a commit ([testing](testing.md)).
- Failed attempts and unrun gates are recorded in [progress](progress.md).
- Credentials never cross into Rust logs.
- Tests make no network requests.
- Every device run needs fresh permission.
- No cutover, live-data access, network credentials or APK installation or
  publication without the owner's explicit permission.
