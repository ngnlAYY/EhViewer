//! The application shell's state and shared shell-level screen rules.

pub mod back;
pub mod clipboard;
pub mod intent;
pub mod snackbar;

mod model;
mod startup;
mod state;

pub use model::{Action, Config, DrawerEntry, Effect, Error, Platform, Setup, View};
pub use startup::Dialog;
pub use state::{CLIPBOARD_READ_DELAY_MS, State};

#[cfg(test)]
mod tests;
