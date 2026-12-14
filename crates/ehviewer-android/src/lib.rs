//! Android platform adapter for the full Rust application.
//!
//! Empty on other targets. Host coverage percentages never measure it; device
//! IME, lifecycle and accessibility gates remain separate.

#[cfg(target_os = "android")]
mod ime;

#[cfg(target_os = "android")]
pub use ime::AndroidIme;
