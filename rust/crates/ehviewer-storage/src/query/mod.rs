//! Runs statements on identified stores of the current schema.
//!
//! A [`Store`] is the identified connection of a `writer`. Every query requires
//! the store to be the database it targets. Multi-row queries return every mapped row or an
//! error, never a partial list; single-row queries map the first row and leave
//! the caller to pick the default for no row. Errors never carry stored values
//! or paths.

use crate::room_values::Corrupt;
use ehviewer_database::schema::Database;
use rusqlite::{Connection, Params, Row, Rows, params_from_iter};
use std::fmt;

/// Redacted failures shared by every reader and writer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// The store is not the database the query targets.
    UnsupportedSchema,
    /// `SQLite` could not run the query (missing table, corrupt page, I/O).
    Unreadable,
    /// A row does not hold what the column mapping reads.
    Corrupt,
    /// A constraint rejected a write; the write's transaction is rolled back.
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
            Self::Corrupt => "store row does not match the mapping",
            Self::Constraint => "write violates a constraint of the schema",
            Self::Unwritable => "store cannot be written",
        })
    }
}

impl std::error::Error for Error {}

/// An identified connection to a database at its current version; readers run
/// on it.
///
/// Obtained by dereferencing a `writer::Writer`.
pub struct Store {
    connection: Connection,
    database: Database,
}

impl Store {
    pub(crate) fn new(connection: Connection, database: Database) -> Self {
        Self {
            connection,
            database,
        }
    }
}

impl fmt::Debug for Store {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Store([redacted])")
    }
}

/// The store's connection, once the store is `database`.
pub(crate) fn current(store: &Store, database: Database) -> Result<&Connection, Error> {
    if store.database == database {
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

/// Every row of a multi-row query, mapped in `SQLite` order.
pub(crate) fn rows<T>(
    store: &Store,
    database: Database,
    sql: &str,
    params: impl Params,
    map: impl FnMut(&Row<'_>) -> Result<T, Corrupt>,
) -> Result<Vec<T>, Error> {
    collect(current(store, database)?, sql, params, map)
}

/// Every row of `"{prefix}?,…,?)"` over `keys` of `EhDatabase`, in batches of
/// 999 parameters inside one read transaction.
pub(crate) fn batched<T>(
    store: &Store,
    prefix: &str,
    keys: &[i64],
    mut map: impl FnMut(&Row<'_>) -> Result<T, Corrupt>,
) -> Result<Vec<T>, Error> {
    if keys.is_empty() {
        return Ok(Vec::new());
    }
    let connection = current(store, Database::Eh)?;
    let transaction = connection
        .unchecked_transaction()
        .map_err(|_| Error::Unreadable)?;
    let mut found = Vec::new();
    for batch in keys.chunks(999) {
        let mut sql = String::with_capacity(prefix.len() + batch.len() * 2 + 1);
        sql.push_str(prefix);
        sql.push('?');
        sql.push_str(&",?".repeat(batch.len() - 1));
        sql.push(')');
        found.append(&mut collect(
            &transaction,
            &sql,
            params_from_iter(batch),
            &mut map,
        )?);
    }
    Ok(found)
}

/// The first row of `sql` on an already checked connection; `None` when the
/// query is empty.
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

/// The first row of a single-row query; `None` when the query is empty.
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
