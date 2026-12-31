# ehviewer-android

The Android adapters: JNI access and the main-thread queue, application
directories and device facts, the platform TLS verifier's start and the
certificate store, the `WebView` cookie store and sign-in page, document storage
and the download location, the foreground download service, the daily check job,
the platform image decoder, package install, the platform effects and the
activity entries. Rules that need no platform call run on the host.

Depends on `ehviewer-domain`, `-download`, `-i18n`, `-locks`, `-net`, `-reader`,
`-screen-rules`, `-signin` and `-spider`, and on Android also on
`ehviewer-data`, `-effects`, `-http` and `-updater`.

## Modules

- `runtime`, `framework`, `environment`, `threads`, `trust`: the JVM and the
  application `Context`, the platform calls several modules share, device facts,
  thread priority, the start of the platform TLS verifier and the certificates
  of `AndroidCAStore`.
- `documents`, `saf`, `location`, `provider`: document stores as the spider's
  and the download manager's directories, the Storage Access Framework, the
  download location and the file provider's addresses.
  A document opened for writing keeps its `ParcelFileDescriptor`, which is closed
  after the file, with an error for the provider when a write failed.
- `cookies`, `webview`, `images`, `effects`, `install`: the `WebView` cookie
  jar and sign-in page, the decoder of HEIC, HEIF and AVIF, the `Effects` port
  and the package installer.
- `request_key`: the activity result registry key of a picker or permission
  request, which no other process's request has.
- `biometric`: whether a status of the platform's biometric query decides that
  the device can authenticate.
- `proxy`: the system's HTTP proxy from the platform's `ProxySelector`, asked
  for each connection, PAC and the exclusion list included; no proxy
  authentication.
- `entry`, `service`, `daily`, `detached`: activity intents and shortcuts, the
  download service and its notifications (texts from the `ehviewer-i18n`
  catalog), the daily check work, and work that outlives its caller.

## Checks

Host tests cover the entry, document, location, provider, service, daily,
image, web view event, request key, biometric status and proxy answer rules against in-memory or recording implementations.
The modules that call the platform build for Android only.
