//! Replays the pinned `DataStore` 1.2.1 serializer oracle
//! (`tools/parity/datastore-serializer`) and covers the API around it.

use ehviewer_preferences::preferences::{Error, PreferenceSet, Preferences, Value};
use std::fmt::Write as _;

const CASES: &str = include_str!("../../../../tools/parity/datastore-serializer/cases.tsv");

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&text[index..index + 2], 16).expect("hex byte"))
        .collect()
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::new();
    for byte in bytes {
        write!(out, "{byte:02x}").expect("write to string");
    }
    out
}

fn text(hex_text: &str) -> String {
    String::from_utf8(unhex(hex_text)).expect("oracle text is UTF-8")
}

/// The oracle's `describe`: type and value, floats as raw bits, text as UTF-8 hex.
fn describe(value: &Value) -> String {
    match value {
        Value::Boolean(value) => format!("BOOLEAN:{}", u8::from(*value)),
        Value::FloatBits(bits) => format!("FLOAT:{bits:08x}"),
        Value::Integer(value) => format!("INTEGER:{value}"),
        Value::Long(value) => format!("LONG:{value}"),
        Value::String(value) => format!("STRING:{}", hex(value.as_bytes())),
        Value::StringSet(set) => {
            let members: Vec<_> = set.iter().map(|member| hex(member.as_bytes())).collect();
            format!("STRING_SET:{}", members.join("."))
        }
        Value::DoubleBits(bits) => format!("DOUBLE:{bits:016x}"),
        Value::Bytes(bytes) => format!("BYTES:{}", hex(bytes)),
    }
}

fn entries(preferences: &Preferences) -> String {
    if preferences.is_empty() {
        return "-".to_owned();
    }
    let entries: Vec<_> = preferences
        .iter()
        .map(|(key, value)| format!("{}:{}", hex(key.as_bytes()), describe(value)))
        .collect();
    entries.join(",")
}

fn value(kind: &str, text: &str) -> Value {
    match kind {
        "BOOLEAN" => Value::Boolean(text == "1"),
        "INTEGER" => Value::Integer(text.parse().expect("int")),
        "LONG" => Value::Long(text.parse().expect("long")),
        "FLOAT" => Value::FloatBits(u32::from_str_radix(text, 16).expect("float bits")),
        "DOUBLE" => Value::DoubleBits(u64::from_str_radix(text, 16).expect("double bits")),
        "STRING" => Value::String(self::text(text)),
        "STRING_SET" if text.is_empty() => Value::StringSet(PreferenceSet::default()),
        "STRING_SET" => Value::StringSet(text.split('.').map(self::text).collect()),
        "BYTES" => Value::Bytes(unhex(text)),
        _ => panic!("unknown type {kind}"),
    }
}

fn apply(preferences: &mut Preferences, op: &str) {
    let mut parts = op.splitn(4, ':');
    let (kind, key, value_type) = (parts.next(), parts.next(), parts.next());
    let key = text(key.expect("key"));
    match kind {
        Some("set") => {
            let value_text = parts.next().expect("value");
            preferences.set(key, value(value_type.expect("type"), value_text));
        }
        Some("remove") => {
            preferences.remove(&key);
        }
        _ => panic!("unknown op {op}"),
    }
}

#[test]
fn replays_jvm_serializer_cases() {
    let mut replayed = 0;
    for line in CASES.lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<_> = line.split('\t').collect();
        let [name, input, ops, read, listed, reencoded, equal, written] = fields[..] else {
            panic!("malformed case {line}");
        };
        let bytes = if input == "-" {
            Vec::new()
        } else {
            unhex(input)
        };
        match Preferences::decode(&bytes) {
            Err(error) => assert_eq!(
                read,
                format!("CORRUPT:CorruptionException:{error}"),
                "{name}"
            ),
            Ok(current) => {
                assert_eq!(read, "OK", "{name}");
                assert_eq!(entries(&current), listed, "{name}");
                assert_eq!(hex(&current.encode()), reencoded, "{name}");
                let mut next = current.clone();
                for op in ops.split('|').filter(|op| *op != "-") {
                    apply(&mut next, op);
                }
                let same = next == current;
                assert_eq!(current == next, same, "{name}: equality is symmetric");
                assert_eq!(same.to_string(), equal, "{name}");
                let expected = if same {
                    "-".to_owned()
                } else {
                    hex(&next.encode())
                };
                assert_eq!(expected, written, "{name}");
            }
        }
        replayed += 1;
    }
    assert_eq!(replayed, 183);
}

#[test]
fn errors_match_the_serializer_messages() {
    assert_eq!(
        Error::Unparsable.to_string(),
        "Unable to parse preferences proto."
    );
    assert_eq!(Error::ValueNotSet.to_string(), "Value not set.");
    assert!(!Error::LimitExceeded.to_string().is_empty());
    let error: &dyn std::error::Error = &Error::ValueNotSet;
    assert!(error.source().is_none());
}

fn delimited(tag: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    let mut length = body.len();
    while length >= 0x80 {
        out.push(u8::try_from(length & 0x7f).expect("seven bits") | 0x80);
        length >>= 7;
    }
    out.push(u8::try_from(length).expect("seven bits"));
    out.extend_from_slice(body);
    out
}

#[test]
fn replacement_decoding_is_bounded_but_utf8_is_not() {
    let document = |string: &[u8]| {
        let mut entry = delimited(0x0a, b"x");
        entry.extend(delimited(0x12, &delimited(0x2a, string)));
        delimited(0x0a, &entry)
    };
    let invalid = vec![0xff; 1_048_577];
    assert_eq!(
        Preferences::decode(&document(&invalid)).unwrap_err(),
        Error::LimitExceeded
    );
    let valid = vec![b'a'; 1_048_577];
    let decoded = Preferences::decode(&document(&valid)).expect("UTF-8 has no bound");
    assert!(matches!(decoded.get("x"), Some(Value::String(text)) if text.len() == valid.len()));
}

#[test]
fn preferences_keep_first_position_and_compare_unordered() {
    let mut preferences: Preferences = [
        ("a".to_owned(), Value::Integer(1)),
        ("b".to_owned(), Value::Long(2)),
        ("a".to_owned(), Value::Integer(3)),
    ]
    .into_iter()
    .collect();
    assert_eq!(preferences.len(), 2);
    assert_eq!(preferences.get("a"), Some(&Value::Integer(3)));
    assert_eq!(preferences.get("missing"), None);
    assert_eq!(preferences.remove("missing"), None);
    let reversed: Preferences = [
        ("b".to_owned(), Value::Long(2)),
        ("a".to_owned(), Value::Integer(3)),
    ]
    .into_iter()
    .collect();
    assert_eq!(preferences, reversed);
    assert_ne!(preferences.encode(), reversed.encode());
    let mut longer = reversed.clone();
    longer.set("c".to_owned(), Value::Boolean(true));
    assert_ne!(preferences, longer);
    assert_eq!(preferences.remove("a"), Some(Value::Integer(3)));
    assert_eq!(preferences.remove("b"), Some(Value::Long(2)));
    assert!(preferences.is_empty());
    assert_eq!(format!("{preferences:?}"), "Preferences([redacted])");
}

#[test]
fn values_compare_like_boxed_jvm_values() {
    assert_ne!(Value::Integer(2), Value::Long(2));
    assert_ne!(Value::FloatBits(0), Value::FloatBits(0x8000_0000));
    assert_eq!(Value::FloatBits(0x7fc0_1234), Value::FloatBits(0xffc0_0000));
    assert_ne!(Value::FloatBits(0x7f80_0000), Value::FloatBits(0x7fc0_0000));
    assert_eq!(
        Value::DoubleBits(0x7ff0_0000_0000_0001),
        Value::DoubleBits(0xfff8_0000_0000_0000)
    );
    assert_ne!(
        Value::DoubleBits(0x7ff0_0000_0000_0000),
        Value::DoubleBits(0x7ff8_0000_0000_0000)
    );
    assert_eq!(Value::Bytes(vec![1, 2]), Value::Bytes(vec![1, 2]));
    assert_ne!(Value::String("a".to_owned()), Value::Bytes(b"a".to_vec()));
    assert_eq!(format!("{:?}", Value::Boolean(true)), "Value([redacted])");
}

#[test]
fn string_sets_deduplicate_in_first_order() {
    let mut set: PreferenceSet = ["x", "y", "x"].into_iter().map(str::to_owned).collect();
    assert_eq!(set.len(), 2);
    assert!(!set.is_empty());
    assert!(!set.insert("y".to_owned()));
    assert!(set.insert("z".to_owned()));
    assert_eq!(set.iter().collect::<Vec<_>>(), ["x", "y", "z"]);
    let reordered: PreferenceSet = ["z", "x", "y"].into_iter().map(str::to_owned).collect();
    assert_eq!(set, reordered);
    assert_ne!(set, PreferenceSet::default());
    assert!(PreferenceSet::default().is_empty());
    assert_eq!(format!("{set:?}"), "PreferenceSet([redacted])");
}
