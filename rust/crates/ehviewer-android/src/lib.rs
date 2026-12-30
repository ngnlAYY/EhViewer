//! Android platform adapter for the full Rust application.
//!
//! The platform-independent rules run on every target and are tested on the
//! host; the code that calls the platform is `cfg(target_os = "android")` and is
//! exempt from host coverage.

pub mod biometric;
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
#[cfg(target_os = "android")]
mod framework;
pub mod images;
#[cfg(target_os = "android")]
pub mod install;
pub mod location;
pub mod provider;
pub mod proxy;
pub mod request_key;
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
