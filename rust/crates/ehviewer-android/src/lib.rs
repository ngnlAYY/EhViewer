//! Android platform adapter for the full Rust application.
//!
//! The document, location, entry and service rules run on every target and are
//! tested on the host; the modules that call the platform are `cfg(target_os =
//! "android")` and are exempt from host coverage.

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
