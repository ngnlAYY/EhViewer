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
  `Loaders`, the settings read at startup (`Startup`) and the schedule of the
  daily event check (`DailyCheck`, data only). Starting follows one order:
  directories and the database file, the settings file, the cookie store, the
  transport and engine, the `EhDatabase` writer (opened and migrated by
  `ehviewer-storage`), the data services, the download location, the library
  (restoring the download list from the database), the read and metadata caches,
  the registry, the queue and the loaders; the scratch directory is emptied
  last. A step that fails is a typed `services::Error` whose text carries no
  paths, values or cookies. The directories are `Layout`: `databases/eh.db`,
  `files/datastore/<application id>_preferences.preferences_pb`,
  `cache/image_cache`, `cache/spider_info_v2_1` and `cache/temp`.
  - `Host` is the platform port: its `Environment` (directories, Chrome
    version, database platform, display, memory), the cookie store and the
    download location of a `Target`. `Desktop` keeps the files under the
    per-user data directory (`$XDG_DATA_HOME` or `$HOME/.local/share`, then the
    application id), uses a `MemoryJar` and reaches directories only.
    `services::android::Android` (Android only) reads the directories and
    device facts through `ehviewer_android::environment`, keeps cookies in the
    `WebView` jar and reaches a `file` location by path and a `content`
    location through the Storage Access Framework.
  - `Host::started` runs once the services started, with the settings they
    read; `Android` schedules the daily event check there: with
    `request_news` the unique periodic job runs at `request_news_time` (local
    time of day, seconds) while the network is connected, without it the job
    is cancelled.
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
database, unusable settings and unreachable locations. They make no network
request: the one test that opens a gallery routes the site to a closed loopback
port. `python3 -B scripts/build_native.py --abi arm64-v8a` builds this package
(`cargo build --package ehviewer`) and validates exports, ABI headers and the
APK. Nothing is installed or launched. See [README.md](../../README.md).
