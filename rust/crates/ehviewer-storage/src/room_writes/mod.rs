//! Entity statements inside one write transaction.
//!
//! An insert prepares once and binds, steps and resets per entity; the id of an
//! insert is `-1` when `SELECT changes()` is 0 and `SELECT last_insert_rowid()`
//! otherwise. Updates, upserts (`ON CONFLICT DO UPDATE`) and deletes step one
//! statement per entity. A failure the write passes on rolls its transaction back.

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
