//! The `EhViewer` application: the services every screen uses, the Android
//! entry and the surface the Compose UI binds.
//!
//! [`services`] builds the database, settings, cookie store, HTTP transport,
//! data services, spider registry, download queue and reader loaders once per
//! process. [`ffi`] is the typed surface Kotlin binds through `UniFFI`: view
//! snapshots, inputs as calls and change notifications.

#[cfg(target_os = "android")]
mod daily_check_worker;
#[cfg(target_os = "android")]
mod entry;
pub mod ffi;
pub mod screens;
pub mod services;

uniffi::setup_scaffolding!();
