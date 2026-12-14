//! Column getters with fail-closed storage classes.
//!
//! Readers take `i64`, `i32` (low 32 bits of the stored integer), `f32` (a stored
//! real rounded to the nearest), text and nullability by column name, or by index
//! for scalar queries. Values the application writes always have the matching
//! storage class; anything else is corrupt here, never coerced the way Android's
//! `CursorWindow` would. Text must be valid UTF-8.

use rusqlite::{Row, RowIndex, types::ValueRef};

/// The row does not hold what the column mapping reads.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Corrupt;

fn value<'a>(row: &'a Row<'_>, column: impl RowIndex) -> Result<ValueRef<'a>, Corrupt> {
    row.get_ref(column).map_err(|_| Corrupt)
}

fn decode(value: ValueRef<'_>) -> Result<String, Corrupt> {
    match value {
        ValueRef::Text(bytes) => String::from_utf8(bytes.to_vec()).map_err(|_| Corrupt),
        _ => Err(Corrupt),
    }
}

/// `Int` columns keep the low 32 bits of a stored integer.
#[expect(
    clippy::cast_possible_truncation,
    reason = "Room maps Int columns by keeping the low 32 bits"
)]
pub(crate) const fn low_bits(value: i64) -> i32 {
    value as i32
}

/// A non-null INTEGER column as `i64`.
pub(crate) fn long(row: &Row<'_>, column: impl RowIndex) -> Result<i64, Corrupt> {
    match value(row, column)? {
        ValueRef::Integer(value) => Ok(value),
        _ => Err(Corrupt),
    }
}

/// A non-null INTEGER column as `i32`, keeping the low 32 bits.
pub(crate) fn int(row: &Row<'_>, column: impl RowIndex) -> Result<i32, Corrupt> {
    long(row, column).map(low_bits)
}

/// A nullable INTEGER column as `Option<i64>`.
pub(crate) fn nullable_long(row: &Row<'_>, column: impl RowIndex) -> Result<Option<i64>, Corrupt> {
    match value(row, column)? {
        ValueRef::Null => Ok(None),
        ValueRef::Integer(value) => Ok(Some(value)),
        _ => Err(Corrupt),
    }
}

/// A non-null REAL column as `f32`.
///
/// REAL affinity reads back as REAL even when `SQLite` stored an integral value
/// as an integer; any other storage class is corrupt.
pub(crate) fn float(row: &Row<'_>, column: impl RowIndex) -> Result<f32, Corrupt> {
    match value(row, column)? {
        ValueRef::Real(value) => Ok(nearest_float(value)),
        _ => Err(Corrupt),
    }
}

/// A stored real rounds to the nearest `f32`, ties to even.
#[expect(
    clippy::cast_possible_truncation,
    reason = "Room maps Float columns by rounding to the nearest `f32`"
)]
const fn nearest_float(value: f64) -> f32 {
    value as f32
}

/// A non-null TEXT column.
pub(crate) fn text(row: &Row<'_>, column: impl RowIndex) -> Result<String, Corrupt> {
    decode(value(row, column)?)
}

/// A nullable TEXT column.
pub(crate) fn nullable_text(
    row: &Row<'_>,
    column: impl RowIndex,
) -> Result<Option<String>, Corrupt> {
    match value(row, column)? {
        ValueRef::Null => Ok(None),
        other => decode(other).map(Some),
    }
}
