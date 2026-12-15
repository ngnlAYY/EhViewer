//! The `EhViewer` application: the services every screen uses, the desktop
//! diagnostics window and the Android entry.
//!
//! [`services`] builds the database, settings, cookie store, HTTP transport,
//! data services, spider registry, download queue and reader loaders once per
//! process. The egui window is a diagnostic page plus one line that reports
//! whether the services started; it holds no product screen.

mod bootstrap;
#[cfg(target_os = "android")]
mod daily_check_worker;
pub mod screens;
pub mod services;

pub use bootstrap::run;
