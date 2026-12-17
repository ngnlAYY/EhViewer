use super::*;

const SAMPLE_HEX: &str = "a5636769640765746f6b656e6a30313233343536373839657061676573036970546f6b656e4d6170a20061610261626e70726576696577506572506167651828";

fn info() -> SpiderInfo {
    SpiderInfo {
        gid: 7,
        token: "0123456789".into(),
        pages: 3,
        p_token_map: BTreeMap::from([(0, "a".into()), (2, "b".into())]),
        preview_per_page: 40,
    }
}

fn unhex(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn file_sample_round_trips_byte_for_byte() {
    let bytes = unhex(SAMPLE_HEX);
    assert_eq!(SpiderInfo::from_cbor(&bytes).unwrap(), info());
    assert_eq!(info().to_cbor(), bytes);
}

#[test]
fn cbor_defaults_unknown_fields_and_indefinite_maps() {
    let info = info();
    let bytes = info.to_cbor();
    assert_eq!(SpiderInfo::from_cbor(&bytes).unwrap(), info);
    let value = serde_json::json!({"gid":7,"token":"x","pages":3,"future":"ignored"});
    let mut bytes = Vec::new();
    ciborium::into_writer(&value, &mut bytes).unwrap();
    let decoded = SpiderInfo::from_file(&bytes).unwrap();
    assert_eq!(decoded.p_token_map, BTreeMap::new());
    assert_eq!(decoded.preview_per_page, -1);
    let bytes = decoded.to_cbor();
    let value: ciborium::Value = ciborium::from_reader(bytes.as_slice()).unwrap();
    let ciborium::Value::Map(map) = value else {
        panic!("storage map")
    };
    assert_eq!(map.len(), 3);
    let mut indefinite = vec![0xbf];
    indefinite.extend(&bytes[1..]);
    indefinite.push(0xff);
    assert_eq!(SpiderInfo::from_cbor(&indefinite).unwrap(), decoded);
    let wrong = serde_json::json!({"gid":7,"token":"x","pages":3,"pTokenMap":"not a map"});
    let mut wrong_bytes = Vec::new();
    ciborium::into_writer(&wrong, &mut wrong_bytes).unwrap();
    assert!(SpiderInfo::from_cbor(&wrong_bytes).is_err());
}

#[test]
fn text_form_partial_rows_duplicates_and_strict_newlines() {
    let text = b"v2\n0\n7\n0123456789\nread\n1\n40\n3\n0 old\n0 new\nignore\n empty index\n1 \n2 kept\nbad fail\n1 ignored\n";
    let decoded = SpiderInfo::from_file(text).unwrap();
    assert_eq!(
        decoded.p_token_map,
        BTreeMap::from([(0, "new".into()), (2, "kept".into())])
    );
    assert_eq!(decoded.preview_per_page, 40);
    assert!(SpiderInfo::from_cbor(text).is_err());
    let crlf = String::from_utf8(text.to_vec())
        .unwrap()
        .replace('\n', "\r\n");
    assert_eq!(SpiderInfo::from_file(crlf.as_bytes()).unwrap(), decoded);
    assert!(SpiderInfo::from_file(b"v\nx\n7\nx\nx\nx\n-1\n3").is_err());
    assert!(SpiderInfo::from_file(b"v\nx\nbad\nx\nx\nx\n-1\n3\n").is_err());
    assert!(SpiderInfo::from_file(b"v\nx\n7\nx\nx\nx\nbad\n3\n").is_err());
    assert!(SpiderInfo::from_file(b"v\nx\n7\nx\nx\nx\n-1\nbad\n").is_err());
    let decoded = SpiderInfo::from_file(b"v\nx\n7\nx\nx\nx\n-1\n3\n2 last").unwrap();
    assert!(decoded.p_token_map.is_empty());
}

#[test]
fn malformed_files_are_rejected() {
    for bytes in [vec![], vec![0xff], vec![b'x'], vec![0xff, 0xfe, b'\n']] {
        assert!(SpiderInfo::from_file(&bytes).is_err());
    }
    assert_eq!(Malformed.to_string(), "malformed download metadata");
}

#[test]
fn ciborium_handles_definite_indefinite_and_integer_key_edges() {
    // Indefinite-length outer map + indefinite-length pTokenMap + negative previewPerPage.
    let mut indefinite = Vec::new();
    indefinite.push(0xbf);
    ciborium::into_writer(&"gid", &mut indefinite).unwrap();
    ciborium::into_writer(&99_i64, &mut indefinite).unwrap();
    ciborium::into_writer(&"token", &mut indefinite).unwrap();
    ciborium::into_writer(&"abcdef1234", &mut indefinite).unwrap();
    ciborium::into_writer(&"pages", &mut indefinite).unwrap();
    ciborium::into_writer(&12_i32, &mut indefinite).unwrap();
    ciborium::into_writer(&"pTokenMap", &mut indefinite).unwrap();
    indefinite.push(0xbf);
    ciborium::into_writer(&0_i32, &mut indefinite).unwrap();
    ciborium::into_writer(&"p0", &mut indefinite).unwrap();
    indefinite.push(0xff);
    ciborium::into_writer(&"previewPerPage", &mut indefinite).unwrap();
    ciborium::into_writer(&-1_i32, &mut indefinite).unwrap();
    indefinite.push(0xff);

    let decoded = SpiderInfo::from_file(&indefinite).unwrap();
    assert_eq!(decoded.gid, 99);
    assert_eq!(decoded.pages, 12);
    assert_eq!(decoded.preview_per_page, -1);
    assert_eq!(decoded.p_token_map.get(&0).map(String::as_str), Some("p0"));

    let roundtrip = decoded.to_cbor();
    assert_eq!(SpiderInfo::from_cbor(&roundtrip).unwrap(), decoded);
}
