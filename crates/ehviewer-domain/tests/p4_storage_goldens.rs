//! Frozen shared storage wire fixtures; host JNI and Kotlin consume exact bytes.
use ehviewer_domain::storage_rules::*;
use serde::{Serialize, de::DeserializeOwned};
use std::{fmt::Write as _, path::Path};

fn fixture<T: Serialize + DeserializeOwned>(name: &str, value: &T) {
    let bytes = serde_cbor::to_vec(value).unwrap();
    let hex = bytes.iter().fold(String::new(), |mut output, byte| {
        write!(output, "{byte:02x}").unwrap();
        output
    }) + "\n";
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("test_data")
        .join(format!("{name}.cbor.hex"));
    if std::env::var_os("UPDATE_P4_GOLDENS").is_some() {
        std::fs::write(&path, &hex).unwrap();
    }
    assert_eq!(std::fs::read_to_string(path).unwrap(), hex);
    let decoded: T = serde_cbor::from_slice(&bytes).unwrap();
    assert_eq!(serde_cbor::to_vec(&decoded).unwrap(), bytes);
}
#[test]
fn storage_plans_are_frozen() {
    let cleanup = StorageRequest {
        version: 1,
        modified: vec![i64::MIN, 10, i64::MAX, 10, 0],
        max_items: 2,
    };
    fixture("storage_cleanup_request", &cleanup);
    fixture("storage_cleanup_response", &build_envelope(&cleanup));
}
