//! `SearchDatabase` (`search_database.db`) through `ehviewer-storage`.
//!
//! One Rust-owned writer per process holds the file, so Room never opens it
//! (ADR 0009 §7). Kotlin supplies only what Android reads from the device when
//! it opens a database; every query, write, migration and validation runs here.
//! Errors carry no path or stored text.

use std::fs::OpenOptions;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::Mutex;

use anyhow::{Context as _, Result, anyhow};
use ehviewer_database::schema::Database;
use ehviewer_storage::query::Error;
use ehviewer_storage::suggestions;
use ehviewer_storage::writer::{self, JournalMode, Platform, Writer};
use jni::JNIEnv;
use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jbyteArray, jint, jlong};
use jni_fn::jni_fn;

use super::jni_throwing;

static DATABASE: Mutex<Option<Writer>> = Mutex::new(None);

/// `SQLiteDatabase.openOrCreateDatabase` then Room's open, once per process: an
/// absent file is created empty (mode 0600, the platform build's
/// `SQLITE_DEFAULT_FILE_PERMISSIONS`) and Room's creation runs on it.
fn open(path: &Path, platform: &Platform) -> Result<()> {
    let mut database = DATABASE
        .lock()
        .map_err(|_| anyhow!("Search database is unavailable"))?;
    if database.is_none() {
        OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(path)
            .context("Search database file cannot be created")?;
        let writer = writer::open(path, Database::Search, platform)
            .map_err(|error| anyhow!("Search database cannot be opened: {error}"))?;
        *database = Some(writer);
    }
    Ok(())
}

/// Runs one DAO call on the open writer.
fn with<T>(call: impl FnOnce(&mut Writer) -> Result<T, Error>) -> Result<T> {
    let mut database = DATABASE
        .lock()
        .map_err(|_| anyhow!("Search database is unavailable"))?;
    let writer = database.as_mut().context("Search database is not open")?;
    call(writer).map_err(|error| anyhow!("Search database: {error}"))
}

/// `SearchDao.suggestions(prefix, limit)` as a CBOR array of query strings.
fn suggestion_bytes(prefix: &str, limit: i32) -> Result<Vec<u8>> {
    let rows = with(|writer| suggestions::suggestions(writer, prefix, limit))?;
    let queries: Vec<String> = rows.into_iter().map(|row| row.query).collect();
    Ok(serde_cbor::to_vec(&queries)?)
}

/// Opens `search_database.db` at `path` with the device's journal mode, page
/// size and locale; later calls keep the open writer.
#[jni_fn("com.hippo.ehviewer.bridge.storage.SearchHistoryBridgeKt")]
pub fn nativeOpenSearchDatabaseV1(
    mut env: JNIEnv<'_>,
    _: JClass<'_>,
    path: JString<'_>,
    low_ram: jboolean,
    page_size: jlong,
    locale: JString<'_>,
) {
    jni_throwing(&mut env, |env| {
        let path: String = env.get_string(&path)?.into();
        let locale: String = env.get_string(&locale)?.into();
        let journal = if low_ram == 0 {
            JournalMode::WriteAheadLogging
        } else {
            JournalMode::Truncate
        };
        open(
            Path::new(&path),
            &Platform {
                journal,
                page_size,
                locale,
            },
        )
    });
}

/// `SearchDao.suggestions(prefix, limit)`: a CBOR array of distinct queries.
#[jni_fn("com.hippo.ehviewer.bridge.storage.SearchHistoryBridgeKt")]
pub fn nativeSearchSuggestionsV1(
    mut env: JNIEnv<'_>,
    _: JClass<'_>,
    prefix: JString<'_>,
    limit: jint,
) -> jbyteArray {
    jni_throwing(&mut env, |env| {
        let prefix: String = env.get_string(&prefix)?.into();
        let bytes = suggestion_bytes(&prefix, limit)?;
        Ok(env.byte_array_from_slice(&bytes)?.into_raw())
    })
}

/// The search bar's `deleteQuery(query)` then `insert(Search(date, query))`.
#[jni_fn("com.hippo.ehviewer.bridge.storage.SearchHistoryBridgeKt")]
pub fn nativeRecordSearchV1(mut env: JNIEnv<'_>, _: JClass<'_>, query: JString<'_>, date: jlong) {
    jni_throwing(&mut env, |env| {
        let query: String = env.get_string(&query)?.into();
        with(|writer| suggestions::record_search(writer, &query, date))
    });
}

/// `SearchDao.deleteQuery(query)`.
#[jni_fn("com.hippo.ehviewer.bridge.storage.SearchHistoryBridgeKt")]
pub fn nativeDeleteSearchQueryV1(mut env: JNIEnv<'_>, _: JClass<'_>, query: JString<'_>) {
    jni_throwing(&mut env, |env| {
        let query: String = env.get_string(&query)?.into();
        with(|writer| suggestions::delete_query(writer, &query))
    });
}

/// `SearchDao.clear()`.
#[jni_fn("com.hippo.ehviewer.bridge.storage.SearchHistoryBridgeKt")]
pub fn nativeClearSearchesV1(mut env: JNIEnv<'_>, _: JClass<'_>) {
    jni_throwing(&mut env, |_| with(suggestions::clear_searches));
}

#[cfg(test)]
mod tests {
    use super::{open, suggestion_bytes, with};
    use ehviewer_storage::suggestions;
    use ehviewer_storage::writer::{JournalMode, Platform};
    use std::fs;

    #[test]
    fn one_process_writer_creates_records_and_clears_the_search_database() {
        assert!(with(|_| Ok(())).is_err());
        let directory =
            std::env::temp_dir().join(format!("eh-ffi-search-history-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join("search_database.db");
        let platform = Platform {
            journal: JournalMode::WriteAheadLogging,
            page_size: 4096,
            locale: "en_US".to_owned(),
        };
        open(&path, &platform).unwrap();
        // A second open keeps the first writer, even for another path.
        open(&directory.join("other.db"), &platform).unwrap();
        assert!(!directory.join("other.db").exists());
        with(|writer| suggestions::record_search(writer, "ab", 1)).unwrap();
        with(|writer| suggestions::record_search(writer, "ΣΟ", 2)).unwrap();
        // CBOR array of text, newest first: the Kotlin decoder's golden bytes.
        assert_eq!(
            suggestion_bytes(" ", 10).unwrap(),
            [0x82, 0x64, 0xce, 0xa3, 0xce, 0x9f, 0x62, b'a', b'b']
        );
        assert_eq!(suggestion_bytes("A", 10).unwrap(), [0x81, 0x62, b'a', b'b']);
        with(|writer| suggestions::delete_query(writer, "ab")).unwrap();
        assert_eq!(suggestion_bytes("", 10).unwrap().len(), 6);
        with(suggestions::clear_searches).unwrap();
        assert_eq!(suggestion_bytes("", 10).unwrap(), [0x80]);
        fs::remove_dir_all(&directory).unwrap();
    }
}
