//! Room-configured writable connections to identified copies.
//!
//! [`open`] identifies the copy without writing, exactly like `inspection`, and
//! then applies what Android's platform `SQLite` and Room 2.8.4 set before any DAO
//! runs (room-runtime `RoomConnectionManager`, the generated
//! `RoomOpenDelegate.onOpen` and `TriggerBasedInvalidationTracker`, from
//! bytecode):
//!
//! 1. Platform build defaults the bundled engine does not share: foreign keys
//!    off (the bundled build defines `SQLITE_DEFAULT_FOREIGN_KEYS=1`),
//!    `legacy_alter_table` on (`SQLITE_DEFAULT_LEGACY_ALTER_TABLE`),
//!    `secure_delete` on (`SQLITE_SECURE_DELETE`) and the framework's 2,500 ms
//!    busy timeout.
//! 2. Room: `busy_timeout` raised to 3,000 ms when lower, then `journal_mode`
//!    WAL with `synchronous` NORMAL, or TRUNCATE with FULL on low-RAM devices.
//! 3. `checkIdentity`: a current copy without `room_master_table` is adopted
//!    like Room does, in one `BEGIN EXCLUSIVE` transaction: `onValidateSchema`
//!    (`validation`), `onPostMigrate`, then the identity row.
//! 4. `onOpen`: `PRAGMA foreign_keys = ON` for `EhDatabase` only, then the
//!    invalidation tracker's setup (`invalidation`).
//!
//! Only the current version opens: Room would migrate an older one first, and
//! migrations are not ported yet. Every DAO write syncs the tracker's triggers,
//! runs in its own `BEGIN IMMEDIATE` transaction like
//! `performSuspending(db, false, true)`, rolls back on any error and, once
//! committed, refreshes the tracker. Callers pass copies; nothing here discovers
//! application paths or live data.

use crate::{
    icu_like,
    inspection::{self, standard_fts_syntax},
    invalidation::Tracker,
    query::{self, Error, Store},
    room_writes,
    validation::{self, Mismatch},
};
use ehviewer_database::{
    delegate::delegate,
    schema::{Database, schemas},
};
use rusqlite::{Connection, OpenFlags, OptionalExtension, Transaction, TransactionBehavior};
use std::{fmt, ops::Deref, path::Path};

/// Android's `SQLiteDatabase` busy timeout before Room raises it.
const PLATFORM_BUSY_TIMEOUT_MS: i64 = 2_500;
/// `RoomConnectionManager.configureBusyTimeout`.
const ROOM_BUSY_TIMEOUT_MS: i64 = 3_000;
/// `RoomConnectionManager.hasRoomMasterTable`.
const MASTER_TABLE_PRESENT: &str =
    "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'room_master_table'";
/// `RoomMasterTable.CREATE_QUERY`.
const CREATE_MASTER_TABLE: &str =
    "CREATE TABLE IF NOT EXISTS room_master_table (id INTEGER PRIMARY KEY,identity_hash TEXT)";

/// Room's resolved journal mode (`RoomDatabase.JournalMode.AUTOMATIC`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum JournalMode {
    /// WAL with `synchronous = NORMAL`: every device that is not low-RAM.
    WriteAheadLogging,
    /// TRUNCATE with `synchronous = FULL`: `ActivityManager.isLowRamDevice()`.
    Truncate,
}

impl JournalMode {
    fn pragmas(self) -> (&'static str, &'static str) {
        match self {
            Self::WriteAheadLogging => ("wal", "NORMAL"),
            Self::Truncate => ("truncate", "FULL"),
        }
    }
}

/// Redacted failures to open a writable copy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OpenError {
    /// The file could not be opened for writing (missing, permission or path).
    Open,
    /// The copy is not an identified Room database, as `inspection` reports it.
    Inspection(inspection::Error),
    /// The copy is an older retained version, which Room would migrate first.
    NotCurrent,
    /// The file opened read-only (permissions or a read-only file system).
    ReadOnly,
    /// A pragma Room or the platform sets could not be applied.
    Configure,
    /// Room's schema validation failed for a copy without `room_master_table`
    /// (Room's "Pre-packaged database has an invalid schema"); nothing was written.
    InvalidSchema(Mismatch),
    /// A write Room makes while opening failed (busy or I/O); it rolled back.
    Unwritable,
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open => f.write_str("database copy cannot be opened for writing"),
            Self::Inspection(error) => error.fmt(f),
            Self::NotCurrent => f.write_str("database copy needs a migration first"),
            Self::ReadOnly => f.write_str("database copy cannot be written"),
            Self::Configure => f.write_str("database copy rejected Room's connection settings"),
            Self::InvalidSchema(mismatch) => mismatch.fmt(f),
            Self::Unwritable => f.write_str("database copy cannot be prepared for Room"),
        }
    }
}

impl std::error::Error for OpenError {}

impl From<inspection::Error> for OpenError {
    fn from(error: inspection::Error) -> Self {
        Self::Inspection(error)
    }
}

/// A Room-configured writable connection; DAO readers take the [`Store`] it
/// dereferences to and DAO writers take it mutably.
pub struct Writer {
    store: Store,
    tracker: Tracker,
}

impl Deref for Writer {
    type Target = Store;

    fn deref(&self) -> &Store {
        &self.store
    }
}

impl fmt::Debug for Writer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Writer([redacted])")
    }
}

impl Writer {
    /// One DAO write method: a `BEGIN IMMEDIATE` transaction committed when
    /// `body` succeeds and rolled back otherwise.
    pub(crate) fn write<T>(
        &mut self,
        database: Database,
        body: impl FnOnce(&Connection) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let connection = query::current(&self.store, database)?;
        self.tracker.sync(connection)?;
        let transaction = Transaction::new_unchecked(connection, TransactionBehavior::Immediate)
            .map_err(room_writes::failure)?;
        let value = body(&transaction)?;
        transaction.commit().map_err(room_writes::failure)?;
        // Room refreshes asynchronously and drops a failed refresh; the marks
        // stay set, so the next refresh reports them.
        let _pending = self.tracker.refresh(connection);
        Ok(value)
    }

    /// The tracker and this writer's connection.
    pub(crate) fn tracking(&mut self) -> (&mut Tracker, &Connection) {
        (&mut self.tracker, self.store.connection())
    }
}

fn pragma(
    connection: &Connection,
    name: &str,
    value: &dyn rusqlite::ToSql,
) -> Result<(), OpenError> {
    connection
        .pragma_update(None, name, value)
        .map_err(|_| OpenError::Configure)
}

fn configure(connection: &Connection, journal: JournalMode) -> Result<(), OpenError> {
    pragma(connection, "foreign_keys", &false)?;
    pragma(connection, "legacy_alter_table", &true)?;
    pragma(connection, "secure_delete", &true)?;
    pragma(connection, "busy_timeout", &PLATFORM_BUSY_TIMEOUT_MS)?;
    let busy: i64 = connection
        .pragma_query_value(None, "busy_timeout", |row| row.get(0))
        .map_err(|_| OpenError::Configure)?;
    if busy < ROOM_BUSY_TIMEOUT_MS {
        pragma(connection, "busy_timeout", &ROOM_BUSY_TIMEOUT_MS)?;
    }
    let (mode, synchronous) = journal.pragmas();
    let applied: String = connection
        .pragma_update_and_check(None, "journal_mode", mode, |row| row.get(0))
        .map_err(|_| OpenError::Configure)?;
    if !applied.eq_ignore_ascii_case(mode) {
        return Err(OpenError::Configure);
    }
    pragma(connection, "synchronous", &synchronous)
}

fn unreadable(_: rusqlite::Error) -> OpenError {
    OpenError::Inspection(inspection::Error::Unreadable)
}

fn unwritable(_: rusqlite::Error) -> OpenError {
    OpenError::Unwritable
}

/// Whether Room's `checkIdentity` would validate instead of comparing hashes:
/// `room_master_table` is absent. Only the current version is adopted here.
fn adoptable(connection: &Connection, database: Database) -> Result<bool, OpenError> {
    let version: i64 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(unreadable)?;
    let present = connection
        .query_row(MASTER_TABLE_PRESENT, [], |_| Ok(()))
        .optional()
        .map_err(unreadable)?
        .is_some();
    Ok(!present && version == i64::from(delegate(database).version))
}

/// `checkIdentity` without `room_master_table`: validate, run `onPostMigrate`
/// and write the identity in one `BEGIN EXCLUSIVE` transaction.
fn adopt(connection: &Connection, database: Database) -> Result<(), OpenError> {
    let generated = delegate(database);
    let transaction = Transaction::new_unchecked(connection, TransactionBehavior::Exclusive)
        .map_err(unwritable)?;
    validation::validate(&transaction, database)
        .map_err(unreadable)?
        .map_err(OpenError::InvalidSchema)?;
    for statement in generated.post_migrate {
        transaction.execute_batch(statement).map_err(unwritable)?;
    }
    transaction
        .execute_batch(CREATE_MASTER_TABLE)
        .map_err(unwritable)?;
    transaction
        .execute(
            &format!(
                "INSERT OR REPLACE INTO room_master_table (id,identity_hash) VALUES(42, '{}')",
                generated.identity_hash
            ),
            [],
        )
        .map_err(unwritable)?;
    transaction.commit().map_err(unwritable)
}

/// Open a caller-supplied copy for DAO reads and writes, configured like Room.
///
/// Never creates a missing file. The copy is identified before anything is
/// written; then the journal mode may create `-wal`/`-shm` sidecars.
///
/// # Errors
///
/// A redacted [`OpenError`]: the copy is not identified, not the current
/// version, not writable, rejects a pragma, or lacks its identity and fails
/// Room's schema validation.
pub fn open(path: &Path, database: Database, journal: JournalMode) -> Result<Writer, OpenError> {
    if !standard_fts_syntax() {
        return Err(inspection::Error::Engine.into());
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = Connection::open_with_flags(path, flags).map_err(|_| OpenError::Open)?;
    icu_like::register(&connection).map_err(|_| OpenError::Open)?;
    let identified = match inspection::identify(&connection, database) {
        Err(inspection::Error::MissingIdentity) if adoptable(&connection, database)? => None,
        other => Some(other?),
    };
    if identified.is_some_and(|schema| {
        !schemas(database)
            .last()
            .is_some_and(|current| std::ptr::eq(current, schema))
    }) {
        return Err(OpenError::NotCurrent);
    }
    if connection.is_readonly(rusqlite::MAIN_DB).unwrap_or(true) {
        return Err(OpenError::ReadOnly);
    }
    configure(&connection, journal)?;
    let schema = if let Some(schema) = identified {
        schema
    } else {
        adopt(&connection, database)?;
        inspection::identify(&connection, database)?
    };
    if delegate(database).foreign_keys_on_open {
        pragma(&connection, "foreign_keys", &true)?;
    }
    let mut tracker = Tracker::new(database);
    tracker
        .init(&connection)
        .map_err(|_| OpenError::Configure)?;
    Ok(Writer {
        store: Store::new(connection, schema),
        tracker,
    })
}

#[cfg(test)]
mod tests;
