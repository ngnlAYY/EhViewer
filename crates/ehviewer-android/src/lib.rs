//! Android platform adapter for the full Rust application.
//!
//! Empty on other targets. Host coverage percentages never measure it; device
//! IME, lifecycle, TLS and cookie gates remain separate.
//!
//! - `runtime` reaches the JVM and the application `Context`.
//! - `trust` gives TLS the platform's trust store.
//! - `cookies` is the `WebView` cookie manager behind the cookie jar.

#[cfg(target_os = "android")]
pub mod cookies;
#[cfg(target_os = "android")]
mod ime;
#[cfg(target_os = "android")]
pub mod runtime;
#[cfg(target_os = "android")]
pub mod trust;

#[cfg(target_os = "android")]
pub use ime::AndroidIme;
