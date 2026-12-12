//! `SQLite` storage adapter for original Room databases (bundled engine).
//!
//! Callers pass copies; nothing here discovers application paths or live data.

pub mod inspection;
pub mod lists;
mod room_values;
