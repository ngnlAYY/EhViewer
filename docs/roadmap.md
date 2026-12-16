# Roadmap

The target is a complete application: a Rust core under a Compose
Multiplatform UI ([ADR 0013](adr/0013-compose-multiplatform-ui.md)), Android
first, then iOS. The UI follows the original EhViewer Android application
closely in its look, interactions and usage, and looks good; the contract and
the source inventory are in [ui-parity.md](ui-parity.md). The original is the read-only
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
  `WebView` sign-in page's rules) and `ehviewer-text-input` (secure-text
  policy). The theme, typography and shapes are Compose Material 3 in `shared/`;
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
- `apps/ehviewer` composes them. At startup the application builds one set of
  services per process (the activity, the download service and the daily check
  worker share it), restores the session, refreshes the tag dictionary,
  prepares the download list, cleans its directories and schedules the daily
  check. Its `ffi` module is the UniFFI surface the Compose UI binds: the
  navigator's snapshot (the back stack with typed destinations, the drawer with
  its labels in the device's locale, the application root and whether the
  services started), the drawer, Back, URLs, intents, the saved stack and the
  locale as inputs, a change callback that names the entries that moved, and the
  handles of the sign-in screens. The other destinations show a placeholder.
- `shared/` is the Kotlin Multiplatform library (the navigation host with its
  drawer, the theme, the generated bindings) and `android/` the Android
  application: the manifest, resources, `MainActivity`, the download service,
  the daily check worker, the shortcuts activity and the `WebView` and effects
  result classes.
  The Gradle tasks of `build-logic` build the Rust library with Cargo and
  generate the bindings; Gradle builds the debug APK for the requested ABIs and
  `scripts/build_apk.py` checks it.

Every adapter is tested on the host against fakes, temporary directories and
loopback servers. The application has started on one device; the other device
runs are open ([progress](progress.md) lists the checks per step).

## Next

| Step | Delivers | Original reference | Completion evidence |
| --- | --- | --- | --- |
| C3.. | One Compose screen per step, each with its handle object over its model ([ADR 0013](adr/0013-compose-multiplatform-ui.md)), in the order of the screen models: sign-in, gallery list, gallery detail, reader, downloads, favorites, history, settings, then the application root's own surfaces (snackbars, startup dialogs) | The screen's sources and baselines ([ui-parity.md](ui-parity.md)) | Screenshots and interactions match the original |
| iOS | The Kotlin/Native build on macOS and the iOS platform adapter for the services | none | An iOS build of the shared UI; offline adapter tests; device runs with fresh permission |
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
| WebView sign-in page | Done: the page's rules (`ehviewer-signin::web_page`) and the activity's `WebView` over the native surface (`ehviewer-android::webview`); the Compose WebView sign-in screen gives it its window area |
| Device runs | Partly run on one device: the services' start, the platform TLS trust with the verifier's CRL hosts, the tag translation download and the dynamic shortcuts' registration ([progress](progress.md)). Open: every other adapter; a run needs fresh permission |
| Screen wiring | Open: the screens that consume the queued entries wait for the Compose steps. Done: the notification permission request and the navigation after a sign-in (the application root), the activity intents (the navigator takes the queued entries), the settings screens' `Services::request_news`, `Services::set_gallery_site` and `Services::set_save_crash_log` calls, through `Configuration` |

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
| Downloads: list and cards, filter and sort, selection, queue commands, removal and move, groups and labels, default label, search suggestions, restoring list | Done; open: the label drag and the default group's name, which the Compose UI gives as its catalog text (`default_download_label_name`) because the language of the text is the platform's |
| Favorites: category sheet, local and cloud paging, search, action buttons, selection, download, delete and move batches with their dialogs, saved query | Done |
| History: paged list and its prefetch, keyword search with the search bar, clearing after a confirmation, swipe to delete, detail on tap, saved keyword | Done |
| Gallery action sheet of a long press (gallery list and history): read, download with the notification permission and label choice, favorite with slot and note, remove and move the download | Done; open: the reader opening a gallery from its cached page only (the sheet reads the page first) |
| Settings: the hub, the EH, privacy, advanced, download and about pages as typed rows over the stored settings, the application lock, and their host services (log dump, database export and import, backup before an update, package install, download location changes) | Done; open: the package install continuing on its own once the screen that allows installs closes (it takes a second tap) |
| Settings rest: the filter page (grouped list, add dialog, flips, confirmed deletion), my tags and user config in the `WebView` (the user config page's apply control and cookie flush on leaving), the licenses page over the application's own dependency list (`scripts/export_licenses.py`); the EH and about rows navigate to them | Done |
| Application root: the sign-in gate and the navigation after a sign-in, the drawer's registrations, the notification permission request, the URL prompt, Back over the drawer, the screen and the stack, the drawer's header image and the screen titles from the catalog | Done: the shell's snackbars and toasts through the root host, the screens' tips, the startup checks (download location, app links, update with its install), the clipboard offer and the metered-network warning, with the settings they follow (`Effects::app_links_unverified`, `Configuration::download_location_valid`), the shared image's hash (`Effect::HashImage` through `Searches::image_hash`, then the image search's gallery list) |

### Compose screens status

| Screen | State |
| --- | --- |
| Sign-in | Done: compact, medium and expanded layouts, the error and visibility icons, the failure dialog and the spinner over `SignInScreen` of `ffi`; baselines pixel-identical to the original's |
| WebView sign-in | Done: the window area for the activity's `WebView`, whose page events and cookies Rust's page rules decide; the iOS host shows nothing yet |
| My tags and user config | Done: the bar with the back arrow, the title and the apply action over the window area for the activity's `WebView` (`SitePageScreen` of `ffi`), the apply tip as a snackbar; no original baselines exist for these pages |
| Gallery list (home, subscriptions, What's hot, toplists, links): list and thumbnail modes, pull to refresh, paging, the page and date dialogs, the toplist sheet, the long-press action sheet with the favourite circle and the label, move and removal dialogs, the go-to-page dialog, system Back folding the action buttons with the predictive gesture, the thumbnail loader of `ui/image` | Done |
| Settings: the hub, EH, privacy, advanced, download and about pages, the filter page and the licenses page (`shared/.../ui/settings`, with the preference widgets and the dialogs) | Done, pixel-identical to the original's settings baselines |
| Downloads: the cards and the grid of covers with the running downloads' progress, selection with the action button's select all, start, stop, remove and move, the sort, state, grouping, removal, move and default label dialogs, the side sheet of labels (add, rename, swipe to delete, drag to reorder, the default label, the grouping) over `DownloadsScreen` of `ffi` and `ui/screen/Downloads*`; the original has no baseline of this screen | Done |
| Favorites: the local favorites and the cloud categories in list and thumbnail modes, the category side sheet with the counts, the search bar with the avatar, paging, the date jump, the action buttons, the selection with its select-all, download, delete and move actions and the delete and move dialogs (`FavoritesScreen` of `ffi`, `shared/.../ui/screen/FavoritesScreen`) | Done |
| Search bar, search filter, quick searches, image search and the avatar with the image limits: `component/SearchBarScreen` (shared by the lists; its offset follows the list's scroll), the suggestions and history, the quick search side sheet, the filter chips, `ImageSearchScreen` and `AccountButton` | Done |
| Gallery detail, comments and page-link progress: the detail with toolbar, info card, actions, rating, tags with votes, previews with paging, favorite slots, archives and torrents, the read-from offer; the comments with composer, votes and edit; the progress screen | Done; the progress baselines are pixel-identical to the original's, the others compared by eye ([ui-parity.md](ui-parity.md)) |
| Reader (gallery and archive): pager and webtoon/continuous viewers with zoom, pan and tap zones, the bars and slider, the settings and page sheets, the password dialog, the system bar and window effects, pages as decoded pixels from `Reader::page_image` | Done |
| Application root surfaces: the snackbar host over every screen with the floating buttons' padding, the download location, app links and new version dialogs, the toast, the assistant's page (`ProvideAssistContent`) and the lifecycle that drives the clipboard check (`shared/.../ui/RootSurfaces.kt`, `RootPlatform.kt`) | Done; `ProvideAssistContent` waits for the gallery detail screen to call it |
| History (`ui/screen/HistoryScreen` over `HistoryScreen` of `ffi`): the shared search bar with the clear all button, the visited galleries as the list's cards (with the reading progress in the page count), swipe to delete, the clearing question, the empty state, a tap opening the detail and a long press the gallery action sheet; the list margin follows the window's width | Done |

### Rules that wait for the screens

Each decision below is a typed value or function in the workspace; the screen
that shows or applies it is not built yet.

| Rule | Owner | Waits for |
| --- | --- | --- |
| Time-ago, span and date wording | `ehviewer_domain::readable_time` | Every list, detail and settings screen that shows a time |
| Category badge colors | `ehviewer_domain::gallery_rules::category_color` through `ehviewer::ffi::category_colors` | Gallery list and detail screens |
| Every string and plural of the application, in every shipped locale | `ehviewer_i18n::{Catalog, Str, Plural}` | Every screen: the Compose UI maps the screens' typed view data to these keys; `ehviewer_spider::PageError::key` and `ehviewer_engine::Error::key` name the keys of the failure texts, which the reader's page failures and the screens still show as base-locale text |
| Every stored setting's key and default | `ehviewer_domain::settings::catalog` | The Compose settings widgets |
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
