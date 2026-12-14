//! Room 2.8.4's entity adapters and `@Query` writes inside one DAO transaction.
//!
//! `EntityInsertAdapter` prepares once and binds, steps and resets per entity;
//! `insertAndReturnId` answers `-1` when `SELECT changes()` is 0 and
//! `SELECT last_insert_rowid()` otherwise. `EntityDeleteOrUpdateAdapter` steps
//! one statement per entity. `EntityUpsertAdapter` inserts and falls back to its
//! update statement only for a uniqueness failure. Any other failure ends the DAO
//! call, so its transaction rolls back (room-runtime bytecode).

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

/// `EntityUpsertAdapter.checkUniquenessException`: Android's exception message is
/// `sqlite3_errmsg` followed by `(code <extended code> <name>)`, and Room updates
/// when it contains `unique` (ignoring case), `2067` or `1555`.
fn unique_violation(error: &rusqlite::Error) -> bool {
    match error {
        rusqlite::Error::SqliteFailure(failure, message) => {
            matches!(
                failure.extended_code.get(),
                ffi::SQLITE_CONSTRAINT_UNIQUE | ffi::SQLITE_CONSTRAINT_PRIMARYKEY
            ) || message.as_deref().is_some_and(|message| {
                message.to_ascii_lowercase().contains("unique")
                    || message.contains("2067")
                    || message.contains("1555")
            })
        }
        _ => false,
    }
}

/// `EntityUpsertAdapter.upsert`: the insert statement, then the update statement
/// when the insert hit a uniqueness failure; no transaction of its own.
pub(crate) fn upsert<P: Params, Q: Params>(
    connection: &Connection,
    insert: (&str, P),
    update: (&str, Q),
) -> Result<(), Error> {
    let (sql, params) = insert;
    match connection.execute(sql, params) {
        Ok(_) => Ok(()),
        Err(error) if unique_violation(&error) => one(connection, update.0, update.1),
        Err(error) => Err(failure(error)),
    }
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
