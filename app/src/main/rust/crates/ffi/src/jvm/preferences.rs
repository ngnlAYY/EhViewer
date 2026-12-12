//! `DataStore` preference files (`Settings`, the `Remembered` store) through
//! `ehviewer-preferences`: one Rust-owned [`PreferencesFile`] per path and process
//! reads, compares, writes and migrates each file and counts its versions. Kotlin
//! keeps `DataStoreImpl`'s locks, its in-memory state and data flow, runs the
//! transforms and holds the `SharedPreferences` side of the migration. A write
//! starts from the file as read by the `READ_FOR_WRITE` call before it, which
//! Kotlin makes while holding the file's lock. Strings arrive encoded the way
//! protobuf's writer encodes them (`String.getBytes(UTF_8)`, a lone surrogate as
//! `?`). Errors carry no path or stored value.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{Context as _, Result, anyhow, bail, ensure};
use ehviewer_preferences::preferences::{Preferences, Value};
use ehviewer_preferences::store::{Error, PreferencesFile};
use jni::JNIEnv;
use jni::objects::{JByteArray, JClass, JString};
use jni::sys::{jbyteArray, jint};
use jni_fn::jni_fn;
use serde::{Deserialize, Serialize};

use super::jni_throwing;

/// Largest request Kotlin may send, as for `eh.db` calls.
const MAX_REQUEST: usize = 64 << 20;

/// `readDataAndUpdateCache` holding the lock: the cache, else the file, cached.
const READ_CACHED: jint = 0;
/// A read without the lock (`tryLock` failed): the file, nothing kept.
const READ_UNLOCKED: jint = 1;
/// `readDataOrHandleCorruption` under the lock before a write: the file, kept
/// as what the next update or initialization starts from.
const READ_FOR_WRITE: jint = 2;

/// One file and the content its next write starts from.
struct Slot {
    path: PathBuf,
    file: PreferencesFile,
    base: Option<Preferences>,
}

static FILES: Mutex<Vec<Slot>> = Mutex::new(Vec::new());

/// One preference, typed by its `PreferencesProto.Value` field number.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EntryWire {
    key: String,
    /// 1 boolean, 2 float, 3 int, 4 long, 5 string, 6 string set, 7 double, 8 bytes.
    kind: u8,
    /// A boolean as 0 or 1, an int or long value, float or double raw bits.
    number: i64,
    text: String,
    #[serde(with = "serde_bytes")]
    bytes: Vec<u8>,
    members: Vec<String>,
}

/// What a call did.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OutcomeWire {
    /// 0 done, 1 corrupt file (`CorruptionException`), 2 I/O failure (`IOException`).
    status: u8,
    /// The failure's message; empty when done.
    message: String,
    /// The file's version afterwards; a write that began moved it.
    version: i32,
    /// A read: what it read. A write: the cache afterwards, none when the next
    /// access rereads the file.
    entries: Option<Vec<EntryWire>>,
}

/// What Kotlin asks of a file.
enum Request {
    Read(jint),
    Update(Preferences),
    Initialize(Vec<(String, Value)>),
}

fn to_wire((key, value): (&str, &Value)) -> EntryWire {
    let mut entry = EntryWire {
        key: key.to_owned(),
        kind: 0,
        number: 0,
        text: String::new(),
        bytes: Vec::new(),
        members: Vec::new(),
    };
    match value {
        Value::Boolean(value) => (entry.kind, entry.number) = (1, i64::from(*value)),
        Value::FloatBits(bits) => (entry.kind, entry.number) = (2, i64::from(*bits)),
        Value::Integer(value) => (entry.kind, entry.number) = (3, i64::from(*value)),
        Value::Long(value) => (entry.kind, entry.number) = (4, *value),
        Value::String(text) => (entry.kind, entry.text) = (5, text.clone()),
        Value::StringSet(set) => {
            entry.kind = 6;
            entry.members = set.iter().map(str::to_owned).collect();
        }
        Value::DoubleBits(bits) => {
            (entry.kind, entry.number) = (7, i64::from_le_bytes(bits.to_le_bytes()));
        }
        Value::Bytes(bytes) => (entry.kind, entry.bytes) = (8, bytes.clone()),
    }
    entry
}

fn from_wire(entry: EntryWire) -> Result<(String, Value)> {
    let value = match entry.kind {
        1 => Value::Boolean(entry.number != 0),
        2 => Value::FloatBits(u32::try_from(entry.number)?),
        3 => Value::Integer(i32::try_from(entry.number)?),
        4 => Value::Long(entry.number),
        5 => Value::String(entry.text),
        6 => Value::StringSet(entry.members.into_iter().collect()),
        7 => Value::DoubleBits(u64::from_le_bytes(entry.number.to_le_bytes())),
        8 => Value::Bytes(entry.bytes),
        kind => bail!("Unknown preference kind {kind}"),
    };
    Ok((entry.key, value))
}

fn wire(preferences: &Preferences) -> Vec<EntryWire> {
    preferences.iter().map(to_wire).collect()
}

fn entries(request: &[u8]) -> Result<Vec<(String, Value)>> {
    ensure!(
        request.len() <= MAX_REQUEST,
        "Preferences request is too large"
    );
    let entries: Vec<EntryWire> = serde_cbor::from_slice(request)?;
    entries.into_iter().map(from_wire).collect()
}

/// Runs `request` on the file at `path`, created on first use.
fn call(path: &Path, request: Request) -> Result<Vec<u8>> {
    let mut files = FILES
        .lock()
        .map_err(|_| anyhow!("Preference files are unavailable"))?;
    let index = if let Some(index) = files.iter().position(|slot| slot.path == path) {
        index
    } else {
        files.push(Slot {
            path: path.to_owned(),
            file: PreferencesFile::new(path),
            base: None,
        });
        files.len() - 1
    };
    let slot = &mut files[index];
    let (result, entries) = match request {
        Request::Read(mode) => {
            let read = match mode {
                READ_CACHED => slot.file.data().cloned(),
                READ_UNLOCKED => slot.file.read(),
                READ_FOR_WRITE => {
                    slot.base = None;
                    slot.file
                        .read()
                        .inspect(|read| slot.base = Some(read.clone()))
                }
                mode => bail!("Unknown preferences read mode {mode}"),
            };
            match read {
                Ok(read) => (Ok(()), Some(wire(&read))),
                Err(error) => (Err(error), None),
            }
        }
        Request::Update(next) => {
            let base = slot
                .base
                .take()
                .context("No preferences were read to write")?;
            let result = slot.file.update(&base, &next).map(drop);
            (result, slot.file.cached().map(wire))
        }
        Request::Initialize(legacy) => {
            let base = slot
                .base
                .take()
                .context("No preferences were read to write")?;
            let result = slot.file.initialize(&base, legacy).map(drop);
            (result, slot.file.cached().map(wire))
        }
    };
    let (status, message) = match result {
        Ok(()) => (0, String::new()),
        Err(error @ Error::Corrupt(_)) => (1, error.to_string()),
        Err(error @ Error::Io(_)) => (2, error.to_string()),
    };
    let outcome = OutcomeWire {
        status,
        message,
        version: slot.file.version(),
        entries,
    };
    Ok(serde_cbor::to_vec(&outcome)?)
}

fn read(path: &Path, mode: jint) -> Result<Vec<u8>> {
    call(path, Request::Read(mode))
}

fn update(path: &Path, request: &[u8]) -> Result<Vec<u8>> {
    let next = entries(request)?.into_iter().collect();
    call(path, Request::Update(next))
}

fn initialize(path: &Path, request: &[u8]) -> Result<Vec<u8>> {
    call(path, Request::Initialize(entries(request)?))
}

fn path_and_request(
    env: &mut JNIEnv<'_>,
    path: &JString<'_>,
    request: &JByteArray<'_>,
) -> Result<(PathBuf, Vec<u8>)> {
    let path: String = env.get_string(path)?.into();
    let length = usize::try_from(env.get_array_length(request)?)?;
    ensure!(length <= MAX_REQUEST, "Preferences request is too large");
    Ok((PathBuf::from(path), env.convert_byte_array(request)?))
}

/// Reads the file at `path` (`mode`: `READ_CACHED`, `READ_UNLOCKED` or
/// `READ_FOR_WRITE`) into a CBOR `OutcomeWire`.
#[jni_fn("com.hippo.ehviewer.bridge.storage.PreferencesBridgeKt")]
pub fn nativeReadPreferencesV1(
    mut env: JNIEnv<'_>,
    _: JClass<'_>,
    path: JString<'_>,
    mode: jint,
) -> jbyteArray {
    jni_throwing(&mut env, |env| {
        let path: String = env.get_string(&path)?.into();
        let bytes = read(Path::new(&path), mode)?;
        Ok(env.byte_array_from_slice(&bytes)?.into_raw())
    })
}

/// `transformAndWrite` after the transform: writes the CBOR entries unless they
/// equal what `READ_FOR_WRITE` read.
#[jni_fn("com.hippo.ehviewer.bridge.storage.PreferencesBridgeKt")]
pub fn nativeUpdatePreferencesV1(
    mut env: JNIEnv<'_>,
    _: JClass<'_>,
    path: JString<'_>,
    entries: JByteArray<'_>,
) -> jbyteArray {
    jni_throwing(&mut env, |env| {
        let (path, request) = path_and_request(env, &path, &entries)?;
        let bytes = update(&path, &request)?;
        Ok(env.byte_array_from_slice(&bytes)?.into_raw())
    })
}

/// Initialization: adds the legacy CBOR entries (`SharedPreferencesMigration`,
/// empty without one) whose keys are absent from what `READ_FOR_WRITE` read,
/// writes if that changed anything and caches the result.
#[jni_fn("com.hippo.ehviewer.bridge.storage.PreferencesBridgeKt")]
pub fn nativeInitializePreferencesV1(
    mut env: JNIEnv<'_>,
    _: JClass<'_>,
    path: JString<'_>,
    legacy: JByteArray<'_>,
) -> jbyteArray {
    jni_throwing(&mut env, |env| {
        let (path, request) = path_and_request(env, &path, &legacy)?;
        let bytes = initialize(&path, &request)?;
        Ok(env.byte_array_from_slice(&bytes)?.into_raw())
    })
}

#[cfg(test)]
mod tests;
