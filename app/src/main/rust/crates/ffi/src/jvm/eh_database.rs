//! `EhDatabase` (`eh.db`) through `ehviewer-storage`.
//!
//! One Rust-owned writer per process holds the file, so Room never opens it
//! (ADR 0009 §7). `EhDB` calls one op at a time: an op code and its CBOR
//! arguments in, its CBOR result out (empty for none). Change notifications
//! follow Room's tracker: Kotlin subscribes an observed table set, and after each
//! write it takes the subscriptions whose tables changed. Errors carry no path or
//! stored value. Only `getRefreshKey` (op 403) runs without the lock.

mod backup;
mod downloads;
mod library;
mod lists;
mod paging;
mod tracker;
mod wire;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result, anyhow, bail, ensure};
use ehviewer_database::schema::Database;
use ehviewer_storage::invalidation::Subscription;
use ehviewer_storage::writer::{Platform, Writer};
use jni::JNIEnv;
use jni::objects::{JByteArray, JClass, JString};
use jni::sys::{jboolean, jbyteArray, jint, jlong};
use jni_fn::jni_fn;
use serde::{Serialize, de::DeserializeOwned};

use super::database_file;
use super::jni_throwing;

/// Largest argument payload accepted from Kotlin.
const MAX_ARGS: usize = 64 << 20;

/// The open database and what its ops keep between calls.
struct State {
    writer: Writer,
    platform: Platform,
    subscriptions: BTreeMap<i64, Subscription>,
    next_subscription: i64,
}

static DATABASE: Mutex<Option<State>> = Mutex::new(None);

/// Opens `eh.db` once per process; later calls keep the open writer.
fn open(path: &Path, platform: Platform) -> Result<()> {
    let mut database = DATABASE
        .lock()
        .map_err(|_| anyhow!("eh.db is unavailable"))?;
    if database.is_none() {
        let writer = database_file::open(path, Database::Eh, &platform)?;
        *database = Some(State {
            writer,
            platform,
            subscriptions: BTreeMap::new(),
            next_subscription: 1,
        });
    }
    Ok(())
}

/// Runs op `op` with CBOR `args` and returns its CBOR result.
fn call(op: i32, args: &[u8]) -> Result<Vec<u8>> {
    ensure!(args.len() <= MAX_ARGS, "eh.db request is too large");
    if op == paging::REFRESH_KEY {
        return paging::refresh_key(args);
    }
    let mut database = DATABASE
        .lock()
        .map_err(|_| anyhow!("eh.db is unavailable"))?;
    let state = database.as_mut().context("eh.db is not open")?;
    match op / 100 {
        1 => library::call(state, op, args),
        2 => downloads::call(state, op, args),
        3 => lists::call(state, op, args),
        4 => paging::call(state, op, args),
        5 => tracker::call(state, op, args),
        6 => backup::call(state, op, args),
        _ => bail!("Unknown eh.db op"),
    }
}

/// Decodes one op's arguments.
fn decode<T: DeserializeOwned>(args: &[u8]) -> Result<T> {
    serde_cbor::from_slice(args).context("Malformed eh.db request")
}

/// Encodes one op's result.
fn encode<T: Serialize>(value: &T) -> Result<Vec<u8>> {
    Ok(serde_cbor::to_vec(value)?)
}

/// The empty result of an op that returns nothing.
#[allow(
    clippy::unnecessary_wraps,
    reason = "every op arm returns the same Result type"
)]
fn done() -> Result<Vec<u8>> {
    Ok(Vec::new())
}

/// Maps a redacted storage error to the boundary error.
fn stored<T, E: std::fmt::Display>(result: Result<T, E>) -> Result<T> {
    result.map_err(|error| anyhow!("eh.db: {error}"))
}

/// `Clock.System.now().toEpochMilliseconds()`, the default `TIME` of new rows.
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
        })
}

/// Opens `eh.db` at `path` with the device's journal mode, page size and locale.
#[jni_fn("com.hippo.ehviewer.bridge.storage.EhDatabaseBridgeKt")]
pub fn nativeOpenEhDatabaseV1(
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
        open(
            Path::new(&path),
            database_file::platform(low_ram, page_size, locale),
        )
    });
}

/// Runs one `EhDB` op: CBOR arguments in, CBOR result out.
#[jni_fn("com.hippo.ehviewer.bridge.storage.EhDatabaseBridgeKt")]
pub fn nativeEhDatabaseCallV1(
    mut env: JNIEnv<'_>,
    _: JClass<'_>,
    op: jint,
    args: JByteArray<'_>,
) -> jbyteArray {
    jni_throwing(&mut env, |env| {
        let length = usize::try_from(env.get_array_length(&args)?)?;
        ensure!(length <= MAX_ARGS, "eh.db request is too large");
        let args = env.convert_byte_array(&args)?;
        let result = call(op, &args)?;
        Ok(env.byte_array_from_slice(&result)?.into_raw())
    })
}

#[cfg(test)]
mod tests;
