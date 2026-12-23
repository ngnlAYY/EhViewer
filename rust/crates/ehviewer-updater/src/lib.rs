//! The application updater.
//!
//! What to update from and what is installed are configuration ([`Endpoint`],
//! [`Installed`]).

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
