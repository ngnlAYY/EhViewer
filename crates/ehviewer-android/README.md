# ehviewer-android

Android platform adapters. The modules that call the platform are
`cfg(target_os = "android")`; the storage rules (`documents`, `location`,
`records`) build on every target and run in host tests.

## Modules

- `ime`: `AndroidIme`, the SDK editor bridge on winit's `GameActivity` raw
  text hook, driven by `ehviewer_text_input::ime::Session`. Implements
  `ehviewer_ui::diagnostics::ImeProbe` for the diagnostic page only.
- `runtime`: `install` stores the `Runtime` once at startup: the application
  `Context` and its class loader as global references, and the main-thread
  queue of the `AndroidApp`. `Runtime::with_env` runs a closure on any thread
  attached to the JVM; `Error` is a failed JNI call.
- `trust`: `initialize` hands the runtime to `rustls-platform-verifier`, so
  TLS chains are checked by the Android trust manager. It runs once, before the
  first connection; `apps/ehviewer` calls it at startup.
- `cookies`: `WebViewCookies`, `ehviewer_http::CookieManager` over
  `android.webkit.CookieManager` (`getCookie`, `setCookie`, `flush`,
  `removeAllCookies`), and `WebViewJar`, the `ManagedJar` over it. A removal
  starts on the main thread and resolves when the platform callback arrives:
  `CookieCompletion`, a Java class of the APK, calls back into Rust through
  one registered native method. Cookie text is never logged.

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
  `mime_type` picks the type a created file is given from its extension.
- `location`: `Location` is a plain directory or a granted tree.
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
  `downloads` builds the `Downloads` of a `Location`.

The Java classes of the verifier (`org.rustls.platformverifier`) and
`CookieCompletion` are in the APK's DEX; `scripts/build_native.py` checks
them.

## Dependencies

`ehviewer-domain`, `ehviewer-spider`, `ehviewer-storage` and `log` on every
target; on Android also `egui`, `winit` (vendored, `android-game-activity`),
`ehviewer-http`, `ehviewer-text-input`, `ehviewer-ui`, `jni` 0.22,
`rustls-platform-verifier` and `tokio` (`sync`).

## Gates

Android Clippy for aarch64, x86_64 and armv7 with all targets. Its one test is
compiled for Android but not run on the host. Callback/SDK effect execution and
device behavior are not covered by host coverage; the cookie rules run in
`ehviewer-http` against an in-memory manager, and the storage rules run in
host tests against an in-memory document store, the file system in temporary
directories and a temporary database. The `saf` files are exempt from the
coverage gate.
