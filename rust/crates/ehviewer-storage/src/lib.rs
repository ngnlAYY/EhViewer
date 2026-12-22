//! `SQLite` storage adapter for the application databases (bundled engine).
//!
//! Callers pass database paths; nothing here discovers them.

pub mod backup;
pub mod downloads;
mod framework_open;
pub mod icu_like;
pub mod inspection;
pub mod library;
pub mod lists;
pub mod paging;
pub mod query;
mod room_open;
mod room_values;
mod room_writes;
pub mod suggestions;
pub mod validation;
pub mod writer;
