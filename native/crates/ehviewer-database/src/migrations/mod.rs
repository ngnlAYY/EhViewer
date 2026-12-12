//! Room 2.8.4 migrations of the original databases, as data, and Room's path
//! search.
//!
//! [`migrations`] lists every registered migration: the KSP-generated
//! auto-migrations (`*_AutoMigration_*_Impl.migrate`, with their
//! `AutoMigrationSpec.onPostMigrate` bodies expanded where the generated code
//! calls them) and the manual `Schema17to18` that `EhDB` registers with
//! `addMigrations`. [`path`] is `MigrationContainer.findMigrationPath`.
//! `native/parity/room-migrations` extracts the data and binds it to its
//! sources. Nothing here runs SQL.

use crate::schema::Database;
use std::fmt;

mod data;

/// One statement of a migration, in order.
pub enum Step {
    /// `execSQL`.
    Sql(&'static str),
    /// `DBUtil.foreignKeyCheck` of one table: `PRAGMA foreign_key_check`, failing
    /// on any row.
    ForeignKeyCheck(&'static str),
}

/// One registered migration.
pub struct Migration {
    /// `startVersion`.
    pub from: u32,
    /// `endVersion`.
    pub to: u32,
    /// `migrate`, in order.
    pub steps: &'static [Step],
}

// Diagnostics must not serialize SQL.
impl fmt::Debug for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Step([redacted])")
    }
}

impl fmt::Debug for Migration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Migration({} -> {})", self.from, self.to)
    }
}

/// Every registered migration of `database`, ordered by start version.
#[must_use]
pub fn migrations(database: Database) -> &'static [Migration] {
    match database {
        Database::Eh => data::EH,
        Database::Search => data::SEARCH,
    }
}

/// `MigrationContainer.findMigrationPath(from, to)`: from each version, the
/// migration reaching furthest without passing `to` (upgrades take the highest
/// end version, downgrades the lowest). Empty when `from == to`; `None` when
/// some version has no such migration.
#[must_use]
pub fn path(database: Database, from: u32, to: u32) -> Option<Vec<&'static Migration>> {
    find(migrations(database), from, to)
}

fn find(registered: &[Migration], from: u32, to: u32) -> Option<Vec<&Migration>> {
    let upgrade = from < to;
    let mut steps = Vec::new();
    let mut current = from;
    while current != to {
        let starting = registered.iter().filter(|m| m.from == current);
        let next = if upgrade {
            starting
                .filter(|m| m.to > current && m.to <= to)
                .max_by_key(|m| m.to)
        } else {
            starting
                .filter(|m| m.to >= to && m.to < current)
                .min_by_key(|m| m.to)
        }?;
        steps.push(next);
        current = next.to;
    }
    Some(steps)
}

#[cfg(test)]
mod tests;
