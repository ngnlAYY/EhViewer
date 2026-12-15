# ehviewer-android

Android platform adapters. The modules that call the platform are
`cfg(target_os = "android")`; the storage rules (`documents`, `location`,
`records`) build on every target and run in host tests.

## Modules

- `ime`: `AndroidIme`, the SDK editor bridge on winit's `GameActivity` raw
  text hook, driven by `ehviewer_text_input::ime::Session`. Implements
  `ehviewer_ui::diagnostics::ImeProbe` for the diagnostic page only.
- `environment`: `read` returns the application's files, cache and external
  files and cache directories (the external ones only while the storage is
  mounted), the primary shared storage directory and the application's cache
  directory of every mounted volume, the package (name, version name and code), the `android.os.Build`
  fields and the device's facts: the `WebView` version (read through
  androidx.webkit `WebViewCompat.getCurrentWebViewPackage`, which works from
  API 23), API level, display size, heap and RAM sizes, low-RAM flag,
  file-system block size and default locale. `offset_seconds` is the offset
  of the platform default time zone at an instant, daylight saving included.
- `runtime`: `install` stores the `Runtime` once at startup: the application
  `Context` and its class loader as global references, and the main-thread
  queue of the `AndroidApp`. `install_context` stores it from a `Context`
  alone, for a process the job scheduler starts without an activity; `install`
  then adds the queue, and a job that needs the main thread before that is
  dropped and logged. `Runtime::with_env` runs a closure on any thread
  attached to the JVM, `Runtime::load_class` loads an application class by
  name; `Error` is a failed JNI call.
- `trust`: `initialize` hands the runtime to `rustls-platform-verifier`, so
  TLS chains are checked by the Android trust manager. It runs once, before the
  first connection; `apps/ehviewer` calls it at startup.
- `cookies`: `WebViewCookies`, `ehviewer_http::CookieManager` over
  `android.webkit.CookieManager` (`getCookie`, `setCookie`, `flush`,
  `removeAllCookies`), and `WebViewJar`, the `ManagedJar` over it. A removal
  starts on the main thread and resolves when the platform callback arrives:
  `CookieCompletion`, a Java class of the APK, calls back into Rust through
  one registered native method. The removal and the flush that follows it run
  on their own task, so they finish when the caller stops waiting. Cookie text
  is never logged.
- `detached`: `run_to_completion` runs work on its own Tokio task and waits
  for it; dropping the wait does not stop the work, and a panic of the work
  reaches the caller (host-tested).

- `webview`: the sign-in page's `WebView`. `Listeners` routes the page events
  of each `WebView` to its sink by token and drops a report for a removed
  token (host-tested). On Android, `AndroidSurface` is
  `ehviewer_signin::web_page::Surface`: every call is queued on the main
  thread, which creates the `WebView` with the activity as its context, sets
  the settings (zoom controls, JavaScript, `User-Agent`), the
  `WebViewClient` and `WebChromeClient`, loads the URL and adds it to the
  activity's content over the native surface as a `FrameLayout` child whose
  margins are the area's top-left corner; it moves it by new layout
  parameters, goes back, and removes and destroys it. `WebPageClient` (page
  started, finished, history, main-frame error) and `WebPageProgress`, Java
  classes of the APK, report through registered native methods with the token
  of the sink. `JarCookies` is `ehviewer_signin::web_page::Cookies` over the
  `WebViewJar`. `Runtime::with_activity` runs a call with the main
  activity.
- `images`: `PlatformImages`, the reader's `PlatformDecoder` for HEIC, HEIF
  (API 28) and AVIF (API 31) over a `BitmapDecoder`: a format above the
  device's API level is `Error::PlatformRequired`, a platform failure is
  `Corrupt` or `OutOfMemory`, and the pixels are premultiplied RGBA. On
  Android `android_images` is the `BitmapDecoder` over
  `android.graphics.ImageDecoder`: the bytes become a heap `ByteBuffer`,
  `ImageDecoder.createSource` and `decodeBitmap` run with `ImageTarget`, a
  Java class of the APK, as the `OnHeaderDecodedListener` (software
  allocator, immutable, premultiplied, sRGB, the sample size `target_edge`
  asks for, no setter exists outside the listener), a bitmap that is not
  `ARGB_8888` is copied to it, `copyPixelsToBuffer` fills the array that
  becomes the RGBA buffer, and the bitmap is recycled.
- `entry`: the entry points of the application. `Received` holds the facts of
  one intent (action, data URI with scheme and path, MIME type, text and
  stream extras, the clear extra) and `Received::entry` makes the `Entry`: an
  `Entry::Shell` of the shell's `Intent` (a `file` view opens the reader on
  its path, a `content` view on its URI text, any other view is a site link, a
  `text/plain` send is a link or a keyword, an `image/*` send an image
  search, the download notification's action opens the downloads) or an
  `Entry::Shortcut` (`Shortcut::StartAll` and `StopAll`, the actions
  `start_all` and `stop_all`, each with its download service `command`).
  No other intent, nor one without the data, text or stream its action needs,
  makes an entry. `SiteLinks` (`ehviewer-net`) implements the shell's `Links` with the
  gallery-list, detail and page grammars; a list is the `GalleryListUrlState`
  the list screen opens with. `image_hash` is the SHA-1 the site searches a
  shared image by, read from a `file` URI through a file store and from any
  other URI through a content store. `Entries` holds the entries that wait for
  the screens, four at most with the oldest dropped first, and `take` hands them
  over. `apply_shortcuts` takes the waiting shortcuts instead and passes the
  download command of each to a function, so a shortcut never reaches a screen. A `content` archive is read with the access its intent grants; no
  persistable grant is taken. On Android, `install` registers the native
  `received(Intent)` of the Java classes `BootstrapActivity` and
  `ShortcutsActivity`, queues the intent the main activity holds, and returns the
  queue (`entries` returns it later). `BootstrapActivity` passes its launch
  intent (not a restored activity's) and every new intent; `ShortcutsActivity`
  passes its intent and finishes, and starts the main activity with the same
  action when Rust has no queue yet. After every intent, and when the
  application calls `apply_shortcuts` once its services are up, the waiting
  shortcuts start their commands through the controller of the download
  service (`service::controller`); without a controller they keep waiting.
- `documents`: `DocumentStore`, the documents of one platform store
  (children, create, rename, delete, reader, writer), with `FileStore` over
  plain paths. `DocumentDirectory` is the spider's `Directory` over one
  directory document: names are one path component, a lookup lists the
  directory once and remembers the entries, a rename replaces the target, a
  rename or delete the provider reports as failed is judged by the listing,
  and a delete of a missing name succeeds. `DocumentDownloads` is the
  spider's `Downloads` under a root directory document: the directory is
  named by the stored name, else `<gid>-<title>` made safe for FAT, and the
  name is stored once the directory exists. Artists go to `DownloadRecords`.
  `DocumentLocation` is the download manager's `Location` under a root
  directory document (its `root` is that document when it is a directory): a directory is the child directory of that name, created
  on request, and removal deletes it with its content.
  `mime_type` picks the type a created file is given from its extension.
- `location`: `Location` is a plain directory or a granted tree;
  `location::display::display_path` is the path a document of a granted tree
  is shown as (the primary volume below the external storage directory, any
  other volume below its directory found in an external cache directory);
  `document_of` reads the authority and the document identifier of a document
  URI and `shown` is the text a location is shown as (a `file` path, that path,
  or the URI).
  `choose_tree` takes the persistable grant, checks that the root is a
  directory that accepts a new file and then releases every other grant;
  a tree that fails is not left granted. `choose_directory` creates and
  probes a path. `status` is `Usable`, `PermissionLost` or `Missing`.
  `Permissions` is the grant set.
- `records`: `DatabaseRecords`, `DownloadRecords` over the `EhDatabase`
  writer of `ehviewer-storage`: the `DOWNLOAD_DIRNAME` and
  `DOWNLOAD_ARTISTS` rows.
- `saf`: the Storage Access Framework through JNI. `ContentStore` is the
  `DocumentStore` over `DocumentsContract` and `ContentResolver`
  (`query` of the children, `createDocument`, `renameDocument`,
  `deleteDocument`, `openFileDescriptor` with the descriptor detached into a
  `File`, so a page is written with plain file I/O). `TreePermissions` is
  `Permissions` over `takePersistableUriPermission`,
  `releasePersistableUriPermission` and `getPersistedUriPermissions`.
  `downloads` builds the `Downloads` of a `Location`; `download_location` builds
  its download manager `Location`.

- `provider`: the authority of the application's file provider
  (`<application id>.fileprovider`) and the file a `file:` address names. The
  effects hand a `file:` image (the shared copy of a page) to the chooser and
  the clipboard as the content address `FileProvider.getUriForFile` gives over
  that provider; any other address is passed as it is.
- `install`: the platform calls of the package install, Android only.
  `Installer` answers `canRequestPackageInstalls`, starts the installer
  (`FileProvider.getUriForFile` over the `<application id>.fileprovider`
  authority, an `ACTION_VIEW` intent of type
  `application/vnd.android.package-archive` with `FLAG_ACTIVITY_NEW_TASK` and
  `FLAG_GRANT_READ_URI_PERMISSION`) and opens the settings screen
  `ACTION_MANAGE_UNKNOWN_APP_SOURCES` of `package:<application id>` in a new
  task, and reads the application id. `ehviewer_updater::install::Flow` holds
  the steps of the install; `Request::InstallPackage` of the `effects` runs
  the part that needs no activity result: the installer when the application
  may install packages, otherwise the settings screen and the answer
  `Denied`.
- `effects`: the platform effects of `ehviewer-effects` over JNI, Android
  only. `install(runtime, sink)` registers the native methods of the Java
  classes `EffectResult` and `AuthenticationResult` and returns `Android`, the
  `Effects` implementation; the answers that come later reach the `Sink` as
  events. Clipboard: `ClipData.newPlainText` (with the sensitive extra from
  API 33), `newUri` for an image, and the first item's text with the system's
  URL score from API 31. Intents run on the main activity: the chooser of a
  `send` intent (the stream, the read grant, `setDataAndType`, the chooser
  title from the string resources `share` and `share_image`), a
  `CustomTabsIntent` that shows the title, and the settings screens (open by
  default and application details of `package:<id>`, the internet panel);
  an `ActivityNotFoundException` is `NoHandler`. A queued download is a
  `DownloadManager.Request` for the address, stored below the public
  downloads directory, with the notification visible once it is complete. Pickers and permission
  requests register an `ActivityResultContract` (`OpenDocumentTree`,
  `CreateDocument`, `GetContent`, `PickVisualMedia` of images,
  `RequestPermission`) on the activity's result registry with an
  `EffectResult` callback that unregisters the launcher; a permission that is
  granted answers at once, and notifications need no request below API 33.
  The authentication prompt is `BiometricPrompt` over the main executor with
  weak biometrics or the device credential, answered by
  `AuthenticationResult` (success, or any error, cancel included, as failure);
  support is `BiometricManager.canAuthenticate`. The window runs on the main
  thread: `FLAG_KEEP_SCREEN_ON`, `FLAG_SECURE`, `screenBrightness` of the
  window attributes, `setRequestedOrientation` (the first hold remembers the
  orientation, a release restores it, an equal orientation is not set again)
  and the `WindowInsetsControllerCompat` of the decor view for the bars'
  behavior, visibility and dark status bar content; the visible bars are read
  from `ViewCompat.getRootWindowInsets`. The language is
  `AppCompatDelegate.setApplicationLocales` over `LocaleListCompat` (the empty
  list is the system's language) and its first locale. The media store is
  `ContentResolver.insert` into the external images (`ContentValues` with the
  display name, the date, the type, and the relative path with `IS_PENDING` or
  the path in the application's pictures directory), `update` of `IS_PENDING`, `delete`, and a writable
  descriptor of the address detached into a `File`; `delete_document` is
  `DocumentsContract.deleteDocument`;
  `Environment.getExternalStoragePublicDirectory` is the pictures directory.
  `ConnectivityManager.isActiveNetworkMetered` is the metered query.
- `daily`: the daily check of the event pane as background work. The rules
  build on every target and run in host tests. The periodic job is
  `ehviewer_data::dawn::Schedule`, which `ehviewer-data` plans from its clock.
  `run` runs
  one check through a `Notifier` and maps it to an `Outcome`: a check that
  fails or a pane the platform cannot read is `Retry`, no pane or a posted
  notice is `Success`, and a notice that cannot be posted is logged and
  succeeds. `Notice` is the
  pane's text and its first link; the notification is on channel
  `CHANNEL_ID` (low importance), id `NOTIFICATION_ID`, closes when tapped,
  shows the whole text and opens the link as a view intent. On Android,
  `update(runtime, schedule)` enqueues the unique periodic job
  `WORK_NAME` of a schedule through `WorkManager` with the network-connected
  constraint, replacing an existing job, or cancels it without one; `Notifications` is the
  `Notifier` over `HtmlCompat` (the markup becomes a text with its link
  spans), `NotificationManagerCompat` and `PendingIntentCompat`. The Java
  class `DailyCheckWorker` loads the library and calls the native method
  `run(Context)`, which the application exports; `true` is a success and
  `false` asks the scheduler to retry.
- `service`: the foreground service of the downloads. The rules build on
  every target and run in host tests. `Platform` is the trait of the platform
  calls (channel, post, foreground, cancel, permission, SDK level,
  start and stop); `Adapter` applies each `ehviewer_download::service::Step`
  to it: notification operations pass `Pacer`, one per slot and
  `POST_INTERVAL` with the latest winning, a post needs the user's permission,
  `Keep::Release` stops the service and `Keep::Hold` leaves it running. The
  service takes no wake lock. `Controller` queues the commands the
  screens send (`start`), starts and stops the service, follows the download
  events through the life of one service run (`on_create`, `on_command`,
  `on_destroy`) and posts a waiting notification when its interval ends;
  `on_destroy` posts what waits and releases the lock.
  `notification_permission` says whether the screen layer asks for
  `POST_NOTIFICATIONS` (`Requirement`: not requested below SDK 33, granted,
  or ask). `Request` is the action an intent carries (run the queued
  commands, stop all, clear); `target` maps a notification intent to the
  service or to the downloads screen, an activity intent with
  `OPEN_DOWNLOADS_ACTION` and the extras `GALLERY_ID_EXTRA` and
  `CLEAR_EXTRA`. `render` writes each notification `Text` from string and
  plural resources: byte counts with binary prefixes and one decimal in the
  user's locale, remaining times in the largest unit above one and a half.
  On Android, `install` registers the native methods of the Java class
  `DownloadService` and returns the `AndroidController`; `System` is the
  `Platform` over `NotificationManagerCompat` (channel `<package>.download`,
  low importance), `NotificationCompat.Builder`, `PendingIntent`, and the `Service` instance the class reports.
  The service is a `dataSync` foreground service that returns
  `START_STICKY`; the system restarts it with a null intent.

The Java classes of the verifier (`org.rustls.platformverifier`),
`AuthenticationResult`, `CookieCompletion`, `DailyCheckWorker`,
`DownloadService`, `EffectResult`, `ImageTarget`, `ShortcutsActivity`,
`WebPageClient` and `WebPageProgress` are in the APK's DEX; the merged
manifest carries the biometric library's `USE_BIOMETRIC` and
`USE_FINGERPRINT` permissions; the manifest requests `REQUEST_INSTALL_PACKAGES`, declares the file provider
of the update package (`androidx.core.content.FileProvider`, not exported,
URI grants, paths in `res/xml/filepaths.xml`), the download
service and the job scheduler's `SystemForegroundService` with their permissions
and the `dataSync` foreground service type, the main activity's intent filters
(site links, archives by `file` and `content` URI, text and image shares, the
launcher and leanback entries), the shortcuts resource, the shortcuts activity,
the per-app language list and the application attributes (backup rules, icons,
banner, network security configuration, heap, right-to-left layout, back
callback); the APK exports the worker's native method. `scripts/build_native.py`
checks the compiled manifest, the file provider and its paths, the shortcuts,
the language list and the exported method. The strings and plurals of
the notifications are application resources (`download_service.xml` per
language).

## Dependencies

`ehviewer-data`, `ehviewer-domain`, `ehviewer-download`, `ehviewer-effects`, `ehviewer-net`, `ehviewer-reader`,
`ehviewer-signin`, `ehviewer-spider`, `ehviewer-storage`, `log`, `tokio` (`rt`, `sync`, `time`) and `url`
on every target;
on Android also `egui`, `winit` (vendored, `android-game-activity`),
`ehviewer-http`, `ehviewer-text-input`, `ehviewer-ui`, `ehviewer-updater`, `jni` 0.22 and
`rustls-platform-verifier`.

## Gates

Android Clippy for aarch64, x86_64 and armv7 with all targets; the tests are
compiled for Android but not run on the host. Callback/SDK effect execution and
device behavior are not covered by host coverage; the cookie rules run in
`ehviewer-http` against an in-memory manager, and the storage rules run in
host tests against an in-memory document store, the file system in temporary
directories and a temporary database; the service rules run against a
recording platform and a scripted download service under paused time, and the
`images` rules against a fake `BitmapDecoder`. The `install` file, the `saf` files, the `service`
files that call the platform (`builder`, `native`, `resources`, `system`), the `effects` files (all of them: they only call the platform; the rules they apply are in `ehviewer-effects` and tested there), the
`entry` files `native` and `read`, the `daily` files that call the platform
(`notifier`, `work`) and `images/calls.rs` are exempt from the coverage gate.
The `entry` rules run in host tests against intent facts, the domain shell with
`SiteLinks`, a temporary file and an in-memory document store.
