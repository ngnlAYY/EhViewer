//! A minimal APK: a zip with a binary manifest that declares a package.

use std::io::{Cursor, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

fn chunk(kind: u16, header: u16, body: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend(kind.to_le_bytes());
    bytes.extend(header.to_le_bytes());
    bytes.extend((8 + u32::try_from(body.len()).unwrap()).to_le_bytes());
    bytes.extend_from_slice(body);
    bytes
}

/// A binary manifest whose root element declares the package `package`.
fn manifest(package: &str) -> Vec<u8> {
    let mut offsets = Vec::new();
    let mut data = Vec::new();
    for text in ["package", "manifest", package] {
        offsets.extend(u32::try_from(data.len()).unwrap().to_le_bytes());
        data.extend(u16::try_from(text.len()).unwrap().to_le_bytes());
        for unit in text.encode_utf16() {
            data.extend(unit.to_le_bytes());
        }
        data.extend([0, 0]);
    }
    let mut pool = Vec::new();
    pool.extend(3_u32.to_le_bytes());
    pool.extend(0_u32.to_le_bytes());
    pool.extend(0_u32.to_le_bytes());
    pool.extend(u32::try_from(28 + offsets.len()).unwrap().to_le_bytes());
    pool.extend(0_u32.to_le_bytes());
    pool.extend(offsets);
    pool.extend(data);
    let mut element = Vec::new();
    element.extend(0_u32.to_le_bytes());
    for value in [u32::MAX, u32::MAX, 1] {
        element.extend(value.to_le_bytes());
    }
    element.extend([20, 0, 20, 0, 1, 0, 0, 0, 0, 0, 0, 0]);
    element.extend(u32::MAX.to_le_bytes());
    element.extend(0_u32.to_le_bytes());
    element.extend(2_u32.to_le_bytes());
    element.extend([8, 0, 0, 3]);
    element.extend(2_u32.to_le_bytes());
    let mut file = chunk(1, 28, &pool);
    file.extend(chunk(0x0102, 16, &element));
    chunk(3, 8, &file)
}

/// An APK of the application `package`.
pub(super) fn apk(package: &str) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, bytes) in [
        ("classes.dex", b"dex".to_vec()),
        ("AndroidManifest.xml", manifest(package)),
    ] {
        writer.start_file(name, options).unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}
