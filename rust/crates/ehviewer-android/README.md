# ehviewer-android

Android platform bindings, JNI bridges, SAF document storage, WorkManager
scheduling, WebView sign-in, and download-service wiring. Pure decision rules
live in the `domain` and `service` modules so they run in host tests.

Depends on `ehviewer-domain`, `ehviewer-screen-rules`, `ehviewer-effects`,
`ehviewer-net`, `ehviewer-data`, `ehviewer-http`, `ehviewer-image`,
`ehviewer-reader`, `ehviewer-spider`, `ehviewer-storage`, and
`ehviewer-preferences`.

## Modules

- `runtime`, `environment`, `location`, `provider`, `records`, `trust`:
  application runtime handles, device facts, SAF/file location adapters,
  process provider state, and TLS trust integration.
- `cookies`, `detached`, `documents`, `saf`, `entry`: JNI cookie import,
  detached media opening, `DocumentsContract`/SAF tree and archive operations,
  and intent/deep-link entry handling.
- `daily`, `install`, `service`, `webview`, `effects`, `images`: WorkManager
  daily notification job, APK install prompts, foreground download service
  notification rules, WebView sign-in bridge, `Effects` port, and bitmap
  decoding calls.

## Checks

Host tests (`cargo test -p ehviewer-android`) verify intent/entry rules, daily
check scheduling, service notification formatting, cookie sync, and SAF/image
helpers against fake platform implementations. Android compilation and lints
are checked with `aarch64-linux-android` Clippy.
