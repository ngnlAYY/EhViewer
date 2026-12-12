//! Room 2.8.4's entity adapters and `@Query` writes inside one DAO transaction.
//!
//! `EntityInsertAdapter` prepares once and binds, steps and resets per entity;
//! `insertAndReturnId` answers `-1` when `SELECT changes()` is 0 and
//! `SELECT last_insert_rowid()` otherwise. `EntityDeleteOrUpdateAdapter` steps
//! one statement per entity. Any failure ends the DAO call, so its transaction
//! rolls back (room-runtime bytecode).

use crate::query::Error;
use rusqlite::{Connection, ErrorCode, Params, ffi};

/// Room throws `SQLiteConstraintException` for constraint failures and another
/// `SQLiteException` for everything else.
#[expect(
    clippy::needless_pass_by_value,
    reason = "a map_err adapter takes the error by value"
)]
pub(crate) fn failure(error: rusqlite::Error) -> Error {
    match error {
        rusqlite::Error::SqliteFailure(
            ffi::Error {
                code: ErrorCode::ConstraintViolation,
                ..
            },
            _,
        ) => Error::Constraint,
        _ => Error::Unwritable,
    }
}

/// `EntityInsertAdapter.insert` and `EntityDeleteOrUpdateAdapter.handleMultiple`:
/// one prepared statement stepped once per entity.
pub(crate) fn each<P: Params>(
    connection: &Connection,
    sql: &str,
    rows: impl IntoIterator<Item = P>,
) -> Result<(), Error> {
    let mut statement = connection.prepare(sql).map_err(failure)?;
    for params in rows {
        statement.execute(params).map_err(failure)?;
    }
    Ok(())
}

/// One entity or one `@Query` write: `handle`, `insert` or a generated
/// `_stmt.step()`.
pub(crate) fn one<P: Params>(connection: &Connection, sql: &str, params: P) -> Result<(), Error> {
    each(connection, sql, [params])
}

/// `EntityInsertAdapter.insertAndReturnId`.
pub(crate) fn insert_returning_id<P: Params>(
    connection: &Connection,
    sql: &str,
    params: P,
) -> Result<i64, Error> {
    one(connection, sql, params)?;
    Ok(if connection.changes() == 0 {
        -1
    } else {
        connection.last_insert_rowid()
    })
}

#[cfg(test)]
mod tests;
