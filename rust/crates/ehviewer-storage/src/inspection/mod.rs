//! Identification of an open database at the current version.
//!
//! Reads the identity in `room_master_table` and accepts only the hashes of
//! Room's delegate, without writing. Diagnostics never carry paths, SQL or stored
//! values.

use ehviewer_database::{delegate::delegate, schema::Database};
use rusqlite::{Connection, OptionalExtension, types::ValueRef};
use std::{fmt, sync::OnceLock};

/// The query that reads the identity hash from `room_master_table`.
const IDENTITY_QUERY: &str = "SELECT identity_hash FROM room_master_table WHERE id = 42 LIMIT 1";
const MASTER_TABLE_QUERY: &str =
    "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'room_master_table'";
const ENHANCED_FTS_SYNTAX_QUERY: &str =
    "SELECT sqlite_compileoption_used('ENABLE_FTS3_PARENTHESIS')";

/// Redacted identification failures; no variant carries input-derived data.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// `SQLite` could not read the file as a database of this application (corrupt, locked, I/O).
    Unreadable,
    /// The identity table, row or value is absent.
    MissingIdentity,
    /// The stored identity differs from the current version's.
    IdentityMismatch,
    /// The bundled `SQLite` was not built like Android's platform `SQLite`.
    Engine,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unreadable => "database is not readable",
            Self::MissingIdentity => "database has no Room identity",
            Self::IdentityMismatch => "database identity does not match its version",
            Self::Engine => "bundled SQLite is not built like Android's platform SQLite",
        })
    }
}

impl std::error::Error for Error {}

/// Whether the bundled engine parses FTS `MATCH` like Android's platform `SQLite`,
/// checked once per process on a private in-memory connection.
///
/// AOSP never defines `SQLITE_ENABLE_FTS3_PARENTHESIS` (external/sqlite/dist/Android.bp),
/// so `MATCH` takes the standard query syntax; the workspace build undefines it.
pub(crate) fn standard_fts_syntax() -> bool {
    static STANDARD: OnceLock<bool> = OnceLock::new();
    *STANDARD.get_or_init(|| {
        Connection::open_in_memory()
            .and_then(|connection| {
                connection.query_row(ENHANCED_FTS_SYNTAX_QUERY, [], |row| row.get::<_, bool>(0))
            })
            .is_ok_and(|enhanced| !enhanced)
    })
}

/// Checks the identity of a database at the current version, without writing.
/// Room's alternate identity hash is accepted as well, and a missing
/// `room_master_table` fails closed.
pub(crate) fn identify(connection: &Connection, database: Database) -> Result<(), Error> {
    let expected = delegate(database);
    let tables: i64 = connection
        .query_row(MASTER_TABLE_QUERY, [], |row| row.get(0))
        .map_err(|_| Error::Unreadable)?;
    if tables == 0 {
        return Err(Error::MissingIdentity);
    }
    let matches = connection
        .query_row(IDENTITY_QUERY, [], |row| {
            // The value is read as text and may be the identity or the alternate hash:
            // blob bytes compare as text, numbers never spell a supported hash, and
            // NULL is no identity.
            Ok(match row.get_ref(0)? {
                ValueRef::Null => None,
                ValueRef::Text(bytes) | ValueRef::Blob(bytes) => Some(
                    bytes == expected.identity_hash.as_bytes()
                        || bytes == expected.legacy_identity_hash.as_bytes(),
                ),
                ValueRef::Integer(_) | ValueRef::Real(_) => Some(false),
            })
        })
        .optional()
        .map_err(|_| Error::Unreadable)?
        .flatten();
    match matches {
        None => Err(Error::MissingIdentity),
        Some(false) => Err(Error::IdentityMismatch),
        Some(true) => Ok(()),
    }
}
