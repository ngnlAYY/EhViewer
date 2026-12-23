//! Room schema descriptors.
//!
//! [`Database`] is always available. The per-version descriptors and their
//! lookup (`schemas`, `schema`) are behind the `history` feature, which only
//! tests and the parity harness enable. The supported versions are 4–25 of
//! `EhDatabase` and 1–2 of `SearchDatabase`.

use std::fmt;

#[cfg(feature = "history")]
mod data;

/// The application's Room databases.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Database {
    /// The gallery and download database.
    Eh,
    /// The search-suggestion database.
    Search,
}

/// Schema lookup failure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// No schema has exactly this version.
    UnsupportedVersion,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("schema error: unsupported version")
    }
}
impl std::error::Error for Error {}

/// Room column declaration, including persisted SQL nullability.
pub struct Column {
    /// Entity field path.
    pub field_path: &'static str,
    /// Exact persisted column name.
    pub name: &'static str,
    /// Exported type label; version 1 search includes `LONG`.
    pub affinity: &'static str,
    /// `NOT NULL`.
    pub not_null: bool,
    /// Default SQL expression; absence is distinct from SQL NULL.
    pub default_value: Option<&'static str>,
}

/// Primary-key declaration; ordering matters for composite keys.
pub struct PrimaryKey {
    /// Room's `autoGenerate` flag.
    pub auto_generate: bool,
    /// Ordered columns.
    pub columns: &'static [&'static str],
}

/// Foreign-key declaration.
pub struct ForeignKey {
    /// Referenced table name.
    pub table: &'static str,
    /// Exact ON DELETE action.
    pub on_delete: &'static str,
    /// Exact ON UPDATE action.
    pub on_update: &'static str,
    /// Ordered local columns.
    pub columns: &'static [&'static str],
    /// Ordered referenced columns.
    pub referenced_columns: &'static [&'static str],
}

/// Explicit index declaration, excluding `SQLite`'s implicit indices.
pub struct Index {
    /// Index name.
    pub name: &'static str,
    /// Uniqueness flag.
    pub unique: bool,
    /// Ordered column names.
    pub columns: &'static [&'static str],
    /// Orders; empty means `SQLite`'s default ascending order.
    pub orders: &'static [&'static str],
    /// SQL with the `${TABLE_NAME}` placeholder.
    pub create_sql: &'static str,
}

/// One Room entity, including entity-level FTS sync triggers.
pub struct Entity {
    /// Exact table name.
    pub table: &'static str,
    /// SQL with the `${TABLE_NAME}` placeholder.
    pub create_sql: &'static str,
    /// Column order and declarations.
    pub columns: &'static [Column],
    /// Primary-key descriptor.
    pub primary_key: PrimaryKey,
    /// Explicit foreign keys in source order.
    pub foreign_keys: &'static [ForeignKey],
    /// Explicit indices in source order.
    pub indices: &'static [Index],
    /// FTS version, absent for ordinary tables.
    pub fts_version: Option<&'static str>,
    /// Canonical JSON representation of FTS options, when present.
    pub fts_options_json: Option<&'static str>,
    /// The entity-level `contentSyncTriggers`.
    pub content_sync_triggers: &'static [&'static str],
}

/// The descriptor of one schema version.
pub struct Schema {
    /// The database described.
    pub database: Database,
    /// Exact Room version.
    pub version: u32,
    /// Exact Room identity hash.
    pub identity_hash: &'static str,
    /// Room's legacy identity hash, derived from declarations with
    /// room-compiler 2.8.4's algorithm. Room accepts either hash as identity.
    pub legacy_identity_hash: &'static str,
    /// SHA-256 of committed schema JSON bytes.
    pub source_sha256: &'static str,
    /// Entity declarations in order.
    pub entities: &'static [Entity],
    /// Room setup queries, unchanged.
    pub setup_queries: &'static [&'static str],
    /// Executable statements: tables, indices, triggers, then setup, with
    /// `${TABLE_NAME}` substituted. None of them sets `user_version`.
    pub ddl: &'static [&'static str],
}

// Diagnostics must not serialize SQL, names or descriptor contents.
macro_rules! redacted_debug {
    ($($name:ident),+ $(,)?) => {$(
        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(concat!(stringify!($name), "([redacted])"))
            }
        }
    )+};
}
redacted_debug!(Column, PrimaryKey, ForeignKey, Index, Entity, Schema);

/// The schemas of `database`, in ascending version order.
#[cfg(feature = "history")]
#[must_use]
pub fn schemas(database: Database) -> &'static [Schema] {
    match database {
        Database::Eh => data::EH_SCHEMAS,
        Database::Search => data::SEARCH_SCHEMAS,
    }
}

/// The schema of exactly `version`.
///
/// # Errors
/// Returns [`Error::UnsupportedVersion`] when `database` has no such version.
#[cfg(feature = "history")]
pub fn schema(database: Database, version: u32) -> Result<&'static Schema, Error> {
    schemas(database)
        .iter()
        .find(|schema| schema.version == version)
        .ok_or(Error::UnsupportedVersion)
}
