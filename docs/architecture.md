# Architecture

The repository is one Cargo workspace: the EhViewer Rust application under a
Compose Multiplatform UI.

## Principles

- **The application is Rust.** Navigation, screen state, networking, persistence,
  settings, downloads, background work, codecs and archives are Rust. Kotlin and
  Java hold the UI and thin platform glue.
- **Android first, then iOS.** There is no desktop target and no JVM in the
  product: the Kotlin runs on ART and on Kotlin/Native. Only the Gradle build
  needs a JDK.
- **The original is the reference.** The UI follows the original EhViewer Android
  application closely ([UI contract](ui-parity.md)) and is written fresh, not
  ported. The original's sources, resources and screenshots are read from commit
  `11c2e80c3`, never from the working tree.
- **Screen logic is typed.** State is a public struct its caller owns, an action an
  enum whose variants carry the data they need, and a step
  `fn update(&mut self, action: Action) -> Vec<Effect>` beside
  `fn view(&self) -> View`. Effects say what the platform must do; the logic does
  none of it.
- **Input is checked where it enters.** That holds for values from the network,
  files, users and the platform. Between crates there is no serialization: Serde
  serves real JSON, HTML and file formats.
- **Nothing pretends.** No unimplemented function reports success. A data upgrade
  needs copied fixtures, a transactional migration and recovery tests.
- **Secrets stay out of errors and logs**: credentials, tokens and candidate URLs.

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
`MainActivity`, the application class that hands uncaught exceptions to Rust for
the crash report, and the Java platform classes whose natives Rust registers (the
download service, the daily check worker, the `WebView` clients, the effects'
results, the shortcuts activity). The iOS targets are declared in `client/shared`; they
build on macOS only.

Kotlin renders view data and sends inputs; it holds no business logic. The
boundary to Rust is the `ffi` module of `rust/apps/ehviewer`: a typed snapshot
per change, inputs as calls and a callback interface that says a snapshot
changed. `libehviewer.so` is the one Rust library of the process; it holds
the services, the JNI natives and the UniFFI surface. Beside it the APK carries
only JNA's `libjnidispatch.so` and AndroidX's `libandroidx.graphics.path.so`. The surface is the
navigator and the application root: it starts the services and the navigator,
and its snapshot holds the back stack (each entry's id and typed destination),
the drawer with its labels from `ehviewer-i18n` in the device's locale and the
root's state; the inputs are the drawer, Back, intents, the saved stack and
the locale, and a listener says when the snapshot or an entry's view data
changed; `Appearance` gives the settings the theme takes (dark mode, black dark
theme, harmonized category colors), and rows carry their category badge with its
color from `ehviewer_domain::gallery_rules`.

### Screen surfaces

A screen's surface is one `uniffi::Object` handle for each entry of the back stack,
found by the entry's id, which is never reused. `snapshot()` returns a record built
from the model's view data, each input is a method, and `entry_changed(entry)` tells
Kotlin to read it again. What several screens have (the long-press actions, the
search bar, the account button) has handles of its own.

- Rust pumps the models after an input and when something for them arrives, never on
  a timer.
- Kotlin reads a screen's first snapshot where the screen enters the composition and
  every later one on the default dispatcher.
- A long list crosses as the rows that changed since the revision Kotlin holds
  (`RowPatch`).
- The saved stack is a typed record of destinations that Kotlin keeps in the
  platform's saved state.
- A screen hands its notices to Rust, which queues them with the shell's own; the
  application root shows them in its one snackbar host.

### Pixels

An image crosses the boundary as decoded pixels, once and never per frame. The core
fetches, caches on disk and decodes every image, so its codecs and their limits also
serve a downloaded gallery, an archive entry and a second platform.

- Thumbnails: `Shell::images()` lends the premultiplied RGBA by its address until the
  call returns. The UI builds its bitmap inside the call and keeps it in a memory
  cache of the size Rust reports.
- Reader pages: a still page goes to the UI's `PageRenderer` on the decoder's thread,
  a tall one as strips of at most 4096 rows. An animation, and a page the renderer
  does not take, stays in Rust, pinned while the viewer draws it. Zoom and pan are a
  transform of the viewer.

### Bindings and the native build

`gobley-uniffi-bindgen` writes the bindings for Android (JNA) and Kotlin/Native from
a host build of the library, whose metadata is the same on every target; nothing
generated is checked in. It pins `uniffi_bindgen` 0.29.4, so `uniffi` stays at that
version. The build installs it with its own lockfile into `.gradle/uniffi-bindgen/`:
as a member of the workspace it would bring the dependencies of a tool that never
ships into `Cargo.lock` and the licenses list.

The tasks that run Cargo are typed tasks of `gradle/build-logic`; no third-party
Gradle plugin runs it. `client/android` is a module of its own because AGP 9 does not
combine `com.android.application` with `kotlin.multiplatform`. The iOS targets have
not been built.

### Platform `WebView`

The `WebView` of the sign-in page (`WebViewSignInScreen`) and of the site
pages (`SitePageScreen`), in `client/shared/.../ui`, and its cookies are the
Rust adapter's; Compose gives the view its window area, below the top bar and
apply action it draws on a site page. The view lies above the composition, so
Compose gives it an empty area, which hides it, while the application lock
covers the window and once its screen leaves the composition.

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
table and hold no rules, and those that draw have Roborazzi baselines under
`client/android/src/test/screenshots`. The application ships Material's core icon set;
an extended icon is drawn in `EhIcons`, because the extended set adds thousands of
classes to the APK. The category chip harmonizes the Rust badge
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
│   ├── vendor/           patched libwebp-sys, zip, lzma-rust2, sevenz-rust2
│   └── test_data/        offline fixtures several crates share
├── build.gradle.kts, settings.gradle.kts, gradle/, gradlew   the Gradle build and build-logic
├── client/
│   ├── shared/           Kotlin Multiplatform library: Compose UI and generated bindings
│   └── android/          Android application module: manifest, resources, activity, platform classes
├── tools/
│   ├── parity/           evidence lanes bound to the original application
│   └── xtask/            workspace gates and JVM parity runners (`cargo xtask`)
├── docs/                 this guide; translations (i18n/), README pictures (images/)
└── build/, target/       ignored outputs
```

## Packages

| Package | Responsibility | Workspace dependencies |
| --- | --- | --- |
| [rust/apps/ehviewer](../rust/apps/ehviewer/README.md) | Composition root: application services, the `ffi` surface of the UI, Android entry, adapter injection | android, http, engine, data, spider, download, reader, image, thumbnail, updater, storage, preferences, database, net, effects, screens, domain, i18n, locks, screen-rules, signin |
| [ehviewer-android](../rust/crates/ehviewer-android/README.md) | Android adapters: JNI access and the main-thread queue, application directories and device facts, the platform TLS verifier's start and the certificate store, WebView cookie manager and sign-in page, document storage and download location, the foreground download service, the platform image decoder, the package install calls, the platform effects | signin, http, net, data, image, spider, download, updater, effects, i18n, screen-rules, domain, locks |
| [ehviewer-i18n](../rust/crates/ehviewer-i18n/README.md) | The string catalog: typed keys for every string and plural of the application, the resources of every shipped locale compiled as Android compiles them, formatting, CLDR plural rules and locale resolution, independent of any UI toolkit | none |
| [ehviewer-effects](../rust/crates/ehviewer-effects/README.md) | The platform effects the screens request: the `Effects` port, its events, and the rules the implementations share | domain, locks |
| [ehviewer-screen-rules](../rust/crates/ehviewer-screen-rules/README.md) | Stateless screen decision rules and shell state machines (`shell`, `lists`, `gallery`, `settings`) | domain |
| [ehviewer-screens](../rust/crates/ehviewer-screens/README.md) | The screen models: the back stack over the shell, each screen's work scope, the platform's answers routed by ticket, saved state, the application root (sign-in gate, drawer, URL prompt), the sign-in, `WebView` sign-in, gallery list (with its search bar, search filter and quick searches), image search, gallery detail (with its torrent and archive lists), gallery comments, progress, reader, downloads, favorites, history and settings screens (with the filter, my tags, user config and licenses pages), independent of any UI toolkit | domain, screen-rules, net, effects, i18n, image, reader, signin, thumbnail, download |
| [ehviewer-signin](../rust/crates/ehviewer-signin/README.md) | Sign-in reducer and the `WebView` sign-in page | net, screen-rules |
| [ehviewer-database](../rust/crates/ehviewer-database/README.md) | Room schema descriptors, open delegates, migrations | none |
| [ehviewer-storage](../rust/crates/ehviewer-storage/README.md) | Bundled SQLite access to Room databases | database, domain |
| [ehviewer-preferences](../rust/crates/ehviewer-preferences/README.md) | DataStore codec, single-process file store, JVM UTF-8 | locks |
| [ehviewer-domain](../rust/crates/ehviewer-domain/README.md) | Core domain rules and shared contracts (catalog, gallery, downloads, files, lists, reader, search) | none |
| [ehviewer-net](../rust/crates/ehviewer-net/README.md) | URL shapes, requests, HTML/JSON parsing, cookies, HTTP decisions | domain |
| [ehviewer-http](../rust/crates/ehviewer-http/README.md) | HTTP transport: runs `ehviewer-net` request plans with cookies, default headers, timeouts and engine decisions | net, domain, locks |
| [ehviewer-engine](../rust/crates/ehviewer-engine/README.md) | Site operations: plan, send, decide, parse; typed pages or errors | domain, net, http, i18n, locks |
| [ehviewer-data](../rust/crates/ehviewer-data/README.md) | Data services around the engine: list filtering and enrichment, history, local favorites, favorite status events, quick searches, recorded searches, remembered screen state, known gallery versions and the paced check for newer ones, event notices, the daily check's schedule, the session controller (sign-in, guest mode, sign-out, profile) | domain, net, engine, storage, preferences, locks |
| [ehviewer-spider](../rust/crates/ehviewer-spider/README.md) | The per-gallery page fetcher: queue, workers, page tokens, image downloads, download directory and read cache | domain, net, http, engine, i18n, locks |
| [ehviewer-reader](../rust/crates/ehviewer-reader/README.md) | Reader page loaders over the spider and over archives: page states, preload window, decoded-image cache | domain, spider, archive, image, locks |
| [ehviewer-thumbnail](../rust/crates/ehviewer-thumbnail/README.md) | The thumbnail and image loader: typed requests, disk cache, network fetch, downloaded thumbnails, decoding | domain, net, http, engine, spider, image, locks |
| [ehviewer-download](../rust/crates/ehviewer-download/README.md) | The download manager: list and labels, queue states, concurrency, restore, listener events, notification and service decisions as data, CBZ archive and export | domain, net, engine, storage, preferences, spider, archive, locks |
| [ehviewer-updater](../rust/crates/ehviewer-updater/README.md) | The application updater: release check and interval, package download and staging, APK identity check, install intent and permission steps as data | domain, net, http, engine, archive, preferences |
| [ehviewer-archive](../rust/crates/ehviewer-archive/README.md) | CBZ writing and validation, bounded ZIP, 7z, RAR and TAR reading | codec-limits, locks |
| [ehviewer-image](../rust/crates/ehviewer-image/README.md) | Image decoding: every format of a page or thumbnail, the two renditions of a page, border crop, color profiles, animations, and the picture a renderer draws | domain, locks |
| [ehviewer-codec-limits](../rust/crates/ehviewer-codec-limits/README.md) | Thread-scoped allocation limits for codec input | none |
| [ehviewer-locks](../rust/crates/ehviewer-locks/README.md) | `Mutex` locking that keeps the value after a holder panicked (`Locked::locked`) | none |
| [ehviewer-testing](../rust/crates/ehviewer-testing/README.md) | What the tests share: a loopback HTTP/1.1 server, a fake gallery site, scratch directories; a development dependency only | none |

## Dependency direction

The table above lists each package's workspace dependencies; it follows the
`Cargo.toml` files. `ehviewer-testing` is a development dependency only.

- Logic crates depend on no UI toolkit or platform API.
- Platform crates implement ports and only the application composes them.
- Only `rust/apps/ehviewer` depends on UniFFI and installs a logger
  (`android_logger`); libraries log through the `log` facade. No crate depends on
  an application.
- Each rule has one owner crate. Callers use its typed API.
- A third-party crate two or more members use is pinned once in
  `[workspace.dependencies]`.

New features add ports beside the crate that owns the logic, adapters in a
platform or storage crate, and wiring only in `rust/apps/ehviewer`. A new crate
exists only for an implemented responsibility.

## Composition root

`rust/apps/ehviewer/src/services` is the one place that builds the
application's services (see its [README](../rust/apps/ehviewer/README.md)).
`Services::start` runs once per process, before any screen, and returns one
`Services` value; the process-wide holder (`process()`) hands the same
`Services` to the shell's `ffi` surface, the download service and the daily
check worker, whichever starts the process. Everything platform-specific enters
through the `Host` port: the application directories, the cookie store (the
`WebView` jar on Android, an in-memory jar on the host) and the download
location (a document tree or path on Android, a directory on the host), which
can change while the download manager runs, and the device log. Libraries
receive their collaborators by constructor and never reach for a global; the
services own the database files, the settings file and the caches below the
host's directories. One settings handle serves `Data`, `Library` and the
startup steps. The engine hands the body of a response that fails to parse to a
sink the services set, which writes it into the host's `parse_error` directory
while `save_parse_error_body` is on. `start` returns after the repairs, the
database, the library, the loaders and the thumbnail loader exist; the session
restore, the tag dictionary refresh, the download metadata read, the trimming
of the report directories, the scratch clean-up and the daily event check run
in background tasks on the services' runtime. One store of known gallery
versions (`ehviewer-data`) is the engine's sink, it names the earlier versions
of a download to the library, which gives the spider their stored pages, and a
task of the same runtime deletes the earlier downloads the user chose to
replace. `Services::judgements` tells the screens whether a newer version can
take pages from those downloads (`ehviewer-download::update`), reading missing
page tokens through the spider at the pace of the version checks. The
downloads and the detail screen share one update dialog
(`ehviewer-screens::gallery_update`), which judges every page and starts the
newer version's download as the download button does; its Compose components
are in `client/shared`'s `component/gallery`, and its inputs reach Rust through
the `EntryUpdate` object of the entry. The host also supplies
the time zone, the platform image decoder, the download service attachment and
the scheduler of the daily check (`Changes::request_news` reschedules or
cancels its job when the settings change; `ehviewer-data` plans the day's
schedule for the Android scheduler and the host alike), and the platform effects
the screens request (`Services::effects`; the answers that wait for the user
are read once with `Services::take_events`), and the crash handler (panic hook
and log switch) is installed by the services; the Android application class
hands uncaught Java exceptions to it through `record_crash`.

The session is one `SessionController` of `ehviewer-data` (`Services::session`)
over a `SessionStore` that `services::session` implements with the settings file
and the host's `Identity` (the identity cookies, their removal and their
flush). Restore, sign-in, guest mode, sign-out and the profile refresh all go
through it.

The screens reach the services only through the ports of `ehviewer-screens`
(`Account`, `Lists`, `Searches`, `Details`, `Comments`, `Readers`, `Downloads`,
`Favorites`, `Histories`, `Versions`, `Configuration`, `Filters`, `WebPages`,
`Libraries`), which `Services` implements. The pixels of a still reader page go
to the `PageRenderer` the UI gives `Shell::start`, and Rust keeps none. A large
page is decoded with what the viewer draws at rest, in the viewport the UI
tells its `Reader`, and laid out at its full size; a zoomed viewer borrows the
full image with `Reader::page_sharper`, which nothing caches. The
licenses page shows `rust/apps/ehviewer/licenses.tsv`, the dependency list
`cargo xtask licenses` writes: the crates `cargo tree` links for
`aarch64-linux-android`, procedural macros left out, with their licenses and
web pages from `cargo metadata`. It also writes their license texts and copies
of `LICENSE` and `NOTICE` into the APK's resources (`--check` compares them).

## Source layout rules

`cargo xtask layout` enforces these rules; its tests are in `tools/xtask/`.

- Root entries follow an explicit allowlist; unexpected tracked root files or
  directories are rejected.
- Members are exactly `rust/apps/*` and `rust/crates/*`. Each has a `README.md` and
  inherits `[lints] workspace = true`.
- A crate `src/` root holds only `lib.rs` or `main.rs`. Top-level modules are
  directories (`name/mod.rs`); nested leaves are `name.rs`.
- No `#[path]` attribute. Integration tests live in the `tests/` directory of
  their package.
- Directory names inside a Rust package state their responsibility; `common`,
  `helpers`, `misc`, `shared`, `util` and `utils` are rejected.
- Production lines (before the first `#[cfg(test)]` module) of a member's Rust
  files are limited to 600 per file and 500 per `mod.rs`. Files whose first line starts with
  `// Generated` are exempt; their exporters check them.
- Directories under `rust/apps/`, `rust/crates/` and `client/` hold at most 16 direct production
  source files (`.rs`, `.kt`, `.java`, excluding tests, generated outputs, and
  benchmarks).
- The limits have no exceptions.

## Evidence lanes

Lanes under `tools/parity/` bind sources by path and hash. The original
application's files are read from commit `11c2e80c3` through
`tools/parity/tools/original.py`. The database-schema lane compiles the owner
module with rustc through a harness rlib that carries the real crate name. The
jvm-utf8 and datastore-serializer lanes run JVM oracles whose corpora the
preferences tests replay. Moving a bound source rebinds its lane in the same
commit.
