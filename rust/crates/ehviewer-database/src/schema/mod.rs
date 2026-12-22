//! Room schema descriptors, not a database engine or migration runner.
//!
//! [`Database`] is always available. The per-version descriptors and their
//! lookup (`schemas`, `schema`) are behind the `history` feature, which only
//! tests and the parity harness enable. Only `EhDatabase` versions 4–25 and `SearchDatabase` versions 1–2 exist.
//! Lookup never discovers paths, opens files, executes SQL, or accepts user SQL.
//! Entity SQL retains whitespace and quoting; executable DDL substitutes
//! only `${TABLE_NAME}`. Host fixtures prove fresh-schema `SQLite` behavior, not
//! migration or platform execution.

use std::fmt;

#[cfg(feature = "history")]
mod data;

/// Independent Room database namespaces.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Database {
    /// Gallery/download database; supported schemas start at version 4.
    Eh,
    /// Independent search-suggestion database.
    Search,
}

/// Fail-closed lookup failure; never includes caller input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// No exact supported schema; the nearest version is never used.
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
    /// Declaration; absent JSON flag means false.
    pub not_null: bool,
    /// Default SQL expression; absence is distinct from SQL NULL.
    pub default_value: Option<&'static str>,
}

/// Primary-key declaration; ordering matters for composite keys.
pub struct PrimaryKey {
    /// Room's generated-key flag, not an inferred rowid policy.
    pub auto_generate: bool,
    /// Ordered columns.
    pub columns: &'static [&'static str],
}

/// Foreign-key declaration; no additional constraints invented.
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
    /// Untouched SQL with table placeholder.
    pub create_sql: &'static str,
}

/// One Room entity, including entity-level FTS sync triggers.
pub struct Entity {
    /// Exact table name.
    pub table: &'static str,
    /// Untouched SQL with table placeholder.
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
    /// Entity-level contentSyncTriggers, never read from ftsOptions.
    pub content_sync_triggers: &'static [&'static str],
}

/// Fixed fresh-schema descriptor; not a persistent adapter.
pub struct Schema {
    /// Independent database namespace.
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
    /// Fixed executable statements: tables, indices, triggers, then setup.
    /// Only `${TABLE_NAME}` substitution is performed; `user_version`
    /// remains a separate explicit version contract, not generated SQL.
    pub ddl: &'static [&'static str],
}

// Descriptors may be inspected explicitly, but diagnostics must not serialize
// SQL, names, or caller-created descriptor contents.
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

/// Supported versions in ascending order; does not imply migration support.
#[cfg(feature = "history")]
#[must_use]
pub fn schemas(database: Database) -> &'static [Schema] {
    match database {
        Database::Eh => data::EH_SCHEMAS,
        Database::Search => data::SEARCH_SCHEMAS,
    }
}

/// Look up one exact version; missing and future versions reject.
///
/// # Errors
/// Returns `UnsupportedVersion` when no exact version exists.
#[cfg(feature = "history")]
pub fn schema(database: Database, version: u32) -> Result<&'static Schema, Error> {
    schemas(database)
        .iter()
        .find(|schema| schema.version == version)
        .ok_or(Error::UnsupportedVersion)
}
