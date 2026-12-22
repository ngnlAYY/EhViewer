//! The registered migrations of the databases, as data, and the migration path search.
//!
//! [`migrations`] lists every registered migration: the schema-version
//! auto-migrations, with their post-migration statements expanded where a
//! migration runs them, and the manual `Schema17to18`. [`path`] finds the
//! migration path from a stored version to the current one, following the rules
//! Room applies when it opens a database. The `tools/parity/room-migrations` lane
//! generates the data and `--check` rejects drift. Nothing here runs SQL.

use crate::schema::Database;
use std::fmt;

mod data;

/// One statement of a migration, in order.
pub enum Step {
    /// A SQL statement.
    Sql(&'static str),
    /// `PRAGMA foreign_key_check` of one table, failing
    /// on any row.
    ForeignKeyCheck(&'static str),
}

/// One registered migration.
pub struct Migration {
    /// The version the migration starts from.
    pub from: u32,
    /// The version the migration ends at.
    pub to: u32,
    /// The statements, in order.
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

/// The path from `from` to `to`: from each version, the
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
