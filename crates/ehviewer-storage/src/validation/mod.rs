//! Room 2.8.4's schema validation (`onValidateSchema`) on a connection.
//!
//! Ported from room-runtime `SchemaInfoUtilKt`, `TableInfoKt` and
//! `FtsTableInfoKt` (bytecode). Each expected table of the generated delegate is
//! read back with Room's `PRAGMA` queries and compared the way Room's
//! `equals` does, in generated order; the first mismatch is reported.
//!
//! - Columns compare by name, primary-key membership (not position), `NOT NULL`,
//!   the entity's default (only when it declares one, one layer of surrounding
//!   parentheses stripped from the entity side) and the affinity Room derives
//!   from the declared type (`Locale.ROOT` uppercase, `INT`, then
//!   `CHAR`/`CLOB`/`TEXT`, `BLOB`, `REAL`/`FLOA`/`DOUB`, else `NUMERIC`).
//! - Foreign keys and indices compare as sets; only `CREATE INDEX` indices
//!   (`origin = 'c'`) are read, partial ones included, and every name starting
//!   with `index_` equals every other, so same-shaped `index_` indices collapse.
//! - FTS tables compare their column names and the options parsed from the
//!   `CREATE` statement in `sqlite_master`.
//!
//! Room's message dumps both table descriptions; here only the table and entity
//! are reported. Statements Room's parser would throw on are mismatches.

use crate::room_values::low_bits;
use ehviewer_database::{
    delegate::{self, Expected, FtsTableInfo, TableInfo},
    schema::Database,
};
use rusqlite::Connection;
use std::fmt;

/// `SchemaInfoUtilKt.FTS_OPTIONS`.
const FTS_OPTIONS: [&str; 9] = [
    "tokenize=",
    "compress=",
    "content=",
    "languageid=",
    "matchinfo=",
    "notindexed=",
    "order=",
    "prefix=",
    "uncompress=",
];
/// `TableInfo.Index.DEFAULT_PREFIX`.
const DEFAULT_PREFIX: &str = "index_";

/// The first expected table a database does not match, as Room's validation
/// message names it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Mismatch {
    /// Table name.
    pub table: &'static str,
    /// Entity class.
    pub entity: &'static str,
}

impl fmt::Display for Mismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "database table {} does not match {}",
            self.table, self.entity
        )
    }
}

impl std::error::Error for Mismatch {}

/// `findAffinity`'s result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Affinity {
    Numeric,
    Text,
    Integer,
    Real,
    Blob,
}

pub(crate) fn affinity(column_type: &str) -> Affinity {
    let upper = column_type.to_uppercase();
    if upper.contains("INT") {
        Affinity::Integer
    } else if ["CHAR", "CLOB", "TEXT"]
        .iter()
        .any(|part| upper.contains(part))
    {
        Affinity::Text
    } else if upper.contains("BLOB") {
        Affinity::Blob
    } else if ["REAL", "FLOA", "DOUB"]
        .iter()
        .any(|part| upper.contains(part))
    {
        Affinity::Real
    } else {
        Affinity::Numeric
    }
}

/// Kotlin `Char.isWhitespace`: Java `isWhitespace` or `isSpaceChar`.
pub(crate) fn kotlin_whitespace(c: char) -> bool {
    matches!(
        c,
        '\t'..='\r'
            | '\u{1c}'..='\u{20}'
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
    )
}

/// `containsSurroundingParenthesis`: no quote awareness.
pub(crate) fn surrounded(value: &str) -> bool {
    if !value.starts_with('(') {
        return false;
    }
    let mut depth = 0_i32;
    for (offset, c) in value.char_indices() {
        if c == '(' {
            depth += 1;
        } else if c == ')' {
            depth -= 1;
            if depth == 0 && offset + 1 != value.len() {
                return false;
            }
        }
    }
    depth == 0
}

/// `defaultValueEquals(current, other)`: only `current` loses its parentheses.
pub(crate) fn default_value_equals(current: &str, other: Option<&str>) -> bool {
    if other == Some(current) {
        return true;
    }
    surrounded(current)
        && other == Some(current[1..current.len() - 1].trim_matches(kotlin_whitespace))
}

/// `parseFtsOptions`; `None` where Room's `substring` throws.
pub(crate) fn fts_options(statement: &str) -> Option<Vec<String>> {
    if statement.is_empty() {
        return Some(Vec::new());
    }
    let start = statement.find('(').map_or(0, |open| open + 1);
    let end = statement.rfind(')').filter(|&end| end >= start)?;
    let arguments = &statement[start..end];
    let mut parts = Vec::new();
    let mut quote = None;
    let mut last = 0;
    for (offset, c) in arguments.char_indices() {
        match c {
            '\'' | '"' | '`' | '[' if quote.is_none() => quote = Some(c),
            '\'' | '"' | '`' | ']' if quote == Some(if c == ']' { '[' } else { c }) => quote = None,
            ',' if quote.is_none() => {
                parts.push(arguments[last..offset].trim_matches(|c: char| c <= ' '));
                last = offset + 1;
            }
            _ => {}
        }
    }
    parts.push(arguments[last..].trim_matches(kotlin_whitespace));
    let mut options: Vec<String> = Vec::new();
    for part in parts {
        if FTS_OPTIONS.iter().any(|option| part.starts_with(option))
            && !options.iter().any(|known| known == part)
        {
            options.push(part.to_owned());
        }
    }
    Some(options)
}

struct ColumnInfo {
    name: String,
    column_type: String,
    not_null: bool,
    primary_key_position: i32,
    default_value: Option<String>,
}

#[derive(PartialEq)]
struct ForeignKeyInfo {
    reference_table: String,
    on_delete: String,
    on_update: String,
    columns: Vec<String>,
    reference_columns: Vec<Option<String>>,
}

#[derive(Clone, PartialEq)]
pub(crate) struct IndexInfo {
    pub(crate) name: String,
    pub(crate) unique: bool,
    pub(crate) columns: Vec<String>,
    pub(crate) orders: Vec<String>,
}

impl IndexInfo {
    /// `Index.equals` within a hashed set: `index_` names are interchangeable.
    pub(crate) fn same(&self, other: &Self) -> bool {
        self.unique == other.unique
            && self.columns == other.columns
            && self.orders == other.orders
            && if self.name.starts_with(DEFAULT_PREFIX) {
                other.name.starts_with(DEFAULT_PREFIX)
            } else {
                self.name == other.name
            }
    }
}

/// `Set.equals` after each side collapsed its duplicates.
pub(crate) fn same_set<T>(expected: &[T], found: &[T], same: impl Fn(&T, &T) -> bool) -> bool {
    let distinct = |items: &[T]| -> Vec<usize> {
        let mut kept: Vec<usize> = Vec::new();
        for (index, item) in items.iter().enumerate() {
            if !kept.iter().any(|&known| same(&items[known], item)) {
                kept.push(index);
            }
        }
        kept
    };
    let (expected_kept, found_kept) = (distinct(expected), distinct(found));
    expected_kept.len() == found_kept.len()
        && found_kept
            .iter()
            .all(|&f| expected_kept.iter().any(|&e| same(&found[f], &expected[e])))
}

fn read_columns(connection: &Connection, table: &str) -> rusqlite::Result<Vec<ColumnInfo>> {
    let mut statement = connection.prepare(&format!("PRAGMA table_info(`{table}`)"))?;
    let mut rows = statement.query([])?;
    let mut columns: Vec<ColumnInfo> = Vec::new();
    while let Some(row) = rows.next()? {
        let column = ColumnInfo {
            name: row.get("name")?,
            column_type: row.get("type")?,
            not_null: row.get::<_, i64>("notnull")? != 0,
            primary_key_position: low_bits(row.get("pk")?),
            default_value: row.get("dflt_value")?,
        };
        match columns.iter_mut().find(|known| known.name == column.name) {
            Some(known) => *known = column,
            None => columns.push(column),
        }
    }
    Ok(columns)
}

fn read_foreign_keys(
    connection: &Connection,
    table: &str,
) -> rusqlite::Result<Vec<ForeignKeyInfo>> {
    struct Row {
        id: i32,
        seq: i64,
        table: String,
        from: String,
        to: Option<String>,
        on_update: String,
        on_delete: String,
    }
    let mut statement = connection.prepare(&format!("PRAGMA foreign_key_list(`{table}`)"))?;
    let rows = statement
        .query_map([], |row| {
            Ok(Row {
                id: low_bits(row.get("id")?),
                seq: row.get("seq")?,
                table: row.get("table")?,
                from: row.get("from")?,
                to: row.get("to")?,
                on_update: row.get("on_update")?,
                on_delete: row.get("on_delete")?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut mappings: Vec<&Row> = rows.iter().collect();
    mappings.sort_by_key(|row| (row.id, low_bits(row.seq)));
    let mut keys: Vec<ForeignKeyInfo> = Vec::new();
    for row in rows.iter().filter(|row| row.seq == 0) {
        let group = mappings.iter().filter(|mapping| mapping.id == row.id);
        let key = ForeignKeyInfo {
            reference_table: row.table.clone(),
            on_delete: row.on_delete.clone(),
            on_update: row.on_update.clone(),
            columns: group.clone().map(|mapping| mapping.from.clone()).collect(),
            reference_columns: group.map(|mapping| mapping.to.clone()).collect(),
        };
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    Ok(keys)
}

fn read_index(connection: &Connection, name: &str, unique: bool) -> rusqlite::Result<IndexInfo> {
    let mut statement = connection.prepare(&format!("PRAGMA index_xinfo(`{name}`)"))?;
    let mut rows = statement.query([])?;
    let mut entries: Vec<(i32, String, &str)> = Vec::new();
    while let Some(row) = rows.next()? {
        if low_bits(row.get("cid")?) < 0 {
            continue;
        }
        let seqno = low_bits(row.get("seqno")?);
        let order = if row.get::<_, i64>("desc")? > 0 {
            "DESC"
        } else {
            "ASC"
        };
        let entry = (seqno, row.get("name")?, order);
        match entries.iter_mut().find(|known| known.0 == seqno) {
            Some(known) => *known = entry,
            None => entries.push(entry),
        }
    }
    entries.sort_by_key(|entry| entry.0);
    Ok(IndexInfo {
        name: name.to_owned(),
        unique,
        columns: entries.iter().map(|entry| entry.1.clone()).collect(),
        orders: entries.iter().map(|entry| entry.2.to_owned()).collect(),
    })
}

fn read_indices(connection: &Connection, table: &str) -> rusqlite::Result<Vec<IndexInfo>> {
    let mut statement = connection.prepare(&format!("PRAGMA index_list(`{table}`)"))?;
    let listed = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>("name")?,
                row.get::<_, i64>("unique")? == 1,
                row.get::<_, String>("origin")?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    listed
        .into_iter()
        .filter(|(_, _, origin)| origin == "c")
        .map(|(name, unique, _)| read_index(connection, &name, unique))
        .collect()
}

fn column_matches(expected: &delegate::Column, found: &ColumnInfo) -> bool {
    (expected.primary_key_position > 0) == (found.primary_key_position > 0)
        && expected.name == found.name
        && expected.not_null == found.not_null
        && expected
            .default_value
            .is_none_or(|default| default_value_equals(default, found.default_value.as_deref()))
        && affinity(expected.column_type) == affinity(&found.column_type)
}

fn table_matches(connection: &Connection, expected: &TableInfo) -> rusqlite::Result<bool> {
    let columns = read_columns(connection, expected.name)?;
    let foreign_keys = read_foreign_keys(connection, expected.name)?;
    let indices = read_indices(connection, expected.name)?;
    let columns_match = columns.len() == expected.columns.len()
        && expected.columns.iter().all(|column| {
            columns
                .iter()
                .find(|found| found.name == column.name)
                .is_some_and(|found| column_matches(column, found))
        });
    let expected_keys: Vec<ForeignKeyInfo> = expected
        .foreign_keys
        .iter()
        .map(|key| ForeignKeyInfo {
            reference_table: key.reference_table.to_owned(),
            on_delete: key.on_delete.to_owned(),
            on_update: key.on_update.to_owned(),
            columns: key.columns.iter().map(|&c| c.to_owned()).collect(),
            reference_columns: key
                .reference_columns
                .iter()
                .map(|&c| Some(c.to_owned()))
                .collect(),
        })
        .collect();
    let expected_indices: Vec<IndexInfo> = expected
        .indices
        .iter()
        .map(|index| IndexInfo {
            name: index.name.to_owned(),
            unique: index.unique,
            columns: index.columns.iter().map(|&c| c.to_owned()).collect(),
            orders: index.orders.iter().map(|&o| o.to_owned()).collect(),
        })
        .collect();
    Ok(columns_match
        && same_set(&expected_keys, &foreign_keys, PartialEq::eq)
        && same_set(&expected_indices, &indices, IndexInfo::same))
}

fn fts_matches(connection: &Connection, expected: &FtsTableInfo) -> rusqlite::Result<bool> {
    let columns: Vec<String> = read_columns(connection, expected.name)?
        .into_iter()
        .map(|column| column.name)
        .collect();
    let mut statement = connection.prepare(&format!(
        "SELECT * FROM sqlite_master WHERE `name` = '{}'",
        expected.name
    ))?;
    let mut rows = statement.query([])?;
    let found = match rows.next()? {
        None => Some(Vec::new()),
        Some(row) => row
            .get::<_, Option<String>>("sql")?
            .as_deref()
            .and_then(fts_options),
    };
    let expected_columns: Vec<String> = expected.columns.iter().map(|&c| c.to_owned()).collect();
    Ok(match (fts_options(expected.create_sql), found) {
        (Some(wanted), Some(found)) => {
            same_set(&wanted, &found, PartialEq::eq)
                && same_set(&expected_columns, &columns, PartialEq::eq)
        }
        _ => false,
    })
}

/// `onValidateSchema` of `database`'s generated delegate: `Ok(Err(..))` names
/// the first expected table that differs.
pub(crate) fn validate(
    connection: &Connection,
    database: Database,
) -> rusqlite::Result<Result<(), Mismatch>> {
    for expected in delegate::delegate(database).expected {
        let matches = match expected {
            Expected::Table(table) => table_matches(connection, table)?,
            Expected::Fts(table) => fts_matches(connection, table)?,
        };
        if !matches {
            return Ok(Err(Mismatch {
                table: expected.name(),
                entity: expected.entity(),
            }));
        }
    }
    Ok(Ok(()))
}

#[cfg(test)]
mod tests;
