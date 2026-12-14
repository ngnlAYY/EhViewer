# ehviewer (application)

Composition root of the Rust application. It owns process entry and wiring only;
no product or business rule lives here.

| Target | Output | Use |
| --- | --- | --- |
| library `ehviewer` (cdylib + rlib) | `libehviewer.so` | Loaded by the `GameActivity` host in `android/` |
| binary `ehviewer` | desktop executable | Host diagnostics with the same UI |

## Modules

- `services`: `Services::start(&dyn Host)` builds the application's services
  once per process, independent of the UI toolkit, and returns the `Services`
  value the UI layer uses: the `Engine`, the `Data` services, the spider
  `Registry`, the download `Manager` (with its `Library`), the reader
  `Loaders`, the thumbnail `DiskCache` (80 MiB, `cache/thumb`), the
  `TagDatabase`, the shared settings handle (`SharedPreferences`), the
  settings read at startup (`Startup`) and the schedule of the daily event
  check (`DailyCheck`). A step that fails is a typed `services::Error` whose
  text carries no paths, values or cookies.
  - Before `start` returns, in order: the directories and the database file;
    the crash reporter and the panic hook; the settings file with its repairs
    (`repair`: the retired `use_rust_core*` switches are removed, tag
    translations turn on for a Chinese locale until the user chooses, an unset
    recent download label is reset while downloads group by label, an unknown
    default orientation is removed); the startup settings and the log switch
    (`save_crash_log`); the background runtime; the transport and engine
    (routed through `Environment::routes`); the `EhDatabase` writer; the data
    services; the local-time daily plan; the download location and the library
    (restoring the download list); the registry; the queue, with
    `Host::attach_downloads`; the loaders, with `Host::platform_decoder`; the
    thumbnail cache; the tag database.
  - Then `background` runs on the runtime, and `start` does not wait for it.
    First the session restore (`session`: cookies, `has_signed_in`,
    `need_sign_in`, the gallery site, the display name and avatar). Then, at
    the same time: the tag dictionary refresh (`tags`), the download
    preparation (the filter-mode default when labels exist, then
    `Library::read_metadata_from_local`, then `Services::initialized` is
    true), the trimming of the crash and parse-error directories to the ten
    newest files (`cleanup`), the download directory clean-up (the `.nomedia`
    marker follows `media_scan`, then both scratch directories are emptied)
    and the daily event check (`Data::check_dawn`) when `request_news` is on;
    its notices are read with `Services::take_event_notices`.
    `Services::wait_for_background` joins them.
  - `tags`: `TagDatabase` keeps the tag translations. A stored dataset
    younger than a day causes no request; otherwise the checksum is fetched,
    and a changed checksum fetches the dataset, which is staged, parsed and
    renamed into place before it is published. `translation` and `suggest`
    read the published index.
  - `crash`: `install` sets one panic hook that writes
    `crash-<yyyy-MM-dd-HH-mm-ss-SSS>.log` into the `crash` directory with the
    sections `TIME`, `PackageInfo`, `DeviceInfo` (with the memory lines) and
    `CrashInfo`, and then runs the previous hook; `set_enabled` follows the
    `save_crash_log` setting. `LOG` is the process logger switch: it forwards
    to the platform logger at every level for this application's targets and
    from warnings up for other crates while the setting is on, and silences
    the process while it is off. `redact` masks cookie, form and header
    credentials in every message and report.
  - `zone`: `SystemZone`, the host's time zone for the daily schedule and
    the data clock; on Android the platform default zone through JNI.
  - `Host` is the platform port: its `Environment` (directories, external
    files and cache directories, package, build fields, Chrome version,
    database platform, display, memory, host routes), the cookie store, the
    `Identity` of the signed-in session, the time zone, the download location
    of a `Target`, an optional platform image decoder and the attachment of
    the download service. `Desktop` keeps the files under the per-user data
    directory (`$XDG_DATA_HOME` or `$HOME/.local/share`, then the application
    id), uses a `MemoryJar` and reaches directories only.
    `services::android::Android` (Android only) reads the directories and
    device facts through `ehviewer_android::environment`, keeps cookies in the
    `WebView` jar, reaches a `file` location by path and a `content` location
    through the Storage Access Framework, installs the download service with
    the `Manager`, and gives the reader the platform decoder for the device's
    API level.
  - `Host::started` runs once the services started, with the settings they
    read; `Android` schedules the daily event check there: with
    `request_news` the unique periodic job runs at `request_news_time` (local
    time of day, seconds) while the network is connected, without it the job
    is cancelled.
  - `Layout` is `databases/eh.db`,
    `files/datastore/<application id>_preferences.preferences_pb`,
    `cache/image_cache`, `cache/spider_info_v2_1`, `cache/thumb`,
    `cache/temp`, `files/tag-translations`, and below the external
    directories `files/crash`, `files/parse_error` and `cache/temp`.
  - `Target` is the download location the settings name (`image_scheme`,
    `image_authority`, `image_path`, `image_query`, `image_fragment`): none
    selects the default directory, `file` a directory, `content` a document
    tree.
- `bootstrap`: `run(options)` starts eframe, enforces the one-shot runtime
  (`ehviewer_text_input::ime::OneShotRuntime`) and composes
  `ehviewer_ui::diagnostics::NativeApp`. On Android it injects
  `ehviewer_android::AndroidIme` through the `ImeProbe` port. `Shell` adapts
  `NativeApp` to `eframe::App`, starts the services and shows one line that
  says whether they started.
- `bootstrap::android`: `android_main`, the `GameActivity` entry (Android only).
  Before the UI starts it installs the JNI runtime and initializes the platform
  TLS trust of `ehviewer_android`.
- `background` (Android only): the native method `DailyCheckWorker.run(Context)`
  that the job scheduler's worker calls, possibly in a process with no
  activity. It installs the JNI runtime from the context and the platform TLS
  trust, builds the settings file, cookie store, transport, database and
  `Data` it needs (not the download queue, and it leaves the scratch
  directory alone), runs `Data::check_dawn` with the `WebView` session and posts
  the notice through `ehviewer_android::daily`. The result is a success or a
  retry request.
- `main.rs`: desktop entry with a phone-sized Glow window.

This is the only package that depends on eframe, winit's `GameActivity` backend,
the AccessKit Android adapter and `android_logger`.

## Checks

Tests start the services on `Desktop` platforms in temporary directories: a first
start, a second start over the same state, restored downloads, a corrupt
database, unusable settings and unreachable locations, each background step
(repairs, session, tag refresh, trimming, `.nomedia`, scratch directories, the
daily check) and the shared settings handle. The crash handler and the log
switch run in their own test process (`tests/crash.rs`). They make no network
request: sites and the tag dataset are routed to loopback servers or a closed
loopback port. `python3 -B scripts/build_native.py --abi arm64-v8a` builds this package
(`cargo build --package ehviewer`) and validates exports, ABI headers and the
APK. Nothing is installed or launched. See [README.md](../../README.md).
