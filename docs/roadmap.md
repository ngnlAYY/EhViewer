# Roadmap

The target is a complete Rust application, UI included
([ADR 0002](adr/0002-full-rust-application.md)). Its UI matches the original
EhViewer Android application pixel for pixel; the contract and the source
inventory are in [ui-parity.md](ui-parity.md). The original is the read-only
reference at commit `11c2e80c3` (`parity/tools/original.py`).

## Current workspace

One workspace ([architecture](architecture.md)) holds:

- Rules and the site: `ehviewer-domain` (rules and screen logic as typed
  state, action, view and effect types), `ehviewer-net` (URL shapes,
  requests, HTML/JSON parsing, cookies, HTTP decisions), `ehviewer-http` (the
  transport), `ehviewer-engine` (site operations) and `ehviewer-data` (the data
  services around the engine, the daily check and its schedule).
- Galleries and files: `ehviewer-spider` (the page fetcher and read cache),
  `ehviewer-reader` (page loaders), `ehviewer-download` (the download manager
  and the service decisions), `ehviewer-archive`, `ehviewer-image` and
  `ehviewer-codec-limits` (archives, image algorithms, allocation limits).
- State: `ehviewer-database`, `ehviewer-storage` and `ehviewer-preferences`
  (Room schemas, SQLite access, DataStore files).
- Interface pieces: `ehviewer-signin` (sign-in reducer, layout and the
  `WebView` sign-in page's rules),
  `ehviewer-text-input` (IME transport and secure-text policy),
  `ehviewer-theme` (Material 3 colors, dynamic and wallpaper color schemes,
  typography, shapes and motion) and `ehviewer-ui` (the diagnostic page and
  the sign-in artwork).
- `ehviewer-screens`: the screen models, the stateful layer between the
  screen decisions of `ehviewer-domain` and a renderer: the back stack over the
  shell, each screen's work and its platform answers, independent of any UI
  toolkit.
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
- `apps/ehviewer` composes them. At startup the application builds one set of
  services per process (the activity, the download service and the daily check
  worker share it), restores the session, refreshes the tag dictionary,
  prepares the download list, cleans its directories and schedules the daily
  check; the UI is the egui/`GameActivity` bootstrap, which shows a diagnostic
  page, the sign-in artwork and whether the services started. No product screen
  uses them yet.
- `android/` packages the debug APK: the loader, the callback classes, the
  download service, the daily check worker, the shortcuts activity and the
  manifest.

Every adapter is tested on the host against fakes, temporary directories and
loopback servers. No adapter has run on a device: the device runs are open
([progress](progress.md) lists the checks per step).

## Next

| Step | Delivers | Original reference | Completion evidence |
| --- | --- | --- | --- |
| N1 | Application shell: navigation, Material 3 components, insets, back handling | `ui/MainActivity.kt`, `ui/Theme.kt`, `core/ui` | Pixel comparison with the original's Roborazzi baselines; interaction tests |
| N2 | Platform adapters: files and SAF, HTTP transport, cookies and WebView sign-in, notifications, background work | `EhEngine.kt`, `EhCookieStore`, `DownloadService` | Offline tests; device runs with fresh permission |
| N3+ | Screens, one per step, in order: sign-in, lists, gallery detail, reader, downloads, favorites, history, settings | The screen's sources and baselines ([ui-parity.md](ui-parity.md)) | Screenshots and interactions match the original; owners at 95% |
| Cutover | Production identity, signing, upgrade from the original's data | none | The owner's explicit permission |

### N2 status

| Item | State |
| --- | --- |
| Files and SAF | Done: `ehviewer-android::{documents, saf, location, records}` |
| HTTP transport | Done: `ehviewer-http` with the platform TLS trust |
| Cookies | Done: the `WebView` cookie store behind the cookie jar |
| Notifications | Done: the download service's notifications and the daily check's notice |
| Background work | Done: the foreground download service and the daily check job |
| Platform effects | Done: `ehviewer-effects` and `ehviewer-android::effects`; `Services::effects` and `Services::take_events` hand them to the screens |
| WebView sign-in page | Done: the page's rules (`ehviewer-signin::web_page`) and the activity's `WebView` over the native surface (`ehviewer-android::webview`); the app bar and the session steps wait for N1 and N3+ |
| Device runs | Open: every adapter above; a run needs fresh permission |
| Screen wiring | Open: the notification permission request, the application root's navigation after a sign-in, and the screens that consume the queued entries wait for N1 and N3+. Done: the settings screens' `Services::request_news`, `Services::set_gallery_site` and `Services::set_save_crash_log` calls, through `Configuration` |

### Screen models status (N3+)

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
| Gallery detail: torrent list (magnet link), archive list with funds and the archive request | Done; open: the download manager's download of an archive address no application takes (the browser opens it) and the archive metadata written to the download directory |
| Reader: opening a gallery or an archive, the password dialog, page states, slider and viewer sync, tap zones and keys, settings with their window effects, page actions, the reading progress on leaving | Done; open: opening the archive a download holds, saving an accepted archive password, the share copy's address through the file provider, the border-cropping switch reaching a running decoder and the history row on leaving |
| Downloads: list and cards, filter and sort, selection, queue commands, removal and move, groups and labels, default label, search suggestions, restoring list | Done; open: the renderer's label drag, the default group's localized name and the artist groups refreshing when a download's artists are written |
| Favorites: category sheet, local and cloud paging, search, action buttons, selection, download, delete and move batches with their dialogs, saved query | Done |
| History: paged list and its prefetch, keyword search with the search bar, clearing after a confirmation, swipe to delete, detail on tap, saved keyword | Done; open: the long-press gallery action sheet |
| Settings: the hub, the EH, privacy, advanced, download and about pages as typed rows over the stored settings, the application lock | Done; open: the filter, my tags, user config and licenses pages (their rows exist and wait for the step that routes them), the log dump, the database export and import, the backup before an update and the package install (the host answers that they are not available) and a changed download location reaching the running download manager |
| Settings rest | Open |
| Application root | Open |

### Rules that wait for the screens

Each decision below is a typed value or function in the workspace; the screen
that shows or applies it is not built yet.

| Rule | Owner | Waits for |
| --- | --- | --- |
| Time-ago, span and date wording | `ehviewer_domain::readable_time` | Every list, detail and settings screen that shows a time |
| Category badge colors, harmonizing and text color | `ehviewer_domain::gallery_rules::category_color`, `ehviewer_theme::harmony` | Gallery list and detail screens |
| Every string and plural of the application, in every shipped locale | `ehviewer_i18n::{Catalog, Str, Plural}` | Every screen and renderer: screens and renderers map their typed view data to these keys; `ehviewer_spider::PageError::key` and `ehviewer_engine::Error::key` name the keys of the failure texts, which the reader's page failures and the screens still show as base-locale text |
| Every stored setting's key and default | `ehviewer_domain::settings::catalog` | The remaining screens' widgets (the filter, my tags and user config pages) |
| Archive download name and path | `ehviewer_domain::file_rules::{archive_name, archive_public_path}` | The gallery detail archive action and the platform download manager |
| Shown path of a document of a granted tree | `ehviewer_android::location::display` | The download settings row, which shows the tree's address until the host maps it |
| Sensitive clipboard writes, the share chooser, the custom tab, pickers, permission requests and the biometric prompt | `ehviewer_effects` through `Services::effects` | The screens that request them |

## Rules

- One finished, bounded feature per commit.
- Every gate runs twice before a commit ([testing](testing.md)).
- Failed attempts and unrun gates are recorded in [progress](progress.md).
- Credentials never cross into Rust logs.
- Tests make no network requests.
- Every device run needs fresh permission.
- No cutover, live-data access, network credentials or APK installation or
  publication without the owner's explicit permission.
