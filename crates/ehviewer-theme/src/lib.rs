//! The application's Material 3 theme values.
//!
//! Plain data and the rules that select it, independent of any UI toolkit: a
//! renderer maps these values onto its own drawing types. Platform values such
//! as Android's system colors enter as arguments; this crate never calls a
//! platform API.

pub mod cam;
pub mod color;
pub mod harmony;
pub mod hct;
pub mod motion;
mod scheme;
pub mod selection;
pub mod shape;
pub mod typography;
