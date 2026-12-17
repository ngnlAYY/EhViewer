//! Entity insert, update, delete and upsert statements inside one write transaction.
//!
//! An insert prepares once and binds, steps and resets per entity; the id of an
//! insert is `-1` when `SELECT changes()` is 0 and `SELECT last_insert_rowid()`
//! otherwise. Updates and deletes step one statement per entity. An upsert inserts
//! and falls back to its update statement only for a uniqueness failure. Any other
//! failure ends the write, so its transaction rolls back.

use crate::query::Error;
use rusqlite::{Connection, ErrorCode, Params, ffi};

/// Constraint failures are `Constraint`; everything else is `Unwritable`.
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

/// One prepared statement stepped once per entity.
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

/// One entity or one query write.
pub(crate) fn one<P: Params>(connection: &Connection, sql: &str, params: P) -> Result<(), Error> {
    each(connection, sql, [params])
}

/// A failure counts as uniqueness when its message (`sqlite3_errmsg` followed by
/// `(code <extended code> <name>)` on Android) contains `unique` (ignoring case),
/// `2067` or `1555`.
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

/// The insert statement, then the update statement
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

/// Inserts one entity and returns its row id (`-1` when ignored).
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
