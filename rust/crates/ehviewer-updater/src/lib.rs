//! The application updater.
//!
//! - `check` finds a newer release (or CI build) of the installed
//!   application on the update server, at most once per configured interval.
//! - `download` stages the package, extracts an update ZIP and publishes the
//!   APK only when it declares the running application's id.
//! - `install` is the install of the downloaded package as data: the
//!   file-provider intent and the steps of the permission to install packages.
//! - `settings` reads and writes the update preferences.
//!
//! The server, its releases and the installed build are configuration
//! ([`Endpoint`], [`Installed`]); nothing here contacts a fixed address.

mod check;
pub mod download;
mod error;
pub mod install;
mod installed;
mod release;
mod settings;
mod source;
mod updater;

#[cfg(test)]
mod testing;

pub use error::Error;
pub use installed::Installed;
pub use release::Release;
pub use settings::{DEFAULT_INTERVAL_DAYS, DEFAULT_TIMEOUT_SPEED_LEVEL, Settings};
pub use source::Endpoint;
pub use updater::Updater;
