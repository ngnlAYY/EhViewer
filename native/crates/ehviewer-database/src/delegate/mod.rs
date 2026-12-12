//! Room 2.8.4's generated open delegates and invalidation tracker arguments.
//!
//! [`delegate`] returns, as data, what `EhDatabase_Impl`/`SearchDatabase_Impl`
//! hand to `RoomConnectionManager` and `InvalidationTracker`: the version and
//! identity hashes, `createAllTables`, the `onOpen`/`onPreMigrate`/
//! `onPostMigrate` steps, `onValidateSchema`'s expected `TableInfo` and
//! `FtsTableInfo` in generated order, and the tracked tables with their shadow
//! map. `native/parity/room-delegate` extracts it verbatim from the KSP output
//! and binds it to that output's SHA-256. Nothing here runs SQL.

use crate::schema::Database;
use std::fmt;

mod data;

/// One database's generated `RoomOpenDelegate` and tracker arguments.
pub struct Delegate {
    /// `RoomOpenDelegate.version`.
    pub version: u32,
    /// `RoomOpenDelegate.identityHash`.
    pub identity_hash: &'static str,
    /// `RoomOpenDelegate.legacyIdentityHash`.
    pub legacy_identity_hash: &'static str,
    /// `createAllTables`, in generated order (ends with the identity setup).
    pub create_all_tables: &'static [&'static str],
    /// `onOpen` runs `PRAGMA foreign_keys = ON` before the tracker setup.
    pub foreign_keys_on_open: bool,
    /// `onPreMigrate` runs `dropFtsSyncTriggers`.
    pub drops_fts_sync_triggers: bool,
    /// `onPostMigrate` statements.
    pub post_migrate: &'static [&'static str],
    /// `onValidateSchema`'s expected tables, in the order it compares them.
    pub expected: &'static [Expected],
    /// `InvalidationTracker` table names, in constructor order.
    pub tracked_tables: &'static [&'static str],
    /// `InvalidationTracker` shadow map: (table, shadowed table).
    pub shadow_tables: &'static [(&'static str, &'static str)],
}

/// One expected table of `onValidateSchema`.
pub enum Expected {
    /// A `TableInfo` comparison.
    Table(TableInfo),
    /// An `FtsTableInfo` comparison.
    Fts(FtsTableInfo),
}

impl Expected {
    /// The table name compared.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Table(table) => table.name,
            Self::Fts(table) => table.name,
        }
    }

    /// The entity class named in Room's validation message.
    #[must_use]
    pub fn entity(&self) -> &'static str {
        match self {
            Self::Table(table) => table.entity,
            Self::Fts(table) => table.entity,
        }
    }
}

/// An expected `TableInfo` (`createdFrom = CREATED_FROM_ENTITY`).
pub struct TableInfo {
    /// Table name.
    pub name: &'static str,
    /// Entity class named in the validation message.
    pub entity: &'static str,
    /// Columns, in generated `put` order.
    pub columns: &'static [Column],
    /// Foreign keys (a set in Room).
    pub foreign_keys: &'static [ForeignKey],
    /// Indices (a set in Room).
    pub indices: &'static [Index],
}

/// An expected `TableInfo.Column`.
pub struct Column {
    /// Column name.
    pub name: &'static str,
    /// Declared type, from which Room derives the affinity.
    pub column_type: &'static str,
    /// `NOT NULL`.
    pub not_null: bool,
    /// 1-based position in the primary key, 0 when not part of it.
    pub primary_key_position: i32,
    /// Declared default expression.
    pub default_value: Option<&'static str>,
}

/// An expected `TableInfo.ForeignKey`.
pub struct ForeignKey {
    /// Referenced table.
    pub reference_table: &'static str,
    /// `ON DELETE` action.
    pub on_delete: &'static str,
    /// `ON UPDATE` action.
    pub on_update: &'static str,
    /// Child columns.
    pub columns: &'static [&'static str],
    /// Parent columns.
    pub reference_columns: &'static [&'static str],
}

/// An expected `TableInfo.Index`.
pub struct Index {
    /// Index name.
    pub name: &'static str,
    /// `UNIQUE`.
    pub unique: bool,
    /// Indexed columns.
    pub columns: &'static [&'static str],
    /// `ASC`/`DESC` per column.
    pub orders: &'static [&'static str],
}

/// An expected `FtsTableInfo`.
pub struct FtsTableInfo {
    /// Table name.
    pub name: &'static str,
    /// Entity class named in the validation message.
    pub entity: &'static str,
    /// Column names (a set in Room).
    pub columns: &'static [&'static str],
    /// The `CREATE VIRTUAL TABLE` statement Room parses options from.
    pub create_sql: &'static str,
}

// Diagnostics must not serialize SQL or descriptor contents.
macro_rules! redacted_debug {
    ($($name:ident),+ $(,)?) => {$(
        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(concat!(stringify!($name), "([redacted])"))
            }
        }
    )+};
}
redacted_debug!(
    Delegate,
    Expected,
    TableInfo,
    Column,
    ForeignKey,
    Index,
    FtsTableInfo
);

/// The generated delegate of `database`.
#[must_use]
pub fn delegate(database: Database) -> &'static Delegate {
    match database {
        Database::Eh => &data::EH,
        Database::Search => &data::SEARCH,
    }
}

#[cfg(test)]
mod tests;
