//! Room database descriptors: schema and FTS descriptors, Room's open
//! delegates and its migrations, all as data.
//!
//! No `SQLite` engine and no application database path.

pub mod delegate;
pub mod migrations;
pub mod schema;
