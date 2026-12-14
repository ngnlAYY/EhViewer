//! Writable connections to identified copies, configured the way Android and Room
//! configure a database.
//!
//! [`open`] decides what must be written from `user_version` and, at the
//! current version, the identity exactly like `inspection`, without writing. It
//! then applies what Android's platform `SQLite` and Room do before any statement
//! runs:
//!
//! 1. The framework's page size and, for a file without pages, the platform
//!    build's auto-vacuum default (`framework_open`).
//! 2. Platform build defaults the bundled engine does not share: foreign keys
//!    off (the bundled build defines `SQLITE_DEFAULT_FOREIGN_KEYS=1`),
//!    `legacy_alter_table` on (`SQLITE_DEFAULT_LEGACY_ALTER_TABLE`),
//!    `secure_delete` on (`SQLITE_SECURE_DELETE`) and the framework's 2,500 ms
//!    busy timeout.
//! 3. `busy_timeout` raised to 3,000 ms when lower, then `journal_mode`
//!    WAL with `synchronous` NORMAL, or TRUNCATE with FULL on low-RAM devices.
//! 4. The framework's `journal_size_limit` and `wal_autocheckpoint`, then
//!    `android_metadata` with the device locale (`framework_open`). These follow
//!    the plan, so a copy that cannot be opened stays untouched.
//! 5. The open-time writes (`room_open`): version 0 is created, another version
//!    migrates along the registered path, and a current copy without
//!    `room_master_table` is adopted, each in one `BEGIN EXCLUSIVE` transaction
//!    ending in schema validation (`validation`).
//! 6. `PRAGMA foreign_keys = ON` for `EhDatabase` only, then the invalidation
//!    tracker's setup (`invalidation`).
//!
//! Every write syncs the tracker's triggers, runs in its own `BEGIN IMMEDIATE`
//! transaction, rolls back on any error and, once committed, refreshes the
//! tracker. Callers pass copies; nothing here discovers application paths or live
//! data.

use crate::{
    framework_open, icu_like,
    inspection::{self, standard_fts_syntax},
    invalidation::Tracker,
    query::{self, Error, Store},
    room_open, room_writes,
    validation::Mismatch,
};
use ehviewer_database::{delegate::delegate, schema::Database};
use rusqlite::{Connection, OpenFlags, Transaction, TransactionBehavior};
use std::{fmt, ops::Deref, os::unix::fs::OpenOptionsExt as _, path::Path};

/// Android's `SQLiteDatabase` busy timeout before it is raised.
const PLATFORM_BUSY_TIMEOUT_MS: i64 = 2_500;
/// The raised busy timeout.
const ROOM_BUSY_TIMEOUT_MS: i64 = 3_000;

/// The journal mode resolved for the device.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum JournalMode {
    /// WAL with `synchronous = NORMAL`: every device that is not low-RAM.
    WriteAheadLogging,
    /// TRUNCATE with `synchronous = FULL`: low-RAM devices.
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

/// What Android reads from the device when it opens a database.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Platform {
    /// The journal mode for this device.
    pub journal: JournalMode,
    /// The page size: the `/data` block size
    /// unless `debug.sqlite.pagesize` overrides it.
    pub page_size: i64,
    /// The default locale text when the database opens (`en_US`,
    /// `zh_CN_#Hans`, …), kept in `android_metadata`.
    pub locale: String,
}

impl Platform {
    /// The platform of a device whose journal mode Room picks itself:
    /// TRUNCATE on a low-RAM device, WAL otherwise.
    #[must_use]
    pub fn automatic(low_ram: bool, page_size: i64, locale: impl Into<String>) -> Self {
        Self {
            journal: if low_ram {
                JournalMode::Truncate
            } else {
                JournalMode::WriteAheadLogging
            },
            page_size,
            locale: locale.into(),
        }
    }
}

/// Redacted failures to open a writable copy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OpenError {
    /// The file could not be opened for writing (missing, permission or path).
    Open,
    /// The copy is not an identified database, as `inspection` reports it.
    Inspection(inspection::Error),
    /// The file opened read-only (permissions or a read-only file system).
    ReadOnly,
    /// A pragma could not be applied.
    Configure,
    /// No registered migration path leads from `user_version` to the current
    /// version.
    NoMigrationPath,
    /// A migration statement failed; everything rolled back.
    MigrationFailed,
    /// A migration's `PRAGMA foreign_key_check` found violations in this table; everything
    /// rolled back.
    ForeignKeyViolation(&'static str),
    /// Schema validation failed after creating, migrating or for a copy
    /// without `room_master_table`; everything rolled back.
    InvalidSchema(Mismatch),
    /// A write made while opening failed (busy or I/O); it rolled back.
    Unwritable,
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open => f.write_str("database copy cannot be opened for writing"),
            Self::Inspection(error) => error.fmt(f),
            Self::ReadOnly => f.write_str("database copy cannot be written"),
            Self::Configure => f.write_str("database copy rejected Room's connection settings"),
            Self::NoMigrationPath => {
                f.write_str("database version has no migration path to the current version")
            }
            Self::MigrationFailed => f.write_str("a database migration statement failed"),
            Self::ForeignKeyViolation(table) => {
                write!(f, "migration left foreign key violations in {table}")
            }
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

/// A configured writable connection; readers take the [`Store`] it
/// dereferences to and writers take it mutably.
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
    /// One write: a `BEGIN IMMEDIATE` transaction committed when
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
        // A failed refresh is dropped; the marks stay set, so the next refresh
        // reports them.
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

/// Opens a caller-supplied copy for reads and writes, configured like the
/// framework and Room on `platform`.
///
/// Never creates a missing file; an existing empty one is created. Nothing is
/// written before the plan is decided; then the journal
/// mode may create `-wal`/`-shm` sidecars.
///
/// # Errors
///
/// A redacted [`OpenError`]: the copy is not identified, has no migration path,
/// is not writable, rejects a pragma, or fails creating, migrating or
/// schema validation (all rolled back).
pub fn open(path: &Path, database: Database, platform: &Platform) -> Result<Writer, OpenError> {
    if !standard_fts_syntax() {
        return Err(inspection::Error::Engine.into());
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = Connection::open_with_flags(path, flags).map_err(|_| OpenError::Open)?;
    icu_like::register(&connection).map_err(|_| OpenError::Open)?;
    let plan = room_open::plan(&connection, database)?;
    if connection.is_readonly(rusqlite::MAIN_DB).unwrap_or(true) {
        return Err(OpenError::ReadOnly);
    }
    let configured = |result: rusqlite::Result<()>| result.map_err(|_| OpenError::Configure);
    configured(framework_open::pages(&connection, platform.page_size))?;
    configure(&connection, platform.journal)?;
    configured(framework_open::limits(&connection))?;
    configured(framework_open::locale(&connection, &platform.locale))?;
    room_open::run(&connection, database, plan)?;
    let schema = inspection::identify(&connection, database)?;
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

/// Opens the database at `path`, creating an absent file first as the
/// framework does (`SQLiteDatabase.openOrCreateDatabase`: readable and writable
/// by the owner only), then runs [`open`].
///
/// # Errors
///
/// [`OpenError::Open`] when the file cannot be created; otherwise the errors of
/// [`open`].
pub fn open_or_create(
    path: &Path,
    database: Database,
    platform: &Platform,
) -> Result<Writer, OpenError> {
    std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(path)
        .map_err(|_| OpenError::Open)?;
    open(path, database, platform)
}

#[cfg(test)]
mod tests;
