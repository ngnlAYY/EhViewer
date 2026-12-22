//! The open-time writes that bring a configured connection to the current schema.
//!
//! When `user_version` differs from the current version, one `BEGIN EXCLUSIVE`
//! transaction runs the creation for version 0, otherwise the migration path from
//! `ehviewer_database::migrations`, then writes `PRAGMA user_version`. Any failure
//! rolls back.
//!
//! - Creation: the tables are created, the schema is validated when the file
//!   already held tables other than `android_metadata`, then the identity is
//!   written.
//! - Migration: `room_fts_content_sync_` triggers are dropped, each migration's
//!   steps run, then validation, the post-migration statements and the identity
//!   follow. A missing path is an error: there is no destructive migration.
//! - A current version without `room_master_table` is validated, post-migrated
//!   and given its identity in its own exclusive transaction.
//!
//! Foreign keys are still off: opening turns them on afterwards.

use crate::{inspection, validation, writer::OpenError};
use ehviewer_database::{
    delegate::{Delegate, delegate},
    migrations::{self, Migration, Step},
    schema::Database,
};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior};

/// Whether `room_master_table` exists.
const MASTER_TABLE_PRESENT: &str =
    "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'room_master_table'";
/// Creates `room_master_table`.
const CREATE_MASTER_TABLE: &str =
    "CREATE TABLE IF NOT EXISTS room_master_table (id INTEGER PRIMARY KEY,identity_hash TEXT)";
/// Whether the file holds no table other than `android_metadata`.
const NON_EMPTY: &str = "SELECT count(*) FROM sqlite_master WHERE name != 'android_metadata'";
/// Drops the `room_fts_content_sync_` triggers.
const TRIGGERS: &str = "SELECT name FROM sqlite_master WHERE type = 'trigger'";
const FTS_SYNC_PREFIX: &str = "room_fts_content_sync_";

/// What opening must write before `onOpen`.
pub(crate) enum Plan {
    /// The current version with its identity.
    Open,
    /// The current version without `room_master_table`.
    Adopt,
    /// `user_version` 0.
    Create,
    /// An older or newer version with a migration path.
    Migrate(Vec<&'static Migration>),
}

fn unreadable(_: rusqlite::Error) -> OpenError {
    OpenError::Inspection(inspection::Error::Unreadable)
}

fn unwritable(_: rusqlite::Error) -> OpenError {
    OpenError::Unwritable
}

fn migration_failed(_: rusqlite::Error) -> OpenError {
    OpenError::MigrationFailed
}

/// Decides without writing; the database is still unconfigured.
pub(crate) fn plan(connection: &Connection, database: Database) -> Result<Plan, OpenError> {
    let current = delegate(database).version;
    let version: i64 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(unreadable)?;
    if version == i64::from(current) {
        return match inspection::identify(connection, database) {
            Ok(()) => Ok(Plan::Open),
            Err(inspection::Error::MissingIdentity)
                if connection
                    .query_row(MASTER_TABLE_PRESENT, [], |_| Ok(()))
                    .optional()
                    .map_err(unreadable)?
                    .is_none() =>
            {
                Ok(Plan::Adopt)
            }
            Err(error) => Err(error.into()),
        };
    }
    if version == 0 {
        return Ok(Plan::Create);
    }
    u32::try_from(version)
        .ok()
        .and_then(|from| migrations::path(database, from, current))
        .map(Plan::Migrate)
        .ok_or(OpenError::NoMigrationPath)
}

/// Runs `plan`, each kind in one `BEGIN EXCLUSIVE` transaction.
pub(crate) fn run(
    connection: &Connection,
    database: Database,
    plan: Plan,
) -> Result<(), OpenError> {
    let expected = delegate(database);
    match plan {
        Plan::Open => Ok(()),
        Plan::Adopt => exclusive(connection, |transaction| {
            validated(transaction, database)?;
            post_migrate(transaction, expected)
        }),
        Plan::Create => exclusive(connection, |transaction| {
            let tables: i64 = transaction
                .query_row(NON_EMPTY, [], |row| row.get(0))
                .map_err(unreadable)?;
            for statement in expected.create_all_tables {
                transaction.execute_batch(statement).map_err(unwritable)?;
            }
            if tables != 0 {
                validated(transaction, database)?;
            }
            identity(transaction, expected)?;
            version(transaction, expected)
        }),
        Plan::Migrate(path) => exclusive(connection, |transaction| {
            if expected.drops_fts_sync_triggers {
                drop_fts_sync_triggers(transaction)?;
            }
            for step in path.iter().flat_map(|migration| migration.steps) {
                match step {
                    Step::Sql(sql) => transaction.execute_batch(sql).map_err(migration_failed)?,
                    Step::ForeignKeyCheck(table) => foreign_key_check(transaction, table)?,
                }
            }
            validated(transaction, database)?;
            post_migrate(transaction, expected)?;
            version(transaction, expected)
        }),
    }
}

fn exclusive(
    connection: &Connection,
    body: impl FnOnce(&Connection) -> Result<(), OpenError>,
) -> Result<(), OpenError> {
    let transaction = Transaction::new_unchecked(connection, TransactionBehavior::Exclusive)
        .map_err(unwritable)?;
    body(&transaction)?;
    transaction.commit().map_err(unwritable)
}

/// Writes `PRAGMA user_version` inside the open transaction.
fn version(connection: &Connection, expected: &Delegate) -> Result<(), OpenError> {
    connection
        .execute_batch(&format!("PRAGMA user_version = {}", expected.version))
        .map_err(unwritable)
}

fn validated(connection: &Connection, database: Database) -> Result<(), OpenError> {
    validation::validate(connection, database)
        .map_err(unreadable)?
        .map_err(OpenError::InvalidSchema)
}

/// Runs the post-migration statements, then writes the identity.
fn post_migrate(connection: &Connection, expected: &Delegate) -> Result<(), OpenError> {
    for statement in expected.post_migrate {
        connection.execute_batch(statement).map_err(unwritable)?;
    }
    identity(connection, expected)
}

/// Writes the identity row.
fn identity(connection: &Connection, expected: &Delegate) -> Result<(), OpenError> {
    connection
        .execute_batch(CREATE_MASTER_TABLE)
        .map_err(unwritable)?;
    connection
        .execute_batch(&format!(
            "INSERT OR REPLACE INTO room_master_table (id,identity_hash) VALUES(42, '{}')",
            expected.identity_hash
        ))
        .map_err(unwritable)
}

/// Drops one trigger name spliced unquoted, as one
/// statement.
fn drop_fts_sync_triggers(connection: &Connection) -> Result<(), OpenError> {
    let names: Vec<String> = connection
        .prepare(TRIGGERS)
        .and_then(|mut statement| {
            statement
                .query_map([], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()
        })
        .map_err(unreadable)?;
    for name in names
        .iter()
        .filter(|name| name.starts_with(FTS_SYNC_PREFIX))
    {
        connection
            .execute(&format!("DROP TRIGGER IF EXISTS {name}"), [])
            .map_err(migration_failed)?;
    }
    Ok(())
}

/// Any row of `PRAGMA foreign_key_check` fails the migration.
fn foreign_key_check(connection: &Connection, table: &'static str) -> Result<(), OpenError> {
    let violated = connection
        .prepare(&format!("PRAGMA foreign_key_check(`{table}`)"))
        .and_then(|mut statement| statement.exists([]))
        .map_err(unreadable)?;
    if violated {
        return Err(OpenError::ForeignKeyViolation(table));
    }
    Ok(())
}
