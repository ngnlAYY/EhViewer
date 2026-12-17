//! The steps Android's `SQLiteConnection.open` takes on a primary (read-write)
//! connection beyond the pragmas `writer` applies: the page size, the journal
//! size limit, the auto-checkpoint interval and the locale, plus the platform
//! build's `SQLITE_DEFAULT_AUTOVACUUM=1` for a file without pages.
//!
//! Every database gets `android_metadata`. The `LOCALIZED` and `UNICODE` ICU
//! collators are not registered: no schema or statement names them, so the
//! `REINDEX LOCALIZED` after a locale change has nothing to rebuild and is
//! skipped.

use rusqlite::{Connection, Transaction, TransactionBehavior, types::ValueRef};

/// The journal size limit (`db_journal_size_limit` in AOSP `config.xml`).
pub(crate) const JOURNAL_SIZE_LIMIT: i64 = 524_288;
/// The WAL auto-checkpoint interval (`db_wal_autocheckpoint` in AOSP `config.xml`; at least 1).
pub(crate) const WAL_AUTOCHECKPOINT: i64 = 100;

const METADATA_CREATE: &str = "CREATE TABLE IF NOT EXISTS android_metadata (locale TEXT)";
const METADATA_LOCALE: &str =
    "SELECT locale FROM android_metadata UNION SELECT NULL ORDER BY locale DESC LIMIT 1";
const METADATA_DELETE: &str = "DELETE FROM android_metadata";
const METADATA_INSERT: &str = "INSERT INTO android_metadata (locale) VALUES(?)";

/// Sets the device's page size when it differs (effective only
/// for a new file or a later `VACUUM` outside WAL). A file without pages then
/// gets the platform build's auto-vacuum default before anything creates
/// page 1.
pub(crate) fn pages(connection: &Connection, page_size: i64) -> rusqlite::Result<()> {
    let current: i64 = connection.pragma_query_value(None, "page_size", |row| row.get(0))?;
    if current != page_size {
        connection.pragma_update(None, "page_size", page_size)?;
    }
    let count: i64 = connection.pragma_query_value(None, "page_count", |row| row.get(0))?;
    if count == 0 {
        connection.pragma_update(None, "auto_vacuum", 1)?;
    }
    Ok(())
}

/// Sets the journal size limit and the auto-checkpoint interval, each when it
/// differs.
pub(crate) fn limits(connection: &Connection) -> rusqlite::Result<()> {
    for (name, wanted) in [
        ("journal_size_limit", JOURNAL_SIZE_LIMIT),
        ("wal_autocheckpoint", WAL_AUTOCHECKPOINT),
    ] {
        let current: i64 = connection.pragma_query_value(None, name, |row| row.get(0))?;
        if current != wanted {
            connection.pragma_update(None, name, wanted)?;
        }
    }
    Ok(())
}

/// Ensures `android_metadata`, then, unless its
/// greatest `locale` already reads as `locale`, replaces
/// its rows with `locale` in one transaction.
pub(crate) fn locale(connection: &Connection, locale: &str) -> rusqlite::Result<()> {
    connection.execute_batch(METADATA_CREATE)?;
    let same = connection.query_row(METADATA_LOCALE, [], |row| {
        Ok(match row.get_ref(0)? {
            ValueRef::Text(old) | ValueRef::Blob(old) => String::from_utf8_lossy(old) == locale,
            // NULL is no locale; a number's text never equals a `Locale` string.
            _ => false,
        })
    })?;
    if same {
        return Ok(());
    }
    let transaction = Transaction::new_unchecked(connection, TransactionBehavior::Deferred)?;
    transaction.execute(METADATA_DELETE, [])?;
    transaction.execute(METADATA_INSERT, [locale])?;
    transaction.commit()
}
