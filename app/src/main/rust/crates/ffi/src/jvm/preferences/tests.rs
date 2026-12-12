//! Wire goldens shared with `PreferencesWireTest.kt`, and the file operations on
//! scratch directories.

use super::{
    EntryWire, OutcomeWire, READ_CACHED, READ_FOR_WRITE, READ_UNLOCKED, from_wire, initialize,
    read, to_wire, update,
};
use ehviewer_preferences::preferences::{PreferenceSet, Preferences, Value};
use serde_cbor::Value as Cbor;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

/// Every kind once, in this order; `PreferencesWireTest.kt` builds the same list.
pub(super) const ENTRIES: &str = "88a6636b65796162646b696e6401666e756d6265720164746578746065627974657340676d656d6265727380a6636b65796166646b696e6402666e756d6265721affc0000164746578746065627974657340676d656d6265727380a6636b65796169646b696e6403666e756d6265722064746578746065627974657340676d656d6265727380a6636b6579616c646b696e6404666e756d6265721b000001000000000064746578746065627974657340676d656d6265727380a6636b65796173646b696e6405666e756d62657200647465787463e99baa65627974657340676d656d6265727380a6636b65796174646b696e6406666e756d6265720064746578746065627974657340676d656d626572738261786179a6636b65796164646b696e6407666e756d6265723b3fffffffffffffff64746578746065627974657340676d656d6265727380a6636b65796179646b696e6408666e756d626572006474657874606562797465734200ff676d656d6265727380";
/// A done first write of `ENTRIES`'s first two preferences.
pub(super) const OUTCOME: &str = "a46673746174757300676d657373616765606776657273696f6e0167656e747269657382a6636b65796162646b696e6401666e756d6265720164746578746065627974657340676d656d6265727380a6636b65796166646b696e6402666e756d6265721affc0000164746578746065627974657340676d656d6265727380";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").unwrap();
        text
    })
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&text[index..index + 2], 16).unwrap())
        .collect()
}

fn every_kind() -> Preferences {
    [
        ("b", Value::Boolean(true)),
        ("f", Value::FloatBits(0xffc0_0001)),
        ("i", Value::Integer(-1)),
        ("l", Value::Long(1 << 40)),
        ("s", Value::String("雪".to_owned())),
        (
            "t",
            Value::StringSet(
                ["x", "y"]
                    .into_iter()
                    .map(str::to_owned)
                    .collect::<PreferenceSet>(),
            ),
        ),
        ("d", Value::DoubleBits(0xc000_0000_0000_0000)),
        ("y", Value::Bytes(vec![0, 0xff])),
    ]
    .into_iter()
    .map(|(key, value)| (key.to_owned(), value))
    .collect()
}

fn request(preferences: &Preferences) -> Vec<u8> {
    serde_cbor::to_vec(&preferences.iter().map(to_wire).collect::<Vec<_>>()).unwrap()
}

fn scratch(name: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("eh-ffi-preferences-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    directory
}

/// The outcome's status, message, version and entries (decoded).
fn outcome(bytes: &[u8]) -> (i128, String, i128, Option<Preferences>) {
    let Cbor::Map(map) = serde_cbor::from_slice(bytes).unwrap() else {
        panic!("not a map")
    };
    let field = |name: &str| map[&Cbor::Text(name.to_owned())].clone();
    let (Cbor::Integer(status), Cbor::Text(message), Cbor::Integer(version)) =
        (field("status"), field("message"), field("version"))
    else {
        panic!("malformed outcome")
    };
    let entries = match field("entries") {
        Cbor::Null => None,
        entries => {
            let entries: Vec<EntryWire> = serde_cbor::value::from_value(entries).unwrap();
            Some(
                entries
                    .into_iter()
                    .map(|entry| from_wire(entry).unwrap())
                    .collect(),
            )
        }
    };
    (status, message, version, entries)
}

fn done(version: i128, entries: Preferences) -> (i128, String, i128, Option<Preferences>) {
    (0, String::new(), version, Some(entries))
}

#[test]
fn entries_round_trip_through_the_kotlin_goldens() {
    let bytes = request(&every_kind());
    let decoded: Vec<EntryWire> = serde_cbor::from_slice(&unhex(ENTRIES)).unwrap();
    let preferences: Preferences = decoded
        .into_iter()
        .map(|entry| from_wire(entry).unwrap())
        .collect();
    assert_eq!(preferences, every_kind());
    assert_eq!(hex(&bytes), ENTRIES);
    let first_two: Vec<EntryWire> = every_kind().iter().take(2).map(to_wire).collect();
    let written = OutcomeWire {
        status: 0,
        message: String::new(),
        version: 1,
        entries: Some(first_two),
    };
    assert_eq!(hex(&serde_cbor::to_vec(&written).unwrap()), OUTCOME);
}

#[test]
fn malformed_requests_are_refused() {
    let entry = |kind: u8, number: i64| EntryWire {
        key: "k".to_owned(),
        kind,
        number,
        text: String::new(),
        bytes: Vec::new(),
        members: Vec::new(),
    };
    assert!(from_wire(entry(9, 0)).is_err());
    assert!(from_wire(entry(2, -1)).is_err());
    assert!(from_wire(entry(3, i64::from(i32::MAX) + 1)).is_err());
    let path = scratch("malformed").join("x.preferences_pb");
    assert!(update(&path, &[0xff]).is_err());
    assert!(update(&path, &vec![0; (64 << 20) + 1]).is_err());
    assert!(read(&path, 3).is_err());
    assert!(update(&path, &request(&Preferences::default())).is_err());
    assert!(initialize(&path, &request(&Preferences::default())).is_err());
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

fn write(path: &Path, next: &Preferences) -> (i128, String, i128, Option<Preferences>) {
    assert_eq!(outcome(&read(path, READ_FOR_WRITE).unwrap()).0, 0);
    outcome(&update(path, &request(next)).unwrap())
}

#[test]
fn reads_writes_and_initializes_one_file() {
    let directory = scratch("file");
    let path = directory.join("datastore").join("settings.preferences_pb");
    let empty = Preferences::default();
    assert_eq!(
        outcome(&read(&path, READ_CACHED).unwrap()),
        done(0, empty.clone())
    );
    assert!(!path.exists());

    assert_eq!(write(&path, &every_kind()), done(1, every_kind()));
    assert_eq!(fs::read(&path).unwrap(), every_kind().encode());
    assert_eq!(write(&path, &every_kind()), done(1, every_kind()));

    let legacy = serde_cbor::to_vec(&vec![
        to_wire(("b", &Value::Boolean(false))),
        to_wire(("n", &Value::Integer(2))),
    ])
    .unwrap();
    let mut expected = every_kind();
    expected.set("n".to_owned(), Value::Integer(2));
    assert_eq!(outcome(&read(&path, READ_FOR_WRITE).unwrap()).0, 0);
    assert_eq!(
        outcome(&initialize(&path, &legacy).unwrap()),
        done(2, expected.clone())
    );
    assert_eq!(fs::read(&path).unwrap(), expected.encode());
    assert_eq!(
        outcome(&read(&path, READ_UNLOCKED).unwrap()),
        done(2, expected.clone())
    );
    assert_eq!(
        outcome(&read(&path, READ_CACHED).unwrap()),
        done(2, expected)
    );
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn failures_report_the_datastore_exception_and_cache() {
    let directory = scratch("failures");
    let corrupt = directory.join("corrupt.preferences_pb");
    fs::write(&corrupt, [0x0a, 0x00]).unwrap();
    assert_eq!(
        outcome(&read(&corrupt, READ_CACHED).unwrap()),
        (1, "Value not set.".to_owned(), 0, None)
    );
    let report = outcome(&read(&corrupt, READ_FOR_WRITE).unwrap());
    assert_eq!((report.0, report.3), (1, None));
    assert!(update(&corrupt, &request(&every_kind())).is_err());

    let blocked = directory.join("blocked.preferences_pb");
    assert_eq!(outcome(&read(&blocked, READ_FOR_WRITE).unwrap()).0, 0);
    fs::create_dir_all(blocked.join("child")).unwrap();
    let (status, message, version, cached) =
        outcome(&update(&blocked, &request(&every_kind())).unwrap());
    assert_eq!((status, version), (2, 1));
    assert!(message.starts_with("Preferences file I/O failed"));
    assert_eq!(cached, Some(every_kind()));
    let report = outcome(&read(&blocked, READ_UNLOCKED).unwrap());
    assert_eq!((report.0, report.2, report.3), (2, 1, None));
    fs::remove_dir_all(&directory).unwrap();
}
