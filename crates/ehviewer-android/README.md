# ehviewer-android

Android platform adapters. Every module is `cfg(target_os = "android")`; on the
host this crate is empty.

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

The Java classes of the verifier (`org.rustls.platformverifier`) and
`CookieCompletion` are in the APK's DEX; `scripts/build_native.py` checks
them.

## Dependencies (Android only)

`egui`, `winit` (vendored, `android-game-activity`), `ehviewer-http`,
`ehviewer-text-input`, `ehviewer-ui`, `jni` 0.22, `log`,
`rustls-platform-verifier` and `tokio` (`sync`).

## Gates

Android Clippy for aarch64, x86_64 and armv7 with all targets. Its one test is
compiled for Android but not run on the host. Callback/SDK effect execution and
device behavior are not covered by host coverage; the cookie rules run in
`ehviewer-http` against an in-memory manager.
