use std::io::{Cursor, Write};

use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use super::*;

const NO_NAMESPACE: u32 = u32::MAX;

fn chunk(kind: u16, header: u16, body: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend(kind.to_le_bytes());
    bytes.extend(header.to_le_bytes());
    bytes.extend((8 + u32::try_from(body.len()).unwrap()).to_le_bytes());
    bytes.extend_from_slice(body);
    bytes
}

fn pool(strings: &[&str], utf8: bool) -> Vec<u8> {
    let mut offsets = Vec::new();
    let mut data = Vec::new();
    for text in strings {
        offsets.extend(u32::try_from(data.len()).unwrap().to_le_bytes());
        if utf8 {
            for length in [text.chars().count(), text.len()] {
                if length > 0x7f {
                    data.extend((0x8000 | u16::try_from(length).unwrap()).to_be_bytes());
                } else {
                    data.push(u8::try_from(length).unwrap());
                }
            }
            data.extend(text.as_bytes());
            data.push(0);
        } else {
            let units: Vec<u16> = text.encode_utf16().collect();
            if units.len() > 0x7fff {
                let length = u32::try_from(units.len()).unwrap() | 0x8000_0000;
                data.extend(u16::try_from(length >> 16).unwrap().to_le_bytes());
                data.extend(u16::try_from(length & 0xffff).unwrap().to_le_bytes());
            } else {
                data.extend(u16::try_from(units.len()).unwrap().to_le_bytes());
            }
            for unit in units {
                data.extend(unit.to_le_bytes());
            }
            data.extend([0, 0]);
        }
    }
    let table = u32::try_from(28 + offsets.len()).unwrap();
    let mut body = Vec::new();
    body.extend(u32::try_from(strings.len()).unwrap().to_le_bytes());
    body.extend(0_u32.to_le_bytes());
    body.extend((if utf8 { UTF8_POOL } else { 0 }).to_le_bytes());
    body.extend(table.to_le_bytes());
    body.extend(0_u32.to_le_bytes());
    body.extend(offsets);
    body.extend(data);
    chunk(STRING_POOL_CHUNK, 28, &body)
}

/// One attribute: namespace, name, raw value and the typed value's type and data.
type Attribute = (u32, u32, u32, u8, u32);

fn element(name: u32, attributes: &[Attribute]) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend(0_u32.to_le_bytes());
    body.extend(NONE.to_le_bytes());
    body.extend(NONE.to_le_bytes());
    body.extend(name.to_le_bytes());
    body.extend(20_u16.to_le_bytes());
    body.extend(20_u16.to_le_bytes());
    body.extend(u16::try_from(attributes.len()).unwrap().to_le_bytes());
    body.extend([0; 6]);
    for (namespace, name, raw, kind, data) in attributes {
        body.extend(namespace.to_le_bytes());
        body.extend(name.to_le_bytes());
        body.extend(raw.to_le_bytes());
        body.extend(8_u16.to_le_bytes());
        body.extend([0, *kind]);
        body.extend(data.to_le_bytes());
    }
    chunk(START_ELEMENT_CHUNK, 16, &body)
}

fn manifest(strings: &[&str], utf8: bool, root: &[u8]) -> Vec<u8> {
    let mut body = pool(strings, utf8);
    body.extend(chunk(0x0180, 8, &[0; 4]));
    body.extend_from_slice(root);
    chunk(FILE_CHUNK, 8, &body)
}

/// A manifest whose root element `name` carries `package` as a raw value.
fn raw_manifest(name: &str, package: &str, utf8: bool) -> Vec<u8> {
    manifest(
        &["package", name, package],
        utf8,
        &element(1, &[(NO_NAMESPACE, 0, 2, STRING_TYPE, 2)]),
    )
}

fn apk(entries: &[(&str, &[u8])]) -> Cursor<Vec<u8>> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in entries {
        writer
            .start_file(
                *name,
                SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
            )
            .unwrap();
        writer.write_all(bytes).unwrap();
    }
    Cursor::new(writer.finish().unwrap().into_inner())
}

#[test]
fn the_package_of_either_pool_encoding_is_read() {
    for utf8 in [false, true] {
        let bytes = raw_manifest("manifest", "moe.tarsin.ehviewer", utf8);
        assert_eq!(
            parse(&bytes).as_deref(),
            Some("moe.tarsin.ehviewer"),
            "{utf8}"
        );
    }
}

#[test]
fn long_and_non_ascii_names_are_read() {
    let long = "a".repeat(200);
    for utf8 in [false, true] {
        assert_eq!(
            parse(&raw_manifest("manifest", &long, utf8)),
            Some(long.clone())
        );
        assert_eq!(
            parse(&raw_manifest("manifest", "é.ü", utf8)).as_deref(),
            Some("é.ü")
        );
    }
    let huge = "b".repeat(0x8001);
    assert_eq!(parse(&raw_manifest("manifest", &huge, false)), Some(huge));
}

#[test]
fn a_typed_string_value_is_read_when_the_raw_value_is_absent() {
    let bytes = manifest(
        &["package", "manifest", "typed.id"],
        false,
        &element(1, &[(NO_NAMESPACE, 0, NONE, STRING_TYPE, 2)]),
    );
    assert_eq!(parse(&bytes).as_deref(), Some("typed.id"));
    let integer = manifest(
        &["package", "manifest"],
        false,
        &element(1, &[(NO_NAMESPACE, 0, NONE, 0x10, 7)]),
    );
    assert_eq!(parse(&integer), None);
}

#[test]
fn other_attributes_come_first_and_namespaced_ones_are_skipped() {
    let bytes = manifest(
        &["package", "manifest", "wanted", "versionCode", "other.id"],
        false,
        &element(
            1,
            &[
                (NO_NAMESPACE, 3, NONE, 0x10, 5),
                (0, 0, 4, STRING_TYPE, 4),
                (NO_NAMESPACE, 0, 2, STRING_TYPE, 2),
            ],
        ),
    );
    assert_eq!(parse(&bytes).as_deref(), Some("wanted"));
}

#[test]
fn a_manifest_that_does_not_name_a_package_is_refused() {
    let wrong_root = raw_manifest("application", "x.y", false);
    let no_attribute = manifest(&["manifest"], false, &element(0, &[]));
    let wrong_name = manifest(
        &["manifest", "label", "x"],
        false,
        &element(0, &[(NO_NAMESPACE, 1, 2, STRING_TYPE, 2)]),
    );
    let out_of_pool = manifest(
        &["package", "manifest"],
        false,
        &element(1, &[(NO_NAMESPACE, 0, 9, STRING_TYPE, 9)]),
    );
    let no_element = manifest(&["manifest"], false, &[]);
    for bytes in [
        wrong_root,
        no_attribute,
        wrong_name,
        out_of_pool,
        no_element,
    ] {
        assert_eq!(parse(&bytes), None);
    }
}

#[test]
fn malformed_chunks_are_refused_at_every_cut() {
    let good = raw_manifest("manifest", "x.y", false);
    assert!(parse(&good).is_some());
    for length in 0..good.len() {
        assert_eq!(parse(&good[..length]), None, "cut at {length}");
    }
    let mut wrong_type = good.clone();
    wrong_type[0] = 9;
    assert_eq!(parse(&wrong_type), None);
    let mut empty_chunk = good.clone();
    empty_chunk[12..16].copy_from_slice(&0_u32.to_le_bytes());
    assert_eq!(parse(&empty_chunk), None);
}

#[test]
fn an_attribute_narrower_than_its_fields_is_refused() {
    let mut bytes = raw_manifest("manifest", "x.y", false);
    let start = 8 + pool(&["package", "manifest", "x.y"], false).len() + 12;
    bytes[start + 16 + 10..start + 16 + 12].copy_from_slice(&4_u16.to_le_bytes());
    assert_eq!(parse(&bytes), None);
}

#[test]
fn a_utf16_pool_with_a_lone_surrogate_is_refused() {
    let mut bytes = raw_manifest("manifest", "x.y", false);
    let at = bytes.windows(2).position(|pair| pair == [b'x', 0]).unwrap();
    bytes[at..at + 2].copy_from_slice(&[0, 0xd8]);
    assert_eq!(parse(&bytes), None);
}

#[test]
fn a_utf8_pool_with_invalid_bytes_is_refused() {
    let mut bytes = raw_manifest("manifest", "abc", true);
    let at = bytes.windows(3).position(|text| text == b"abc").unwrap();
    bytes[at] = 0xff;
    assert_eq!(parse(&bytes), None);
}

#[test]
fn the_package_name_comes_from_the_manifest_member_of_the_apk() {
    let manifest = raw_manifest("manifest", "moe.tarsin.ehviewer.rust.prototype", true);
    let mut source = apk(&[("classes.dex", b"dex"), (MANIFEST, &manifest)]);
    assert_eq!(
        package_name(&mut source).unwrap(),
        "moe.tarsin.ehviewer.rust.prototype"
    );
}

#[test]
fn an_apk_without_a_usable_manifest_is_refused() {
    let broken = apk(&[(MANIFEST, b"not a manifest")]);
    let missing = apk(&[("classes.dex", b"dex")]);
    let nested = apk(&[("res/AndroidManifest.xml", b"x")]);
    for mut source in [broken, missing, nested] {
        assert!(matches!(
            package_name(&mut source),
            Err(UpdatePackageError::Manifest)
        ));
    }
    assert!(package_name(&mut Cursor::new(b"not a zip".to_vec())).is_err());
}

#[test]
fn a_manifest_over_the_limit_is_refused() {
    let large = vec![0; usize::try_from(MAX_MANIFEST_BYTES).unwrap() + 1];
    assert!(matches!(
        package_name(&mut apk(&[(MANIFEST, &large)])),
        Err(UpdatePackageError::Manifest)
    ));
}
