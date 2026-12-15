//! The surface Kotlin binds through `UniFFI`.
//!
//! The boundary is coarse: the UI reads one snapshot per change, sends its
//! inputs as calls and learns that something changed through a callback; it
//! never calls per frame. Every value is a typed record or enum.
//!
//! - [`Shell`] starts the application's services and holds the state of the
//!   application shell: the drawer's destinations with their labels in the
//!   device's locale, and the selected destination.
//! - [`ShellSnapshot`] is what the UI renders, [`ShellListener`] is told when
//!   it changed.

mod launch;
mod shell;
mod types;

#[cfg(test)]
mod tests;

pub use shell::Shell;
pub use types::{DrawerDestination, DrawerEntry, Phase, ShellListener, ShellSnapshot};
