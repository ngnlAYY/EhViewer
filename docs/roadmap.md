# Rust application roadmap

Scope confirmed 2026-10-07: **including UI** ([ADR 0008](adr/0008-full-rust-application.md)).
Since 2026-12-14 the repository is the Rust application
([ADR 0012](adr/0012-rust-application-repository.md)): the original Kotlin
application was removed from this branch, and its sources, resources and
screenshot baselines are read from `ORIGINAL_COMMIT` (`parity/tools/original.py`).
The shipped application stays the original one until an explicit cutover. UI,
interaction and feedback must match the original, not a redesign. The hard
[fidelity contract and source inventory](ui-parity.md) governs every screen.

## Current state (2026-12-14)

- One workspace holds the core (`ehviewer-domain`, `ehviewer-net`, `ehviewer-archive`,
  `ehviewer-image`, `ehviewer-codec-limits`), the persistence and settings owners
  (`ehviewer-database`, `ehviewer-storage`, `ehviewer-preferences`), the SignIn
  reducer and layout, the secure-text policy, and the egui/`GameActivity`
  renderer (`apps/ehviewer`, `ehviewer-ui`, `ehviewer-android`,
  `ehviewer-text-input`, `android/`, `vendor/winit`), the interim renderer.
- What C1–C5 moved into Rust stays with its owner: Room's databases are
  opened, migrated, read and written by `ehviewer-storage`; DataStore files by
  `ehviewer-preferences`; `ehviewer-net` parses pages, plans requests and makes the
  cookie and HTTP decisions; `ehviewer_domain::screen` holds the decisions of 25
  original screens, each with a wire table of the original requests.
- No application runs these owners yet: the bootstrap APK shows a diagnostic
  page. The next slices build the application around them.

## Rust application slices (ADR 0012)

| Slice | Delivers | Original reference (`ORIGINAL_COMMIT`) | Completion evidence |
| --- | --- | --- | --- |
| N0 | The repository is the Rust workspace; the original application is removed; lanes read `ORIGINAL_COMMIT` | — | Every gate at the root (done 2026-12-14) |
| N1 | Application shell: navigation, theme (Material 3 color, type and shape), the components the first screens need, insets, back handling | `ui/MainActivity.kt`, `ui/Theme.kt`, `core/ui` | Pixel comparison with the Roborazzi baselines of the original, interaction tests |
| N2 | Platform adapters: files (SAF), the network transport (chosen at this slice), cookies and `WebView` sign-in, notifications, background work | `EhEngine.kt`, `EhCookieStore`, `DownloadService` | Offline contracts; device runs with fresh permission |
| N3+ | Screens, one per slice, in the order C5 recorded them: sign-in, lists, gallery detail, reader, downloads, favorites, history, settings | Each screen's composables and baselines | Unchanged screenshots and interactions against the original baselines; owners at 95% |
| Cutover | Production identity, signing, upgrade from the original application's data | — | Explicit permission ([ADR 0008](adr/0008-full-rust-application.md)) |

## In-app migration state on 2026-12-13 (historical)

The rest of this document records the in-app migration (ADR 0009, C1–C5) as it
stood before ADR 0012; paths name the original application at
`ORIGINAL_COMMIT`.

- The `native/` workspace held the UI-independent owners (`ehviewer-database`,
  `ehviewer-storage`, `ehviewer-preferences`, the SignIn reducer and the
  secure-text policy) and the frozen egui/`GameActivity` reference spike
  (`apps/ehviewer`, `ehviewer-ui`, `ehviewer-android`, the text-input IME
  transport, `android`, `vendor/winit`). The spike keeps compiling and its
  gates keep running; it receives no new screens.
- `ehviewer-storage` opens, migrates, reads and writes Room's databases. The
  application uses it for `search_database.db` and `eh.db` (C2 slices 1 and 2,
  through `eh_ffi`; workspaces per
  [ADR 0010](adr/0010-workspace-convergence.md)); Room opens neither file.
- `ehviewer-preferences` reads, edits and writes DataStore files byte for byte
  as DataStore 1.2.1 does (C3 slice 1). `Settings` and the `Remembered` store
  use it through `eh_ffi`; Kotlin keeps `DataStoreImpl`'s locks, state and
  data flow and the `SharedPreferences` side of the migration (C3 slice 2).
  The app's only backup, `eh.db` export and import, round-trips through
  `ehviewer-storage` (C3 slice 3); no backup holds settings.
- The application's Rust core (`app/src/main/rust`, `eh_ffi` V1 JNI/CBOR) owns
  the portable policies migrated under ADR 0007.
- `ehviewer_net::cookie` parses and renders cookies as Ktor 3.5.0 does (C4 slice 1,
  checked against the pinned jars). Its `store` module makes the app's cookie
  decisions; Kotlin's `EhCookies` plugin and `EhCookieStore` only run the
  `CookieManager` calls (C4 slice 2).
- `ehviewer_net::http_defaults` plans the client's request headers (`Accept`,
  `Accept-Language`, `User-Agent`), `WebView`'s `User-Agent` and the
  timeouts; `EhRequestDefaults` applies them (C4 slice 3).
- `ehviewer_net::exchange` plans every request `EhEngine` sent outside the gallery
  API, including sign-in with Kotlin-filled credentials; `exchangeRequest`
  executes the plans (C4 slice 4).
- `ehviewer_net::engine_decision` makes `EhEngine`'s remaining decisions: the
  login bounce, the original image's `Location`, the torrent key's prefix,
  the archive list's funds, favorites categories and their pacing (C4
  slice 5).
- `ehviewer_domain::session::sign_in` plans the requests after a sign-in and makes
  its decisions: the committed name and site, a `WebView` sign-in page's
  completion, and the avatar's profile refresh (C4 slice 6). The sign-in
  form's checks moved with the screen's state in C5 slice 1.
- `ehviewer_domain::session` classifies failed responses from raw facts (host,
  `cf-mitigated`, status), and Kotlin no longer re-derives its decisions or
  the lifecycle plans (C4 slice 7).
- `ehviewer_domain::screen::sign_in` runs the sign-in screen's state through the
  original reducer, `ehviewer-signin::state` (C5 slice 1). This is the
  pattern for C5 screens: each answer is opaque state bytes, a view and
  ordered effects. Compose keeps the bytes with `rememberSaveable` and sends
  them back with the next action; a recreated screen sends `restore`, so Rust
  decides what survives. Kotlin renders the view and runs only the effects
  that need Android, reporting how each ended. Field text stays in Compose
  (presentation-local, ADR 0009); only facts such as "empty" cross. Tests
  supply Rust's answers from a wire table through a `CompositionLocal`.
- `ehviewer_domain::screen::progress` runs the progress screen (C5 slice 2): the
  link checks, the token request, its failure text and the click that asks
  again. A screen whose original work started in a `LaunchedEffect` sends
  `launched` from one, so Rust decides what that effect did.
- `ehviewer_domain::screen::image_search` runs the image search screen (C5 slice
  3): the picked image, which survives recreation, and the search button's
  choice between the snackbar and a search with the image.
- `ehviewer_domain::screen::security` runs the app lock (C5 slice 4): when it
  closes, one authentication at a time and its result. Its state lives in
  `remember`, as the original's did, and Android sends its monotonic time
  with each action that needs it.
- `ehviewer_domain::screen::web_view_sign_in` runs the `WebView` sign-in screen
  (C5 slice 5): the attempt, what each finished page means for the cookie
  store's facts, and how the completion ends. The page decision left
  `signInFlow` for it.
- `ehviewer_domain::screen::filter` runs the filter screen (C5 slice 6): the
  loaded filters by mode, the add dialog's errors and the add in flight, and
  the order of the store's steps when adding, switching and deleting.
  Android keeps the store (`EhFilter`) and shows the dialogs; the help
  dialog, which keeps nothing, stays in Compose.
- `ehviewer_domain::screen::history` runs the history screen (C5 slice 7): the
  applied keyword, which survives recreation, the list it pages and its empty
  hint, and the clear and swipe-delete steps. Android keeps the list, the
  dialog and `EhDB`. The list's pager, which outlives a recreated screen, now
  reads the current keyword; the original's kept the first one.
- `ehviewer_domain::screen::search_bar` runs the search bar the list screens embed
  (C5 slice 8): the merged suggestions and the text they belong to, a tapped
  tag's completion, and the search, record and delete steps. Android keeps
  the field, the stores and the embedding screen's suggestion objects.
- `ehviewer_domain::screen::privacy` and `ehviewer_domain::screen::eh_settings` run the
  privacy and EH settings screens (C5 slice 9): the clear-history steps, the
  sign-out dialog's choice, the default favourites summary and picker, and the
  news time picker. Both keep nothing between taps; Android keeps the
  cookies, which cross only as whether the ExHentai one is set.
- `ehviewer_domain::screen::about` runs the about screen's update steps and the
  new version dialog the startup check shares (C5 slice 10): the forced
  check, the offer, the optional backup, the download and install, and the
  failure snackbar. Android keeps the updater, the database export and the
  installer.
- `ehviewer_domain::screen::advanced` runs the advanced screen's steps (C5 slice
  11): the log dump, the database export and import once a document is
  picked, and the favourites backup's pages, count and messages. Android
  keeps the pickers, the files, `EhDB`, the site requests and the delay.
- `ehviewer_domain::screen::download` runs the download location's steps (C5
  slice 12): removing an empty default directory, the not-empty warning and
  its reset, the picker, the app directory fallback before Android 10, and
  the unavailable snackbar. Android keeps the files, the document
  permissions and the picker.
- `ehviewer_domain::screen::image_limits` runs the account button's steps (C5
  slice 13): the refresh that drops only a failure, the dialog, the reset,
  and the guest's sign-in, and reads loaded limits into what the dialog
  renders. Android keeps the shared flows, the site requests and the session.
- `ehviewer_domain::screen::reader` runs the reader's own steps (C5 slice 14):
  the navigation overlay for a new user or on every start, and an archive
  password's blank and wrong rejections and dismissal. Only whether the
  password is blank and whether the archive accepted it reach Rust; Android
  keeps the archive, the dialog and the settings.
- `ehviewer_domain::screen::page_actions` runs a reader page's actions (C5 slice
  15): share, copy, save to the pictures directory and save to a picked
  document, step by step, with each failure's message. Only flags reach
  Rust; Android keeps the image, the media store, the chooser, the clipboard
  and the picker.
- `ehviewer_domain::screen::quick_searches` runs the gallery list's quick search
  sheet (C5 slice 16): add with its image search, duplicate and name
  checks, swipe delete with its confirmation, open from a tap and save a
  dragged order. Only the list mode and flags reach Rust; Android keeps the
  quick searches, the dialogs, the database and the list.
- `ehviewer_domain::screen::gallery_list` runs the gallery list's query (C5
  slice 17): the search field and title for a query, a picked toplist, a
  search, the action buttons, shuffle, refresh, a pulled list, go to with
  its page checks or date, and last page. Only the list mode, flags, the
  toplist keyword and pages reach Rust; Android keeps the query, the search
  field, the dialogs and the list.
- `ehviewer_domain::screen::list_paging` pages a gallery list (C5 slice 18): a
  toplist by number, any other list by the site's links before or after a
  key. Only the kind of load and two flags reach Rust; Android keeps the
  key, the query, the paging library and the galleries.
- `ehviewer_domain::screen::favorites` runs the favourites' query (C5 slice 19):
  the heading for a category and keyword, the category sheet's rows, a
  picked category, a search, the search bar, the action buttons, shuffle,
  go to, refresh, a pulled list and last page. Only the category and flags
  reach Rust; Android keeps the names, counts, query, favourites and list.
  Since slice 20 it also runs the selection's buttons, download, delete and
  move; `ehviewer_domain::favorite_batch` still plans each batch. Since slice 21
  it also decides how a category pages, which local favourites load and
  what a loaded cloud page does; cloud loads move through `list_paging`.
- `ehviewer_domain::screen::list_selection` selects a list's items (C5 slice 20):
  a tap, a long press, select all, the main action button and how a list
  shows while selecting. Only three flags reach Rust; Android keeps the
  items and the selection.
- `ehviewer_domain::screen::list_pull` runs the shared gallery list's pull (C5
  slice 21): when a pull is offered, and whether a pull reloads the list or
  loads again what failed. Only two flags reach Rust; Android keeps the
  load states and the list.
- `ehviewer_domain::screen::gallery_comments` runs the gallery comments (C5
  slice 22): the reply button and the room below the comments, replying,
  editing and posting with their messages, a comment's actions (copy, block
  with its filter, edit, vote then reload, vote details), the more button,
  the pull, an author's uploads and where a tapped link goes. Only flags
  reach Rust; Android keeps the comments, the draft, the gallery, the
  dialogs and the site's requests. `ehviewer_domain::gallery_actions` still lists
  a comment's actions, finds an anchor and words a vote's result.
- `ehviewer_domain::screen::common_operations` runs the gallery actions every list
  shares (C5 slice 23): the long-press menu and the step each action starts,
  a download (notification permission, resuming listed galleries, the
  default label or the label dialog and remembering it), a favourite change
  (the chooser, the note it loads, what it says), a removal (its box and
  the files) and a move. Only flags reach Rust; Android keeps the galleries,
  labels, settings, dialogs and the site's requests. `ehviewer_domain::entry_actions`
  still sorts the galleries and decides the label and the favourite slot.
- `ehviewer_domain::screen::gallery_detail` runs the gallery detail screen's load and
  toolbar (C5 slice 24): the load (the cache first, else a fetch, then the
  history; a failed load records the listed gallery and shows the error),
  the retry, the previews' preload, share, add tag (sign in first, the tags
  dialog, the vote), refresh, clearing the image cache, "open with other
  app", the export (download first, the document, the archive) and the offer
  a link to a page makes to read from it. Only flags reach Rust; Android
  keeps the gallery, the cache, the history, the dialogs, the download and
  the site's requests. The detail body (rating, archive and torrents,
  favourites, tag actions, previews) moves in the next slices.

### Remaining C5 screens (inventory, 2026-12-13)

Most single decisions already run in Rust; what is left is mostly the order
of steps each screen runs. Each screen gets baselines first, then its state.

- Nothing to move (render-only or preference bindings, which C3 already
  backs): `SettingsScreen`, `LicenseScreen`, `MyTagsScreen`, the
  `main/` list, card, tag, preview, comment and torrent views,
  `SearchFilter`, the reader setting sheets and viewers, `MainNav`,
  `GalleryHolder` and the dialog host. Each gets this note in its slice of
  the docs, not a reducer. `UConfigScreen` only applies the page's form and
  shows a tip; it moves with the settings group below.
- Small flows, one screen per slice, in this order: `FilterScreen` (moved
  in slice 6: add with its empty and duplicate errors, toggle, delete; the
  same "add a filter" step runs from comments and gallery detail, which move
  with those screens), `HistoryScreen`
  (moved in slice 7: keyword, clear all, swipe delete), `SearchBarScreen` (moved in slice 8:
  suggestions, apply, delete a keyword), `PrivacyScreen` and `EhScreen` (moved in slice 9: clear
  search history; sign out with its identity-cookie dialog; favourite slot and
  news time pickers), `AboutScreen` with the update flow `MainActivity` shares
  (moved in slice 10: check, offer, backup, download and install; the startup
  check moves with `MainActivity`),
  `AdvancedScreen` (moved in slice 11: database export and import,
  logcat, the favourites backup loop), `DownloadScreen` (moved in slice 12: the download location chooser),
  `AvatarIcon` (moved in slice 13: the image limits and the guest sign-in), `ReaderScreen` (moved in slice 14: archive
  password, first-run overlay; the gallery source was already Rust's) and `PageActions`
  (moved in slice 15: share, copy, save, save to a document).
- Large screens, split: `GalleryListScreen` (quick searches moved in
  slice 16, the list query in slice 17 and paging in slice 18),
  `FavoritesScreen` (query moved in slice 19, selection and batch in slice
  20, paging and the shared list's pull in slice 21), `GalleryCommentsScreen`
  (moved in slice 22),
  `CommonOperations` (moved in slice 23), `GalleryDetailScreen` (load and toolbar
  moved in slice 24; then rating, archive and torrents, favourites, tag
  actions, previews),
  `DownloadsScreen` (labels, filter and grouping, selection through
  `list_selection`, global actions) and `MainActivity` (startup checks, intent routing, clipboard,
  app-link tip; C8).

## Ordered slices (ADR 0009, historical)

| Slice | Moves to Rust | Stays in Kotlin | Existing anchors | Completion evidence |
| --- | --- | --- | --- | --- |
| C1 | Persistence engine: every `EhDatabase`/`SearchDatabase` DAO read and write, transactions, paging/FTS queries, change notification, migrations (EhDatabase 4→25, SearchDatabase 1→2), open/validate | nothing data-related | `core/data/`, `EhDB.kt`, `ehviewer-storage` | DAO parity on copied/synthetic fixtures, migration chains from every retained version, crash/rollback tests, 95% owners |
| C2 | Persistence cutover, one database at a time: all DAO, `Flow` and paging consumers call Rust through `eh_ffi`; Room no longer opens that file | Compose consumers, paging adapter glue | `EhDB.kt`, DAO users, `PagingSource` users | One SQLite owner per file (ADR 0009 §7), JNI contract tests, upgrade on a test install (device runs need permission) |
| C3 | Settings: DataStore files read/write/migrate through `ehviewer-preferences`, backup import/export | settings composables | `Settings.kt`, `core/data` DataStore | byte-compatible preference files, backup round trips |
| C4 | HTTP/session decisions ([ADR 0011](adr/0011-rust-decides-http.md)): request plans, cookie policy, redirects, timeouts, flows, authentication decisions | executing each exchange on the selected engine (`HttpEngine`/OkHttp), WebView login surface and `CookieManager` handoff | `EhEngine.kt`, `SessionController`, `ktor/`, `EhCookieStore` | offline HTTP contracts, cancellation, cookie/redirect/proxy/DNS/TLS compatibility |
| C5 | Screen state, screen by screen: Rust state machine and intents; composables render snapshots | composables, presentation-local state | `ui/screen`, `ui/main`, `ui/settings`, view models | unchanged screenshots/interactions, reducer 95% gates |
| C6 | Downloads/background: queue, scheduling, file layout, recovery, progress | foreground service/`WorkManager`/notification adapters | `DownloadManager`, `DownloadService`, `spider/` | process death, cancel/resume, SAF permission loss |
| C7 | Reader/image: fetch, cache, decode (`ehviewer-image`), archives | Compose reader surfaces, bitmap upload | `ui/reader`, `coil/`, `gallery/`, `spider/` | page/webtoon modes, animation, memory fixtures |
| C8 | Updates and integrations: package selection, intent/deep-link decisions | install handoff, shortcuts | `AppUpdater`, `UrlOpener` | bounds, intent and permission contracts |
| C9 | Production upgrade and retirement of replaced Kotlin | — | manifests, build, CI | signed install-over-old, ABI/flavor parity, rollback evidence; explicit permission |
| Later | Optional Rust renderer over the same contracts | — | `apps/ehviewer` spike | new toolkit decision |

C1 continues the storage slices already committed. Dependencies (HTTP client,
runtime) are still selected at their slice. The screenshot and interaction
tooling was selected at the start of C5: Roborazzi 1.81.0 on Robolectric 4.18.1
(SDK 36, native graphics) renders a screen on the host, drives it through
Compose's test APIs, and compares every pixel with baselines recorded from the
unchanged screen under `app/src/test/screenshots/`. `gradle.properties` turns
verification on, so every `:app:testDefaultDebugUnitTest` run is the gate.
Robolectric tests reach Rust as the app does: `linkHostRustLibrary` builds the
library for the host JVM and puts it on the unit tests' `java.library.path`,
and `HostAppContext` gives them the `appCtx` App Startup sets on a device, so a
screen that reads `Settings` renders against the real preference files.

## Original F0–F8 plan (ADR 0008, re-sequenced by ADR 0009)

| Slice | Application responsibility | Existing source anchors | Completion evidence |
| --- | --- | --- | --- |
| F0 | Rust UI entry, build/package, lifecycle feasibility | `ui/MainActivity.kt`, manifest; new Rust workspace | Host tests, real ABI APK checks, API 23/current Android startup, rotation/resume/back/IME/accessibility |
| F1 | Data and settings compatibility | `EhDB.kt`, `Settings.kt`, `core/data/` | Rust persistence against copied schema/history fixtures, settings/backup import, transactions, failed-upgrade recovery; no data loss |
| F2 | HTTP, sessions, credentials, authentication | `EhEngine.kt`, `SessionController`, `core/data/.../network`, login UI | Rust transport and session effects, offline HTTP contracts, cancellation, cookie/redirect/proxy/DNS/TLS compatibility, secure credential handling |
| F3 | Catalog and account UI | `ui/main/`, `ui/screen/`, `ui/settings/` | Search, gallery list/detail, previews, tags, votes, comments, BBCode, favorites/history, account/settings workflows in Rust |
| F4 | Reader and image pipeline | `ui/reader/`, `image/`, `coil/`, `gallery/`, `spider/` | Page/webtoon modes, gestures, zoom, prefetch/cache, GIF/WebP animation, JPEG/PNG/AVIF, colors/EXIF, memory and pixel fixtures |
| F5 | Downloads, recovery, archive and background execution | `DownloadManager`, `DownloadService`, recovery coordinators | Rust effect orchestration, queue persistence, SAF/FD, notification/service lifecycle, process death, cancel/resume, recovery and export |
| F6 | Update handling and other Android integrations | `AppUpdater`, `UrlOpener`, shortcuts, workers, permissions | ZIP/APK member selection and bounds, install handoff, intents/deep links/share, scheduling, biometric/security and permissions |
| F7 | Remaining compatibility and presentation rules | `EhFilter`, `STRICT_PAGE`, `EhUtils`, `ReadableTime`, `core/i18n` | Stored-pattern/Unicode behavior, localized resources/plurals/dates, title rules, accessibility and keyboard/TV behavior |
| F8 | Production upgrade and retirement | manifests, app/core/build/CI | Signed install-over-old/version upgrades, all E2E gates, ABI/flavor parity, old implementation/dependency removal and rollback evidence |

Source prefixes in the table refer to the current app's Kotlin tree unless a
module is explicitly named. The table is a work inventory, not a completion
percentage; F1–F8 are pending. Framework/device validation in F0 remains pending
until executed on supported Android devices. The retired NativeActivity prototype
had an AccessKit incompatibility. Current GameActivity target explicitly enables
and checks the real Android adapter, not the buildable no-op backend. Device
TalkBack/IME and original presentation gates remain open; accessibility is not waived.

### Rules for every slice

1. Characterize the current behavior before replacing it. Existing Rust logic is
   reused without a second implementation. Offline differential fixtures are
   permitted; production dual execution and fallback are not.
2. Separate pure business policy from Rust-owned effect runtimes and Android
   OS calls. Java/Kotlin shims cannot keep the migrated implementation.
3. Critical owners retain independent 95% line/function gates. Add protocol/data
   compatibility tests and effect order/cancellation/partial-failure tests.
4. Host tests and host rendering are not Android lifecycle, gesture, IME,
   accessibility, background-service or hardware-decoder evidence.
5. Network, storage and codec dependencies are selected at their slice, not
   installed speculatively. Existing data formats are not silently abandoned.
6. Record failed attempts and unrun gates. No "full migration" claim for a shell,
   pending-feature panel, imported crate, successful compilation or APK alone.

## Required inventory before production cutover

- All navigation destinations and interactions, including web-based login,
  gallery comments/tagging/rating, torrent/remote archive flows and image search.
- Local/remote favorites, history, quick searches, labels, artist indexing,
  backup import/export and database/schema/settings upgrades.
- Reader modes, gestures, input devices, page selection, original images,
  color controls, animated formats and archive passwords/corruption handling.
- Persistent downloads/recovery, quotas, cancellation, process death, SAF
  provider permission loss, progress notifications and scheduled daily work.
- Localization/plurals, CJK font coverage and input, accessibility, system bars,
  orientation, multi-window, battery/memory behavior, permissions and security.
- Existing API 23/API 26 flavors, arm64/x86_64/ARMv7 packaging, production
  identity/signing, distribution/update and complete-version rollback.

## Initial F0 NativeActivity execution record (historical)

Executed on 2026-10-07. Logs and the diagnostic screenshot are under
`build/` and are not committed.

| Gate | Result |
| --- | --- |
| New standalone Rust tests | 7 passed |
| Existing Rust workspace, all features/integration/doctests | 575 passed; no existing core source/lockfile changes |
| Python script suite | 19 passed, including 7 new packaging contracts |
| Host and Android Clippy | Host plus arm64-v8a, x86_64 and armeabi-v7a, all targets, `-D warnings` passed |
| Rustfmt, rustdoc, Python style, rewrite naming | Passed; rustdoc `--no-deps` with `-D warnings`; Ruff includes `S314` with a justified trusted-manifest test exception |
| Scoped active LSP | 6 changed source/test files confirmed clean, 0 errors; not a repository-wide scan |
| Actual Android debug APK | Three ABIs packaged, entry exports present, legacy business JNI absent, exact ELF ABI headers and no DEX verified |
| Binary/package layout | ARM64/x86_64 ELF LOAD alignment 16 KiB; ARMv7 4 KiB; APK ZIP alignment checked at 16 KiB |
| APK metadata/signature | Isolated prototype ID, min SDK 23, target 37; v1/v2/v3 signature verification passed |
| Desktop rendering | Real Xvfb/OpenGL run produced `build/bootstrap.png` and exited successfully; not an Android device test |
| Android runtime/device execution | NOT RUN: `adb devices` lists no connected devices |

Artifact: `build/android/ehviewer-rust-bootstrap.apk` (debug-only,
not installed). Native debug symbols remain in Cargo outputs; only packaged
copies are stripped. Existing user changes to `.gitignore` and
`DownloadRecoveryCoordinator.kt` have unchanged before/after SHA-256 values.

Failed attempts are retained in local logs: the headless UI test initially failed
because its unused texture-upload batch was not explicitly consumed; that test
now consumes the batch without pretending to render it. Android's first compile
exposed the AccessKit/NativeActivity blocker described above. Android Clippy
required explicitly declaring the entry's actual Rust ABI, not changing it to C.
The desktop host initially lacked XKB X11 libraries; an older auxiliary XKB
library then caused a segmentation fault. Extracting distribution packages locally
and matching the auxiliary library to the host's installed XKB version produced
a successful render; no system packages were installed or replaced.

That initial F0 artifact was **buildable but not accepted as a production UI
foundation**. Its NativeActivity/DEX-free configuration is retired, and the
current artifact is described below. Device gates, including CJK/IME, lifecycle,
GPU compatibility, system bars and low memory, still must pass. That initial
prototype manifest required OpenGL ES 3; it did not prove preservation of the
old app's complete GPU/device baseline. No new 95% coverage, Kotlin/Gradle test,
full product feature, device or performance acceptance was claimed at that stage.

## GameActivity / original-UI contract record (initial snapshot)

This table records the first GameActivity integration, not the latest test counts.
Current foundation and per-feature continuation are tracked in [progress](progress.md).

Continued on 2026-10-07 with operator-approved isolated parallel subagents.
Original UI/interaction fidelity is a hard requirement, not a redesign allowance.

- `android/` is a separate AGP 9.2.1 application with one thin Java loader,
  GameActivity 4.4.0 and the existing isolated prototype ID.
- eframe's generic AccessKit flag alone compiled a no-op Android adapter; independent
  review found this P1. Android now explicitly enables
  `accesskit_winit/accesskit_android`; locked adapter 0.7.5 includes embedded DEX.
  Build checks resolved per-target features and rejects a no-op/NativeActivity configuration.
- Cargo always runs its validation/staging hook. Inherited Rust workspace manifest
  is tracked; Cargo, not Gradle's partial file list, owns target/environment invalidation.
- DEX class definitions are bound to SHA-256-recorded Gradle framework artifacts,
  compile-SDK class names, generated resource/owner-linked synthetic classes and
  five exact pinned-D8 support templates. Unknown namespaces/owners and legacy
  app classes fail. This is provenance/ownership evidence, not a proof of arbitrary
  third-party bytecode behavior.
- Original sign-in interaction reducer lives in native crate with 18 regressions.
  It is not wired to authentication or a product SignIn renderer.
- `parity/` freezes 38 source inputs, 12 locales, original logo/license,
  layout/qualifiers, errors and theme references. Live HEAD is reported separately;
  unrelated commits do not break deterministic fixtures. XML is bounded and
  DTD/entity declarations rejected.

| Initial integration gate | Evidence / status |
| --- | --- |
| Native Rust tests | 7 previous bootstrap + 18 login regressions pass |
| Pure login owner coverage | LLVM: 99/99 lines, 7/7 functions; independent 95% gate passes; branch/runtime coverage not claimed |
| Python contracts | 16 packaging + 5 coverage-gate + 30 original-source baseline tests pass |
| Android APK | ARM64, x86_64, ARMv7 rebuilt with real Android adapter; exports, ABI headers, DEX definitions/origins, identity, SDK/permissions, ZIP alignment pass |
| Signing | Current Gradle debug APK v1/v2 verification passes; v3=false, unlike historical manual packager |
| Host + Android Clippy | Host and all three ABI targets, all targets, `-D warnings` pass |
| Scoped active LSP | 11 changed source/test/bridge files confirmed clean, 0 errors; not a repository-wide scan |
| Static GameActivity binding | `javap` confirms `mSurfaceView` field descriptor matches accesskit_winit's JNI lookup; not runtime/TalkBack evidence |
| ELF layout | Current ARM64/x86_64 LOAD alignments 16 KiB; ARMv7 4 KiB |
| Independent fix review | Third pass `1bdc7242-e5e0-4555-b7f2-7ea5d5dc430d`: OK with notes for this non-product foundation only |
| Real UI / device gates | NOT RUN: no connected adb devices; no original-versus-Rust screenshot, IME, TalkBack, gesture or performance acceptance |

Current artifact remains `build/android/ehviewer-rust-bootstrap.apk`,
debug-only and not installed. It is not a production replacement. Renderer still
shows diagnostic screens, not original product pages. GLES3 device compatibility,
all F1–F8 responsibilities, actual login effects, locale/resource resolution,
original Material widgets/motion and Android lifecycle/restore remain open.

Failed compile/classpath, AGP manifest-SDK, artifact-name, modified-UTF-8 dump and
origin-inventory attempts are build/debug evidence, not suppressed or called
accepted UI. Independent review rechecked and closed the two P1/two P2 findings
after fixes; no remaining foundation blocker was found. Final user-file hashes,
source gates and actual APK checks pass. This does not close device/product gates.
The existing core/legacy Kotlin owners and user changes remain untouched.
