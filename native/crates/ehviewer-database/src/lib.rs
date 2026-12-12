//! Original Room database compatibility: frozen schema and FTS descriptors and
//! Room's generated open delegates.
//!
//! No `SQLite` engine, migration or application database path yet.

pub mod delegate;
pub mod migrations;
pub mod schema;
