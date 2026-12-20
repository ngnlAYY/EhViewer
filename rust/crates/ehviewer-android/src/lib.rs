//! Android platform adapter for the full Rust application.
//!
//! The document, location and record rules run on every target and are tested
//! on the host; the modules that call the platform are `cfg(target_os =
//! "android")`. Host coverage percentages never measure those; device IME,
//! lifecycle, TLS, cookie and storage gates remain separate.
//!
//! - `entry` reads the intents the activities receive as typed entries and
//!   queues them for the screens.
//! - `documents` turns a document store into the spider's `Directory` and
//!   `Downloads` and the download manager's `Location`.
//! - `images` is the reader's platform decoder for HEIC, HEIF and AVIF.
//! - `location` chooses and checks the download location.
//! - `provider` names the addresses of the application's file provider.
//! - `records` keeps the download records in the database.
//! - `runtime` reaches the JVM and the application `Context`.
//! - `environment` reads the application's directories and the device's facts.
//! - `trust` gives TLS the platform's trust store.
//! - `cookies` is the `WebView` cookie manager behind the cookie jar.
//! - `detached` runs work that finishes although its caller stops waiting.
//! - `saf` is the Storage Access Framework behind the document store and the
//!   location grants.
//! - `daily` is the daily check of the event pane as background work: its
//!   rules run on every target, its platform calls on Android.
//! - `webview` is the sign-in page's `WebView`, owned by the activity: its
//!   event routing runs on every target, its platform calls on Android.
//! - `effects` is the platform effects the screens request (clipboard, share,
//!   browser, settings, pickers, permissions, biometric prompt, window and
//!   language) over JNI, Android only.
//! - `install` is the platform calls of the package install, Android only.
//! - `service` is the foreground service of the downloads: its rules run on
//!   every target, its platform calls on Android.
//! - `threads` gives a native thread the priority of an ordinary application
//!   thread, Android only.

#[cfg(target_os = "android")]
pub mod cookies;
pub mod daily;
pub mod detached;
pub mod documents;
#[cfg(target_os = "android")]
pub mod effects;
pub mod entry;
#[cfg(target_os = "android")]
pub mod environment;
pub mod images;
#[cfg(target_os = "android")]
pub mod install;
pub mod location;
pub mod provider;
pub mod records;
#[cfg(target_os = "android")]
pub mod runtime;
#[cfg(target_os = "android")]
pub mod saf;
pub mod service;
#[cfg(target_os = "android")]
pub mod threads;
#[cfg(target_os = "android")]
pub mod trust;
pub mod webview;
