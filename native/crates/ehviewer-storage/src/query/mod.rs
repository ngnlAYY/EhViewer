//! Runs Room DAO statements on identified stores of the current schema.
//!
//! A [`Store`] is an identified connection: a read-only copy from
//! `inspection` or a Room-configured `writer`. Room runs DAOs only after
//! migrating, so every query requires the store to be the current version of its
//! database. Multi-row DAOs return every mapped row
//! or an error, never a partial list; single-row DAOs map the first row like the
//! generated `if (_stmt.step())` and leave the caller to pick Room's default.
//! Errors never carry stored values or paths.

use crate::room_values::Corrupt;
use ehviewer_database::schema::{Database, Schema, schemas};
use rusqlite::{Connection, Params, Row, Rows};
use std::fmt;

/// Redacted failures shared by every DAO reader and writer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// The store is not the current schema of the database the query targets.
    UnsupportedSchema,
    /// `SQLite` could not run the query (missing table, corrupt page, I/O).
    Unreadable,
    /// A row does not hold what Room's generated mapping reads.
    Corrupt,
    /// A constraint rejected a write, where Room throws `SQLiteConstraintException`;
    /// the write's transaction is rolled back.
    Constraint,
    /// `SQLite` could not run or commit a write (busy, read-only, I/O); the
    /// write's transaction is rolled back.
    Unwritable,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnsupportedSchema => "store is not the current schema of its database",
            Self::Unreadable => "store table is not readable",
            Self::Corrupt => "store row does not match the original mapping",
            Self::Constraint => "write violates a constraint of the original schema",
            Self::Unwritable => "store cannot be written",
        })
    }
}

impl std::error::Error for Error {}

/// An identified connection to a Room database; DAO readers run on it.
///
/// Obtained by dereferencing an `inspection::ReadOnlyCopy` or a `writer::Writer`.
pub struct Store {
    connection: Connection,
    schema: &'static Schema,
}

impl Store {
    pub(crate) fn new(connection: Connection, schema: &'static Schema) -> Self {
        Self { connection, schema }
    }

    /// The exact retained descriptor this store was identified as.
    #[must_use]
    pub fn schema(&self) -> &'static Schema {
        self.schema
    }

    pub(crate) fn connection(&self) -> &Connection {
        &self.connection
    }
}

impl fmt::Debug for Store {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Store([redacted])")
    }
}

/// The store's connection, once the store is the current schema of `database`.
pub(crate) fn current(store: &Store, database: Database) -> Result<&Connection, Error> {
    let current = schemas(database).last();
    if current.is_some_and(|schema| std::ptr::eq(schema, store.schema)) {
        Ok(&store.connection)
    } else {
        Err(Error::UnsupportedSchema)
    }
}

fn run<T>(
    connection: &Connection,
    sql: &str,
    params: impl Params,
    read: impl FnOnce(Rows<'_>) -> Result<T, Error>,
) -> Result<T, Error> {
    let mut statement = connection.prepare(sql).map_err(|_| Error::Unreadable)?;
    read(statement.query(params).map_err(|_| Error::Unreadable)?)
}

/// Every row of `sql` on an already checked connection, mapped in `SQLite` order.
pub(crate) fn collect<T>(
    connection: &Connection,
    sql: &str,
    params: impl Params,
    mut map: impl FnMut(&Row<'_>) -> Result<T, Corrupt>,
) -> Result<Vec<T>, Error> {
    run(connection, sql, params, |mut rows| {
        let mut result = Vec::new();
        while let Some(row) = rows.next().map_err(|_| Error::Unreadable)? {
            result.push(map(row).map_err(|Corrupt| Error::Corrupt)?);
        }
        Ok(result)
    })
}

/// Every row of a multi-row DAO query, mapped in `SQLite` order.
pub(crate) fn rows<T>(
    store: &Store,
    database: Database,
    sql: &str,
    params: impl Params,
    map: impl FnMut(&Row<'_>) -> Result<T, Corrupt>,
) -> Result<Vec<T>, Error> {
    collect(current(store, database)?, sql, params, map)
}

/// The first row of `sql` on an already checked connection, like the generated
/// `if (_stmt.step())`; `None` when the query is empty.
pub(crate) fn single<T>(
    connection: &Connection,
    sql: &str,
    params: impl Params,
    map: impl FnOnce(&Row<'_>) -> Result<T, Corrupt>,
) -> Result<Option<T>, Error> {
    run(connection, sql, params, |mut rows| {
        rows.next()
            .map_err(|_| Error::Unreadable)?
            .map(map)
            .transpose()
            .map_err(|Corrupt| Error::Corrupt)
    })
}

/// The first row of a single-row DAO query; `None` when the query is empty.
pub(crate) fn first<T>(
    store: &Store,
    database: Database,
    sql: &str,
    params: impl Params,
    map: impl FnOnce(&Row<'_>) -> Result<T, Corrupt>,
) -> Result<Option<T>, Error> {
    single(current(store, database)?, sql, params, map)
}

/// `Debug` that names the record type but never its stored values.
macro_rules! redacted_debug {
    ($($name:ident),+) => {$(
        impl ::std::fmt::Debug for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.write_str(concat!(stringify!($name), "([redacted])"))
            }
        }
    )+};
}
pub(crate) use redacted_debug;
