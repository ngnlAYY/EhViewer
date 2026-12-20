# Architecture

The repository is one Cargo workspace: the EhViewer Rust application
([ADR 0002](adr/0002-full-rust-application.md),
[ADR 0003](adr/0003-rust-application-repository.md)) under a Compose
Multiplatform UI ([ADR 0013](adr/0013-compose-multiplatform-ui.md)).

## The UI layer

```text
client/android/ (application module) --> client/shared/ (Compose UI, generated bindings) --> libehviewer.so
```

The UI is Compose Multiplatform (Kotlin) with Material 3, built by the Gradle
project at the repository root. `client/shared` is the Kotlin Multiplatform library: the
Compose screens in `commonMain` and the Kotlin bindings that
`gobley-uniffi-bindgen` generates from the Rust library with UniFFI; Gradle
tasks of `gradle/build-logic` build the library with Cargo and run the generator.
`client/android` is the Android application: the manifest and resources,
`MainActivity`, and the Java platform classes whose natives Rust registers (the
download service, the daily check worker, the `WebView` clients, the effects'
results, the shortcuts activity). The iOS targets are declared in `client/shared`; they
build on macOS only.

Kotlin renders view data and sends inputs; it holds no business logic. The
boundary to Rust is the `ffi` module of `rust/apps/ehviewer`: a typed snapshot per
change, inputs as calls and a callback interface that says a snapshot changed.
`libehviewer.so` is the one native library of the process; it holds the
services, the JNI natives and the UniFFI surface. The surface is the navigator
and the application root: it starts the services and the navigator, and its
snapshot holds the back stack (each entry's id and typed destination), the
drawer with its labels from `ehviewer-i18n` in the device's locale and the
root's state; the inputs are the drawer, Back, URLs and intents, the saved
stack, the notification permission and the locale, and a listener says when the
snapshot or an entry's view data changed; `Appearance` gives the settings the
theme takes (dark mode, black dark theme, harmonized category colors) and
`category_colors` the badge colors of `ehviewer_domain::gallery_rules`. A screen's surface is a handle object
for one entry ([ADR 0013](adr/0013-compose-multiplatform-ui.md)); each screen
step of the [roadmap](roadmap.md) adds its own.

### Sign-in screens

`SignInScreen` and `WebViewSignInScreen` (`client/shared/.../ui/login`) read the
snapshots of the handles `Shell::sign_in` and `Shell::web_view_sign_in` through
the `SignInSession` and `WebViewSignInSession` interfaces and send the inputs
back; the form's rules are `ehviewer-signin`'s, the texts the catalog's. The
platform `WebView` is the Rust adapter's, which Compose only gives its window
area.

### Site pages

`SitePageScreen` (`client/shared/.../ui/settings`) shows my tags and the user
configuration page over the handle `Shell::site_page` through the
`SitePageSession` interface: the bar and the apply action are Compose's, the
page and its cookies Rust's; Compose gives the `WebView` its window area.

### Theme and components

`EhTheme` (`client/shared/.../ui/EhTheme.kt`) is Compose Material 3 with the
original's colors: dynamic color on Android 12 and later, the scheme
materialkolor seeds from the wallpaper's colors on Android 8.1 to 11, and the
baseline dark and expressive light schemes otherwise, with black surfaces in
the dark scheme by the setting; typography and shapes are Material 3's, the
motion scheme the expressive one with the effects spring for spatial motion.
The platform part is `expect/actual` (`platformColorScheme`), the settings
come from Rust (`Appearance`). The shared components are in
`client/shared/.../ui/component`: they take display-ready texts and the Rust badge
table, hold no rules, and each has a Roborazzi baseline under
`client/android/src/test/screenshots`. The category chip harmonizes the Rust badge
color with the theme's primary container through materialkolor's `Hct`, the
library the original used, because that color exists only in the theme.

The settings screens are in `client/shared/.../ui/settings`: the preference widgets
(`Preferences.kt`), the page and its dialogs (`SettingsScreen.kt`,
`SettingsParts.kt`), the filter page and the licenses page. A page renders the
`SettingsSnapshot` of its handle, a row per `SettingsRow` with the widget of
its `RowControl`, and sends each input to the handle; the titles, summaries,
visibility and dialogs come from Rust.

## Layout

```text
.
├── Cargo.toml            virtual workspace: members, dependency pins, lints, profiles, patches
├── Cargo.lock            the one lock (--locked)
├── rust/
│   ├── apps/ehviewer/    composition root; library ehviewer -> libehviewer.so, the UniFFI surface
│   ├── crates/           libraries, one bounded responsibility each
│   ├── vendor/           patched zip, lzma-rust2, image-webp
│   └── test_data/        offline fixtures several crates share
├── build.gradle.kts, settings.gradle.kts, gradle/, gradlew   the Gradle build and build-logic
├── client/
│   ├── shared/           Kotlin Multiplatform library: Compose UI and generated bindings
│   └── android/          Android application module: manifest, resources, activity, platform classes
├── tools/
│   ├── baselines/        zero-entry shrink-only layout and directory-density baselines
│   ├── parity/           evidence lanes bound to the original application
│   └── xtask/            workspace gates and JVM/rustc parity runners (`cargo xtask`)
├── docs/                 this guide
└── build/, target/       ignored outputs
```

## Packages

| Package | Responsibility | Workspace dependencies |
| --- | --- | --- |
| [rust/apps/ehviewer](../rust/apps/ehviewer/README.md) | Composition root: application services, the `ffi` surface of the UI, Android entry, adapter injection | android, http, engine, data, spider, download, reader, thumbnail, updater, storage, preferences, database, net, effects, screens |
| [ehviewer-android](../rust/crates/ehviewer-android/README.md) | Android adapters: JNI access and the main-thread queue, application directories and device facts, platform TLS trust, WebView cookie manager and sign-in page, document storage and download location, the foreground download service, the platform image decoder, the package install calls, the platform effects | signin, http, net, data, reader, spider, storage, download, updater, effects, screen-rules, domain |
| [ehviewer-i18n](../rust/crates/ehviewer-i18n/README.md) | The string catalog: typed keys for every string and plural of the application, the resources of every shipped locale compiled as Android compiles them, formatting, CLDR plural rules and locale resolution, independent of any UI toolkit | domain |
| [ehviewer-effects](../rust/crates/ehviewer-effects/README.md) | The platform effects the screens request: the `Effects` port, its events, the rules the implementations share and a desktop implementation | domain |
| [ehviewer-screen-rules](../rust/crates/ehviewer-screen-rules/README.md) | Stateless screen decision rules and shell state machines (`shell`, `lists`, `gallery`, `settings`) | domain |
| [ehviewer-screens](../rust/crates/ehviewer-screens/README.md) | The screen models: the back stack over the shell, each screen's work scope, the platform's answers routed by ticket, saved state, the application root (sign-in gate, drawer, notification permission, URL prompt), the sign-in, `WebView` sign-in, gallery list (with its search bar, search filter and quick searches), image search, gallery detail (with its torrent and archive lists), gallery comments, progress, reader, downloads, favorites, history and settings screens (with the filter, my tags, user config and licenses pages), independent of any UI toolkit | domain, screen-rules, net, effects, i18n, reader, signin, thumbnail, download |
| [ehviewer-signin](../rust/crates/ehviewer-signin/README.md) | Sign-in reducer, logical-dp layout and the `WebView` sign-in page | net, domain |
| [ehviewer-text-input](../rust/crates/ehviewer-text-input/README.md) | Secure-text policy | none |
| [ehviewer-database](../rust/crates/ehviewer-database/README.md) | Room schema descriptors, open delegates, migrations | none |
| [ehviewer-storage](../rust/crates/ehviewer-storage/README.md) | Bundled SQLite access to Room databases | database, domain |
| [ehviewer-preferences](../rust/crates/ehviewer-preferences/README.md) | DataStore codec, single-process file store, JVM UTF-8 | none |
| [ehviewer-domain](../rust/crates/ehviewer-domain/README.md) | Core domain rules and shared contracts (catalog, gallery, downloads, files, lists, reader, search) | none |
| [ehviewer-net](../rust/crates/ehviewer-net/README.md) | URL shapes, requests, HTML/JSON parsing, cookies, HTTP decisions | domain |
| [ehviewer-http](../rust/crates/ehviewer-http/README.md) | HTTP transport: runs `ehviewer-net` request plans with cookies, default headers, timeouts and engine decisions | net |
| [ehviewer-engine](../rust/crates/ehviewer-engine/README.md) | Site operations: plan, send, decide, parse; typed pages or errors | domain, net, http, i18n |
| [ehviewer-data](../rust/crates/ehviewer-data/README.md) | Data services around the engine: list filtering and enrichment, history, local favorites, favorite status events, quick searches, recorded searches, remembered screen state, event notices, the daily check's schedule, the session controller (sign-in, guest mode, sign-out, profile) | domain, net, engine, storage, preferences |
| [ehviewer-spider](../rust/crates/ehviewer-spider/README.md) | The per-gallery page fetcher: queue, workers, page tokens, image downloads, download directory and read cache | domain, net, http, engine, i18n |
| [ehviewer-reader](../rust/crates/ehviewer-reader/README.md) | Reader page loaders over the spider and over archives: page states, preload window, decoded-image cache, image decoding | domain, spider, archive, image, codec-limits |
| [ehviewer-thumbnail](../rust/crates/ehviewer-thumbnail/README.md) | The thumbnail and image loader: typed requests, memory and disk caches, network fetch, downloaded thumbnails, decoding into the reader's picture type | domain, net, http, engine, spider, reader |
| [ehviewer-download](../rust/crates/ehviewer-download/README.md) | The download manager: list and labels, queue states, concurrency, restore, listener events, notification and service decisions as data, CBZ archive and export | domain, net, engine, storage, preferences, spider, archive |
| [ehviewer-updater](../rust/crates/ehviewer-updater/README.md) | The application updater: release check and interval, package download and staging, APK identity check, install intent and permission steps as data | domain, net, http, engine, archive, preferences |
| [ehviewer-archive](../rust/crates/ehviewer-archive/README.md) | CBZ writing and validation, bounded ZIP, 7z, RAR and TAR reading | codec-limits |
| [ehviewer-image](../rust/crates/ehviewer-image/README.md) | Pixel, crop, GIF, region and animated WebP algorithms | codec-limits |
| [ehviewer-codec-limits](../rust/crates/ehviewer-codec-limits/README.md) | Thread-scoped allocation limits for codec input | none |

## Dependency direction

```text
rust/apps/ehviewer --> ehviewer-android --> ehviewer-signin
      |                 +------------> ehviewer-http
      |                 +------------> ehviewer-data
      |                 +------------> ehviewer-download
      |                 +------------> ehviewer-effects
      |                 +------------> ehviewer-reader
      |                 +------------> ehviewer-updater
      +--> ehviewer-http, -engine, -data, -spider, -download, -reader,
           -thumbnail, -updater, -storage, -preferences, -database, -net,
           -effects, -screens
ehviewer-storage --> ehviewer-database, ehviewer-domain
ehviewer-signin --> ehviewer-net, ehviewer-domain
ehviewer-http --> ehviewer-net
ehviewer-engine --> ehviewer-http, ehviewer-net, ehviewer-i18n, ehviewer-domain
ehviewer-data --> ehviewer-engine, ehviewer-storage, ehviewer-preferences, ehviewer-net, ehviewer-domain
ehviewer-spider --> ehviewer-engine, ehviewer-http, ehviewer-net, ehviewer-i18n, ehviewer-domain
ehviewer-reader --> ehviewer-spider, ehviewer-archive, ehviewer-image, ehviewer-codec-limits, ehviewer-domain
ehviewer-thumbnail --> ehviewer-reader, ehviewer-spider, ehviewer-engine, ehviewer-http, ehviewer-net, ehviewer-domain
ehviewer-download --> ehviewer-spider, ehviewer-engine, ehviewer-storage, ehviewer-preferences, ehviewer-archive, ehviewer-net, ehviewer-domain
ehviewer-updater --> ehviewer-engine, ehviewer-http, ehviewer-net, ehviewer-archive, ehviewer-preferences, ehviewer-domain
ehviewer-archive, ehviewer-image --> ehviewer-codec-limits
ehviewer-effects, ehviewer-i18n, ehviewer-screen-rules --> ehviewer-domain
ehviewer-screens --> ehviewer-screen-rules, ehviewer-net, ehviewer-effects, ehviewer-i18n, ehviewer-reader, ehviewer-signin, ehviewer-thumbnail, ehviewer-download, ehviewer-domain
```

- Logic crates depend on no UI toolkit or platform API.
- Platform crates implement ports and only the application composes them.
- Only `rust/apps/ehviewer` depends on UniFFI and on logging. No crate depends on
  an application.
- Each rule has one owner crate. Callers use its typed API
  ([ADR 0004](adr/0004-typed-screen-apis.md)).
- Shared dependency versions are pinned once in `[workspace.dependencies]`.

New features add ports beside the crate that owns the logic, adapters in a
platform or storage crate, and wiring only in `rust/apps/ehviewer`.

## Composition root

`rust/apps/ehviewer/src/services` is the one place that builds the application's
services (see its [README](../rust/apps/ehviewer/README.md)). `Services::start` runs
once per process, before any screen, and returns one `Services` value; the
process-wide holder (`process()`) hands the same `Services` to the shell's `ffi` surface, the download service and the daily check worker, whichever starts
the process. Everything
platform-specific enters through the `Host` port: the application directories,
the cookie store (the `WebView` jar on Android, an in-memory jar on the host) and
the download location (a document tree or path on Android, a directory on the
host), which can change while the download manager runs, and the device log. Libraries receive their collaborators by constructor and never reach for
a global; the services own the database files, the settings file and the caches
below the host's directories. One settings handle serves `Data`, `Library` and
the startup steps. The engine hands the body of a response that fails to parse
to a sink the services set, which writes it into the host's `parse_error`
directory while `save_parse_error_body` is on. `start` returns after the repairs, the database, the
library, the loaders and the thumbnail loader exist; the session restore, the tag dictionary refresh,
the download metadata read, the trimming of the report directories, the
scratch clean-up and the daily event check run in background tasks on the
services' runtime. The host also supplies the time zone, the platform image
decoder, the download service attachment and the scheduler of the daily
check (`Services::request_news` reschedules or cancels its job when the
settings change; `ehviewer-data` plans the day's schedule for the Android
scheduler and the host alike), and the platform effects the screens request
(`Services::effects`; the answers that wait for the user are read once with
`Services::take_events`), and the crash handler (panic hook
and log switch) is installed by the services.

The session is one `SessionController` of `ehviewer-data` (`Services::session`)
over a `SessionStore` that `services::session` implements with the settings file
and the host's `Identity` (the identity cookies, their removal and their
flush). Restore, sign-in, guest mode, sign-out and the profile refresh all go
through it, and the screens reach it through the `Account` port of
`ehviewer-screens`, which `Services` implements. `Services::set_gallery_site`
stores the site and, for a signed-in account whose site changed, reads the new
site's settings page, which stores the favorite category names; the settings
screens make that call, `Services::request_news` and `set_save_crash_log`
through the `Configuration` port of `ehviewer-screens`, which `Services`
implements over the settings file, the session, the updater, the cloud favorites,
the download location, the documents the user picks (the log dump, the database
export and import through `Effects`) and the package install
(`Request::InstallPackage`).

The gallery lists load through `Data::list_url`, which turns a list query into
the request URL of the stored site, and `Data::gallery_list`; the screens reach
them through the `Lists` port of `ehviewer-screens`, which `Services` implements.
The search bar's history is a `SearchHistory` of `ehviewer-data` over
`databases/search_database.db`, the search category and the advanced options
are kept in `files/datastore/Remembered.preferences_pb`, and the quick searches
are `Data`'s; the screens reach them through the `Searches` port. A picked
image is read through `Effects::open_for_read`.

The reader screen reaches the page loaders, the stored reader settings, the
copy of a page for a share and the reading progress through the `Readers` port
of `ehviewer-screens`, which `Services` implements over `Data`, `Loaders`, the
settings file and the effects. A gallery opens from its cached detail page, else from
the summary of its latest visit or of its download, at the stored page: through the archive its download directory holds when there
is one, else through the spider; an archive opens from a path or a content
address, with the passwords saved under `archive_passwds` tried first, and a
password the archive accepts is saved there. The border-cropping switch
reaches the decoder of the running loader. The pixels of a still page go to
the `PageRenderer` the UI gave `Shell::start`, on the decoder's thread as the
decode ends: the UI copies them once into the bitmaps it draws (hardware
bitmaps where the decoder says so), Rust keeps none, and the viewer draws the
page in the frame it finds it ready. A reader that closes stores its page
through `Data::put_read_page` on a background task. The Android adapter hands
the shared copy of a page to other applications as a content address of the
application's file provider.

The gallery detail screen reaches the detail page and its cache, the history,
the preview pages, tag votes and ratings, the download list, the archive export
and the favorite changes through the `Details` port of `ehviewer-screens`, which
`Services` implements over `Data`, the engine, the download manager, the
spider registry and the thumbnail loader. The preview reads and the warming of
previews read the download thread count and `preload_thumb_aggressively` from
the settings file when they run. The favorite button reads the default favorite
slot and changes the status through `Data::modify_favorite`, and removing a
download goes through `Manager::delete_download`. A failed archive export
removes its document through `Effects::delete_document`. The comments screen
reaches every comment, posting, comment votes and the commenter filter through
the `Comments` port, which `Services` implements over `Data` and the engine.

The downloads screen reaches the download list, its labels, the queue commands
and the manager's events through the `Downloads` port, which `Services`
implements over the download `Manager` and its `Library`; the list is prepared
once `Services::initialized` says so. An event of a download whose place in
the list stays the same (its state, time, label, artists and gallery are as
before) changes that card in place, and the screen is drawn again only when a
card changed; any other event reads the list again. The screen reads the grid, sort,
grouping, reading-progress, Japanese-title, recent-label and default-label
settings from the settings file when it shows them.

The gallery action sheet of a long press (gallery list and history) uses the
`Details` port (the download of a gallery, the visit, the favorite slot, note
and change, the stored state of the files box, removing a download) and the
`Downloads` port (the labels and the default label, `start` in a label,
resuming, moving a download, `asks_notifications` from the API level of the
device). A download whose artists are written is reported to the manager's
events as a change, so the downloads screen reads its list again.

The favorites screen reaches the local and cloud favorites, the stored cloud
categories and the batch actions through the `Favorites` port, which `Services`
implements over `Data` (`local_favorites`, `favorites_url`, `favorites`,
`remember_favorites`, `run_favorite_batch`); the category the screen opens
with is read from and written to the settings file.

The history screen reaches the paged history (optionally by title keyword,
through the full-text index), the deletion of one gallery and the clearing of
the history through the `Histories` port, which `Services` implements over
`Data` (`history_first`, `history_after`, `delete_history`, `clear_history`).
The screen reads the page-count, reading-progress and animation settings from
the settings file when it shows them.

The filter page reaches the stored filters through the `Filters` port, which
`Services` implements over `Data` (`filters`, `add_filter`, `toggle_filter`,
`delete_filter`). The my tags and user config pages open the site's pages in the
platform's `WebView` through `WebPages`; the user config page's apply control
runs through `Surface::load_url`. The licenses page reaches the libraries
through the `Libraries` port, which `Services` implements over
`rust/apps/ehviewer/licenses.tsv`, the dependency list `cargo xtask licenses`
writes from `cargo metadata` (`--check` compares it).

## Source layout rules

`cargo xtask layout` enforces these rules; its tests are in `tools/xtask/`.

- Root entries follow an explicit allowlist; unexpected tracked root files or
  directories are rejected.
- Members are exactly `rust/apps/*` and `rust/crates/*`. Each has a `README.md` and
  inherits `[lints] workspace = true`.
- A crate `src/` root holds only `lib.rs` or `main.rs`. Top-level modules are
  directories (`name/mod.rs`); nested leaves are `name.rs`.
- No `#[path]` attribute. Integration tests live in `rust/crates/<name>/tests/`.
- Directory names state their responsibility; `common`, `helpers`, `misc`,
  `shared`, `util` and `utils` are rejected.
- Production lines (before the first `#[cfg(test)]` module) are limited to 600
  per file and 500 per `mod.rs`. Files whose first line starts with
  `// Generated` are exempt; their exporters check them.
- Directories under `rust/` and `client/` hold at most 16 direct production
  source files (`.rs`, `.kt`, `.java`, excluding tests, generated outputs, and
  benchmarks).
- `tools/baselines/source-layout.baseline` and `tools/baselines/dir-density.baseline`
  list the only exceptions and are shrink-only.

## Lints

`[workspace.lints]` denies `missing_docs`, `unsafe_code`, `rust_2018_idioms`,
`unused_lifetimes`, Clippy `all` and `pedantic`. See [style](style.md).

## Evidence lanes

Lanes under `tools/parity/` bind sources by path and hash. The original
application's files are read from commit `11c2e80c3` through
`tools/parity/tools/original.py`. Std-only lanes (secure-text, jvm-utf8,
database-schema) compile owner sources with rustc through a harness rlib that
carries the real crate name. The datastore-serializer lane runs a JVM oracle
whose corpus the preferences tests replay. Moving a bound source rebinds its
lane in the same commit.
