//! Opening a Rust-owned Room database the way Android does.
//!
//! `SQLiteDatabase.openOrCreateDatabase` creates an absent file (mode 0600, the
//! platform build's `SQLITE_DEFAULT_FILE_PERMISSIONS`) before Room's open runs on
//! it; Kotlin supplies only what Android reads from the device.

use std::fs::OpenOptions;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use anyhow::{Context as _, Result, anyhow};
use ehviewer_database::schema::Database;
use ehviewer_storage::writer::{self, JournalMode, Platform, Writer};
use jni::sys::{jboolean, jlong};

/// Room's `JournalMode.AUTOMATIC` (`isLowRamDevice`), the `/data` block size and
/// the default locale.
pub(super) fn platform(low_ram: jboolean, page_size: jlong, locale: String) -> Platform {
    let journal = if low_ram == 0 {
        JournalMode::WriteAheadLogging
    } else {
        JournalMode::Truncate
    };
    Platform {
        journal,
        page_size,
        locale,
    }
}

/// Creates `path` when absent, then runs Room's open on it.
pub(super) fn open(path: &Path, database: Database, platform: &Platform) -> Result<Writer> {
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(path)
        .context("Database file cannot be created")?;
    writer::open(path, database, platform)
        .map_err(|error| anyhow!("Database cannot be opened: {error}"))
}
