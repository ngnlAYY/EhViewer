//! Read-only identification of a copied database.
//!
//! Opens without create or write access, reads `PRAGMA user_version` and the
//! identity in `room_master_table`, and accepts only the exact supported
//! descriptor for that version. Diagnostics never carry paths, SQL or stored values.
//!
//! A quiescent copy without `-wal` or `-journal` opens `immutable`: no locks and
//! no `-shm`/`-wal` sidecars are created, even for a WAL-mode header. A copy with a
//! sidecar opens plainly read-only so committed WAL frames are read; `SQLite` may
//! then create a missing `-shm` next to it. Callers must not inspect live files.

use crate::{icu_like, query::Store};
use ehviewer_database::schema::{Database, Schema, schema};
use rusqlite::{Connection, OpenFlags, OptionalExtension, types::ValueRef};
use std::{ffi::OsString, fmt, fmt::Write as _, ops::Deref, path::Path, sync::OnceLock};

/// The query that reads the identity hash from `room_master_table`.
const IDENTITY_QUERY: &str = "SELECT identity_hash FROM room_master_table WHERE id = 42 LIMIT 1";
const MASTER_TABLE_QUERY: &str =
    "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'room_master_table'";
const ENHANCED_FTS_SYNTAX_QUERY: &str =
    "SELECT sqlite_compileoption_used('ENABLE_FTS3_PARENTHESIS')";

/// Redacted inspection failures; no variant carries input-derived data.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// The file could not be opened read-only (missing, permission or path).
    Open,
    /// `SQLite` could not read the file as a database of this application (corrupt, locked, I/O).
    Unreadable,
    /// `user_version` names no supported schema of this database.
    UnsupportedVersion,
    /// The identity table, row or value is absent.
    MissingIdentity,
    /// The stored identity differs from the exact supported version.
    IdentityMismatch,
    /// The bundled `SQLite` was not built like Android's platform `SQLite`.
    Engine,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Open => "database copy cannot be opened read-only",
            Self::Unreadable => "database copy is not readable",
            Self::UnsupportedVersion => "database version is not a supported schema",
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

/// Read-only connection; `immutable` URI only when no sidecar can hold state.
fn connect(path: &Path) -> Result<Connection, Error> {
    if !standard_fts_syntax() {
        return Err(Error::Engine);
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let sidecar = |suffix: &str| {
        let mut name = OsString::from(path.as_os_str());
        name.push(suffix);
        Path::new(&name).exists()
    };
    let connection = if sidecar("-wal") || sidecar("-journal") {
        Connection::open_with_flags(path, flags)
    } else {
        let uri = immutable_uri(path).ok_or(Error::Open)?;
        Connection::open_with_flags(uri, flags | OpenFlags::SQLITE_OPEN_URI)
    };
    let connection = connection.map_err(|_| Error::Open)?;
    // Android's platform SQLite (SQLITE_ENABLE_ICU) replaces LIKE on every connection.
    icu_like::register(&connection).map_err(|_| Error::Open)?;
    Ok(connection)
}

/// `file:` URI with every byte outside RFC 3986 unreserved characters escaped.
/// An empty authority keeps a leading `//` in the path; non-UTF-8 paths reject.
fn immutable_uri(path: &Path) -> Option<String> {
    let text = path.to_str()?;
    let mut uri = String::from(if path.is_absolute() {
        "file://"
    } else {
        "file:"
    });
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            let _ = write!(uri, "%{byte:02X}");
        }
    }
    uri.push_str("?immutable=1");
    Some(uri)
}

/// An identified read-only connection to a database copy; readers take
/// the [`Store`] it dereferences to.
pub struct ReadOnlyCopy {
    store: Store,
}

impl Deref for ReadOnlyCopy {
    type Target = Store;

    fn deref(&self) -> &Store {
        &self.store
    }
}

impl fmt::Debug for ReadOnlyCopy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ReadOnlyCopy([redacted])")
    }
}

/// Identifies a caller-supplied database copy without modifying it.
///
/// # Errors
///
/// As [`open`].
pub fn inspect(path: &Path, database: Database) -> Result<&'static Schema, Error> {
    open(path, database).map(|copy| copy.schema())
}

/// Identifies a caller-supplied database copy and keeps its read-only connection.
///
/// The connection is read-only and never creates a missing file. The version
/// selects the expected identity; two versions that share one identity
/// (`EhDatabase` 23 and 25) stay distinguished only by `user_version`. The
/// alternate identity hash is accepted as well. A missing `room_master_table`
/// fails closed.
/// # Errors
///
/// Returns a redacted [`Error`] when the copy cannot be opened or read, its
/// version is not supported, or its identity is absent or different.
pub fn open(path: &Path, database: Database) -> Result<ReadOnlyCopy, Error> {
    let connection = connect(path)?;
    let schema = identify(&connection, database)?;
    Ok(ReadOnlyCopy {
        store: Store::new(connection, schema),
    })
}

/// Checks the version and identity on an open connection, without writing.
pub(crate) fn identify(
    connection: &Connection,
    database: Database,
) -> Result<&'static Schema, Error> {
    let version: i64 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|_| Error::Unreadable)?;
    let version = u32::try_from(version).map_err(|_| Error::UnsupportedVersion)?;
    let expected = schema(database, version).map_err(|_| Error::UnsupportedVersion)?;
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
        Some(true) => Ok(expected),
    }
}
