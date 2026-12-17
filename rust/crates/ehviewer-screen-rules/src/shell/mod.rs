//! The application shell's state and shared shell-level screen rules.

pub mod back;
pub mod clipboard;
pub mod common_operations;
pub mod drawer;
pub mod image_limits;
pub mod intent;
pub mod page_actions;
pub mod snackbar;
pub mod web_view_sign_in;
pub mod window;

mod model;
mod startup;
mod state;

pub use ehviewer_domain::{destination, system_bars};
pub use model::{Action, Config, DrawerEntry, Effect, Error, Platform, Setup, View};
pub use startup::Dialog;
pub use state::{CLIPBOARD_READ_DELAY_MS, State};

#[cfg(test)]
mod tests;
