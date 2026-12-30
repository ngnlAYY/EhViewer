use std::ffi::OsStr;
use std::fs::{File, OpenOptions};
use std::io::{self, Cursor, Read, Seek, SeekFrom, Write};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::FileExt;
use std::sync::atomic::{AtomicU64, Ordering};

use super::copy::copy_exact;
use super::scan::{self, detect};
use super::*;
use crate::archive_filters::ReplayMeter;

static FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

const RAR4: &[u8] = include_bytes!("../../test_data/rar4-images.rar");
const RAR5: &[u8] = include_bytes!("../../test_data/rar5-images.rar");
const RAR4_ENCRYPTED: &[u8] = include_bytes!("../../test_data/rar4-encrypted-images.rar");
const RAR5_ENCRYPTED: &[u8] = include_bytes!("../../test_data/rar5-encrypted-images.rar");
const SEVEN_ZIP: &[u8] = include_bytes!("../../test_data/images.7z");
const SEVEN_ZIP_PPMD: &[u8] = include_bytes!("../../test_data/ppmd-images.7z");
const SEVEN_ZIP_ENCRYPTED: &[u8] = include_bytes!("../../test_data/encrypted-images.7z");
const ZIP_ENCRYPTED: &[u8] = include_bytes!("../../test_data/encrypted-images.zip");
const TAR: &[u8] = include_bytes!("../../test_data/images.tar");
const MIXED_ZIP: &[u8] = include_bytes!("../production_zip/test_data/mixed.zip");
const LZMA_ZIP: &[u8] = include_bytes!("../production_zip/test_data/lzma.zip");
const NESTED_TAR: &[u8] = include_bytes!("../production_zip/test_data/nested.tar");
const STORED_ZIP_GZ: &[u8] = include_bytes!("../production_zip/test_data/stored.zip.gz");
const TAR_GZ: &[u8] = include_bytes!("../production_tar/test_data/images.tar.gz");
const TAR_XZ: &[u8] = include_bytes!("../production_tar/test_data/images.tar.xz");
const TAR_GZ_XZ: &[u8] = include_bytes!("../production_tar/test_data/images.tar.gz.xz");
const MIXED_ZIP_GZ: &[u8] = include_bytes!("../production_tar/test_data/mixed.zip.gz");
const MIXED_ZIP_XZ: &[u8] = include_bytes!("../production_tar/test_data/mixed.zip.xz");
const AES_ZIP_GZ: &[u8] = include_bytes!("../production_tar/test_data/aes.zip.gz");
const AES_ZIP_XZ: &[u8] = include_bytes!("../production_tar/test_data/aes.zip.xz");
const PAGE: &[u8] = b"archive-v2-page\n";

/// A file with the bytes, already unlinked and with a name that says nothing
/// about its format.
fn fixture_file(bytes: &[u8]) -> File {
    let id = FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "ehviewer-image-archive-{}-{id}.misleading",
        std::process::id()
    ));
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)
        .unwrap();
    file.write_all(bytes).unwrap();
    file.seek(SeekFrom::Start(0)).unwrap();
    std::fs::remove_file(path).unwrap();
    file
}

fn tar_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    for (name, data) in entries {
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        builder.append_data(&mut header, name, *data).unwrap();
    }
    builder.into_inner().unwrap()
}

fn assert_plain(fixture: &[u8], count: usize, expected: &[u8]) {
    let mut archive = ImageArchive::open_spooling(fixture_file(fixture), false, None).unwrap();
    assert!(!archive.needs_password());
    assert_eq!(archive.entries().len(), count);
    assert_ne!(archive.entry(0).unwrap().name, "");
    archive.extract(0).unwrap();
    assert_eq!(archive.entry(0).unwrap().extension, "png");
    assert_eq!(archive.entry(0).unwrap().size, expected.len() as u64);
    let mut output = Vec::new();
    assert_eq!(
        archive.extract_to(0, &mut output).unwrap(),
        expected.len() as u64
    );
    assert_eq!(output, expected);
    assert_eq!(archive.extract(0).unwrap(), expected);
}

fn assert_encrypted(fixture: &[u8], password: &[u8], expected: &[u8]) {
    let mut archive = ImageArchive::open_spooling(fixture_file(fixture), false, None).unwrap();
    assert!(archive.needs_password());
    assert!(archive.entries().is_empty());
    assert!(matches!(
        archive.entry(0),
        Err(ImageArchiveError::PasswordRequired)
    ));
    assert!(matches!(
        archive.extract(0),
        Err(ImageArchiveError::PasswordRequired)
    ));
    assert!(!archive.provide_password(b"wrong").unwrap());
    assert!(archive.needs_password());
    assert!(archive.provide_password(password).unwrap());
    assert!(!archive.needs_password());
    assert!(archive.provide_password(b"anything now").unwrap());
    assert_eq!(archive.extract(0).unwrap(), expected);
}

#[test]
fn outer_tar_and_filters_take_priority_over_nested_zip_footers() {
    for (bytes, expected) in [(NESTED_TAR, Kind::Tar), (STORED_ZIP_GZ, Kind::Filtered)] {
        let mut source = fixture_file(bytes);
        source.seek(SeekFrom::Start(7)).unwrap();
        let kind = detect(&mut source).unwrap();
        assert_eq!(
            std::mem::discriminant(&kind),
            std::mem::discriminant(&expected)
        );
        assert_eq!(source.stream_position().unwrap(), 7);
    }
}

#[test]
fn formats_are_told_apart_by_content() {
    for (bytes, expected) in [
        (RAR4, Kind::Rar),
        (RAR5, Kind::Rar),
        (SEVEN_ZIP, Kind::SevenZip),
        (TAR, Kind::Tar),
        (TAR_XZ, Kind::Filtered),
        (MIXED_ZIP, Kind::Zip),
        (ZIP_ENCRYPTED, Kind::Zip),
        (b"PK\x05\x06 an empty archive".as_slice(), Kind::Zip),
        (b"PK\x07\x08 a spanned archive".as_slice(), Kind::Zip),
        (b"no format".as_slice(), Kind::Tar),
        (b"".as_slice(), Kind::Tar),
    ] {
        let kind = detect(&mut fixture_file(bytes)).unwrap();
        assert_eq!(
            std::mem::discriminant(&kind),
            std::mem::discriminant(&expected)
        );
    }
}

#[test]
fn zip_keeps_order_metadata_and_the_file_position() {
    let mut source = fixture_file(MIXED_ZIP);
    source.seek(SeekFrom::Start(7)).unwrap();
    let mut archive = ImageArchive::open_spooling(source.try_clone().unwrap(), true, None).unwrap();
    assert_eq!(source.stream_position().unwrap(), 7);
    assert_eq!(archive.entries().len(), 3);
    for (index, (name, expected)) in [
        ("PAGE0.PNG", b"upper".as_slice()),
        ("page2.png", b"two".as_slice()),
        ("page10.jpg", b"ten".as_slice()),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(archive.entry(index).unwrap().name, name);
        let mut output = Vec::new();
        archive.extract_to(index, &mut output).unwrap();
        assert_eq!(output, expected);
        archive.extract(index).unwrap();
        assert_eq!(source.stream_position().unwrap(), 7);
    }
    assert!(matches!(
        archive.entry(3),
        Err(ImageArchiveError::OutOfRange { index: 3, count: 3 })
    ));
}

#[test]
fn tar_and_nested_filters_restore_the_file_position() {
    for bytes in [TAR, TAR_GZ, TAR_XZ, TAR_GZ_XZ] {
        let mut source = fixture_file(bytes);
        source.seek(SeekFrom::Start(7)).unwrap();
        let mut archive =
            ImageArchive::open_spooling(source.try_clone().unwrap(), true, None).unwrap();
        assert_eq!(source.stream_position().unwrap(), 7);
        assert_eq!(archive.entries().len(), 1);
        assert_eq!(archive.extract(0).unwrap(), PAGE);
        assert_eq!(source.stream_position().unwrap(), 7);
    }
}

#[test]
fn filtered_zip_keeps_metadata_order_passwords_and_outer_integrity() {
    for bytes in [MIXED_ZIP_GZ, MIXED_ZIP_XZ] {
        let mut archive = ImageArchive::open_spooling(fixture_file(bytes), true, None).unwrap();
        assert_eq!(archive.entries().len(), 3);
        assert_eq!(archive.entry(1).unwrap().name, "page2.png");
        archive.extract(1).unwrap();
    }
    for bytes in [AES_ZIP_GZ, AES_ZIP_XZ] {
        assert_encrypted(bytes, b"secret", PAGE);
    }
    let mut bytes = TAR_GZ.to_vec();
    let end = bytes.len() - 5;
    bytes[end] ^= 1;
    assert!(ImageArchive::open_spooling(fixture_file(&bytes), false, None).is_err());
}

#[test]
fn zip_validates_zipcrypto_and_lzma() {
    assert_encrypted(ZIP_ENCRYPTED, b"secret", PAGE);
    assert_plain(LZMA_ZIP, 1, PAGE);
}

#[test]
fn rar4_rar5_and_7z_extract_by_content() {
    assert_plain(RAR4, 2, b"test text document\r\n");
    assert_plain(RAR5, 1, b"hello libarchive test suite!\n");
    assert_plain(SEVEN_ZIP, 1, PAGE);
}

#[test]
fn encrypted_rar_and_7z_reject_wrong_passwords_and_extract_with_the_right_one() {
    assert_encrypted(RAR4_ENCRYPTED, b"password", b"This is from a.txt");
    assert_encrypted(RAR5_ENCRYPTED, b"password", b"This is from a.txt");
    assert_encrypted(SEVEN_ZIP_ENCRYPTED, b"secret", PAGE);
}

#[test]
fn a_password_the_decoder_cannot_take_is_an_error_not_a_rejection() {
    let mut zip = ImageArchive::open_spooling(fixture_file(ZIP_ENCRYPTED), false, None).unwrap();
    assert!(matches!(
        zip.provide_password(b"sec\0ret"),
        Err(ImageArchiveError::InvalidPassword)
    ));
    let mut seven =
        ImageArchive::open_spooling(fixture_file(SEVEN_ZIP_ENCRYPTED), false, None).unwrap();
    assert!(matches!(
        seven.provide_password(b"\xff\xfe"),
        Err(ImageArchiveError::PasswordNotUtf8)
    ));
    assert!(seven.needs_password());
}

#[test]
fn archives_without_usable_images_fail_to_open() {
    let notes = tar_of(&[("notes.txt", b"text")]);
    assert!(matches!(
        ImageArchive::open_spooling(fixture_file(&notes), false, None),
        Err(ImageArchiveError::NoImages)
    ));
    let hollow = tar_of(&[("a.png", b"")]);
    assert!(matches!(
        ImageArchive::open_spooling(fixture_file(&hollow), false, None),
        Err(ImageArchiveError::EmptyEntry)
    ));
    assert!(ImageArchive::open_spooling(fixture_file(&[7_u8; 2000]), false, None).is_err());
    assert!(ImageArchive::open_spooling(fixture_file(b""), false, None).is_err());
}

#[test]
fn corrupt_rar_and_7z_archives_fail_with_their_step() {
    for (bytes, step) in [
        (
            b"Rar!\x1a\x07\x01\x00 and the rest".as_slice(),
            "Failed to parse RAR archive",
        ),
        (
            b"7z\xbc\xaf\x27\x1c and the rest".as_slice(),
            "Failed to parse 7z archive",
        ),
    ] {
        let error = ImageArchive::open_spooling(fixture_file(bytes), false, None).unwrap_err();
        assert!(error.to_string().starts_with(step), "{error}");
    }
    let mut damaged = RAR5.to_vec();
    let last = damaged.len() - 1;
    damaged[last / 2] ^= 0xff;
    damaged[last - 20] ^= 0xff;
    let mut archive = ImageArchive::open_spooling(fixture_file(&damaged), false, None);
    if let Ok(archive) = &mut archive {
        assert!(archive.extract(0).is_err());
    }
}

#[test]
fn a_member_over_the_extraction_limit_fails_the_open() {
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    archive
        .start_file(
            "big.png",
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored),
        )
        .unwrap();
    archive.write_all(&[1; 64]).unwrap();
    let mut data = archive.finish().unwrap().into_inner();
    let declared = 600_u32 << 20;
    for at in 0..data.len() - 4 {
        if data[at..at + 4] == 64_u32.to_le_bytes() {
            data[at..at + 4].copy_from_slice(&declared.to_le_bytes());
        }
    }
    assert!(matches!(
        ImageArchive::open_spooling(fixture_file(&data), false, None),
        Err(ImageArchiveError::EntryTooLarge)
    ));
}

struct Broken;
impl Read for Broken {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::other("read"))
    }
}
impl Write for Broken {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::other("write"))
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct Full;
impl Write for Full {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::other("full"))
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn the_copy_checks_the_declared_size_and_reports_both_sides() {
    let mut out = Vec::new();
    assert_eq!(copy_exact(&mut &b"abc"[..], &mut out, 3).unwrap(), 3);
    assert!(matches!(
        copy_exact(&mut &b"abcd"[..], &mut out, 3),
        Err(ImageArchiveError::SizeExceeded)
    ));
    assert!(matches!(
        copy_exact(&mut &b"ab"[..], &mut out, 3),
        Err(ImageArchiveError::SizeMismatch)
    ));
    let error = copy_exact(&mut Broken, &mut out, 3).unwrap_err();
    assert_eq!(
        error.to_string(),
        "Failed to decode archive image entry: read"
    );
    let error = copy_exact(&mut &b"abc"[..], &mut Broken, 3).unwrap_err();
    assert_eq!(
        error.to_string(),
        "Failed to write decoded archive image: write"
    );
}

#[test]
fn a_failing_output_stops_rar_and_7z_extraction() {
    for fixture in [RAR4, RAR5, SEVEN_ZIP] {
        let mut archive = ImageArchive::open_spooling(fixture_file(fixture), false, None).unwrap();
        assert!(matches!(
            archive.extract_to(0, &mut Full),
            Err(ImageArchiveError::Write(_))
        ));
        assert_eq!(
            archive.extract(0).unwrap().len() as u64,
            archive.entry(0).unwrap().size
        );
    }
}

#[test]
fn sorting_is_natural_only_when_asked() {
    let archive = tar_of(&[("p10.png", b"a"), ("p2.png", b"b"), ("p1.png", b"c")]);
    let names = |sort| {
        ImageArchive::open_spooling(fixture_file(&archive), sort, None)
            .unwrap()
            .entries()
            .iter()
            .map(|entry| entry.name.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(names(true), ["p1.png", "p2.png", "p10.png"]);
    assert_eq!(names(false), ["p10.png", "p2.png", "p1.png"]);
}

/// A 7z archive that stores its members without compression: the `directories`
/// first, then the `files` in one solid block. Names and contents stay short
/// enough for one-byte numbers.
fn seven_zip_of(directories: &[&str], files: &[(&str, &[u8])], crc_offset: u32) -> Vec<u8> {
    let packed = files
        .iter()
        .flat_map(|(_, data)| data.iter().copied())
        .collect();
    // The copy coder: a one-byte id and no properties.
    seven_zip_with(&[0x01, 0x00], packed, directories, files, &[], crc_offset)
}

/// Like `seven_zip_of`, but the block is an LZMA2 stream of uncompressed
/// chunks whose coder declares the dictionary of `property`.
fn lzma2_seven_zip_of(files: &[(&str, &[u8])], property: u8) -> Vec<u8> {
    let mut packed = Vec::new();
    for (index, (_, data)) in files.iter().enumerate() {
        // The first chunk resets the dictionary.
        packed.push(if index == 0 { 0x01 } else { 0x02 });
        packed.extend(u16::try_from(data.len() - 1).unwrap().to_be_bytes());
        packed.extend_from_slice(data);
    }
    packed.push(0x00);
    seven_zip_with(&[0x21, 0x21, 0x01, property], packed, &[], files, &[], 0)
}

/// A 7z archive whose one block is `packed`, decoded by `coder` into the
/// `files`. `attributes` holds one word for every entry, or none.
fn seven_zip_with(
    coder: &[u8],
    packed: Vec<u8>,
    directories: &[&str],
    files: &[(&str, &[u8])],
    attributes: &[u32],
    crc_offset: u32,
) -> Vec<u8> {
    fn number(value: usize) -> Vec<u8> {
        let value = u16::try_from(value).unwrap();
        if value < 0x80 {
            vec![u8::try_from(value).unwrap()]
        } else {
            vec![
                0x80 | u8::try_from(value >> 8).unwrap(),
                (value & 0xff) as u8,
            ]
        }
    }
    let unpacked = files.iter().map(|(_, data)| data.len()).sum();
    let mut header = vec![0x01, 0x04, 0x06];
    header.extend(number(0));
    header.extend(number(1));
    header.push(0x09);
    header.extend(number(packed.len()));
    header.extend([0x00, 0x07, 0x0b]);
    header.extend(number(1));
    header.extend([0x00]);
    header.extend(number(1));
    header.extend_from_slice(coder);
    header.push(0x0c);
    header.extend(number(unpacked));
    header.extend([0x00, 0x08, 0x0d]);
    header.extend(number(files.len()));
    header.push(0x09);
    for (_, data) in &files[..files.len() - 1] {
        header.extend(number(data.len()));
    }
    header.extend([0x0a, 0x01]);
    for (_, data) in files {
        header.extend((crc32fast::hash(data) + crc_offset).to_le_bytes());
    }
    header.extend([0x00, 0x00, 0x05]);
    let total = directories.len() + files.len();
    header.extend(number(total));
    if !directories.is_empty() {
        let mut bits = vec![0u8; total.div_ceil(8)];
        for index in 0..directories.len() {
            bits[index / 8] |= 0x80 >> (index % 8);
        }
        header.push(0x0e);
        header.extend(number(bits.len()));
        header.extend(bits);
    }
    let names: Vec<u8> = directories
        .iter()
        .copied()
        .chain(files.iter().map(|(name, _)| *name))
        .flat_map(|name| name.encode_utf16().chain([0]).flat_map(u16::to_le_bytes))
        .collect();
    header.push(0x11);
    header.extend(number(names.len() + 1));
    header.push(0x00);
    header.extend(names);
    if !attributes.is_empty() {
        header.push(0x15);
        header.extend(number(2 + 4 * attributes.len()));
        // Every entry has one, stored here.
        header.extend([0x01, 0x00]);
        header.extend(attributes.iter().flat_map(|word| word.to_le_bytes()));
    }
    header.extend([0x00, 0x00]);
    let mut start = Vec::new();
    start.extend((packed.len() as u64).to_le_bytes());
    start.extend((header.len() as u64).to_le_bytes());
    start.extend(crc32fast::hash(&header).to_le_bytes());
    let mut archive = b"7z\xbc\xaf\x27\x1c\x00\x04".to_vec();
    archive.extend(crc32fast::hash(&start).to_le_bytes());
    archive.extend(start);
    archive.extend(packed);
    archive.extend(header);
    archive
}

fn replace_contents(file: &File, bytes: &[u8]) {
    file.set_len(0).unwrap();
    file.write_all_at(bytes, 0).unwrap();
}

#[test]
fn seven_zip_members_are_counted_among_the_streams_after_directories() {
    let bytes = seven_zip_of(
        &["dir"],
        &[
            ("dir/a.png", b"one"),
            ("notes.txt", b"text"),
            ("dir/b.png", b"two"),
        ],
        0,
    );
    let mut archive = ImageArchive::open_spooling(fixture_file(&bytes), false, None).unwrap();
    assert_eq!(archive.entries().len(), 2);
    assert!(!archive.needs_password());
    assert_eq!(archive.extract(0).unwrap(), b"one");
    assert_eq!(archive.extract(1).unwrap(), b"two");
    assert_eq!(archive.entry(1).unwrap().name, "dir/b.png");
    let no_directory = seven_zip_of(&[], &[("a.png", b"one")], 0);
    assert_eq!(
        ImageArchive::open_spooling(fixture_file(&no_directory), false, None)
            .unwrap()
            .entries()
            .len(),
        1
    );
}

#[test]
fn a_seven_zip_unix_symbolic_link_with_an_image_name_is_not_a_page() {
    // The high half of the attributes is a Unix file mode only beside the flag
    // of the Unix extension.
    const UNIX_EXTENSION: u32 = 0x8000;
    const SYMBOLIC_LINK: u32 = 0o120_777 << 16;
    const REGULAR: u32 = 0o100_644 << 16;
    let files: [(&str, &[u8]); 3] = [("link.png", b"a.png"), ("a.png", b"one"), ("b.png", b"two")];
    let bytes = seven_zip_with(
        &[0x01, 0x00],
        b"a.pngonetwo".to_vec(),
        &[],
        &files,
        &[
            UNIX_EXTENSION | SYMBOLIC_LINK,
            UNIX_EXTENSION | REGULAR,
            SYMBOLIC_LINK,
        ],
        0,
    );
    let mut archive = ImageArchive::open_spooling(fixture_file(&bytes), false, None).unwrap();
    let names: Vec<_> = archive.entries().iter().map(|entry| &entry.name).collect();
    assert_eq!(names, ["a.png", "b.png"]);
    assert_eq!(archive.extract(0).unwrap(), b"one");
    assert_eq!(archive.extract(1).unwrap(), b"two");
}

#[test]
fn seven_zip_checksum_and_replacement_failures_are_errors() {
    let bad = seven_zip_of(&[], &[("a.png", b"one"), ("b.png", b"two")], 1);
    let mut archive = ImageArchive::open_spooling(fixture_file(&bad), false, None).unwrap();
    let error = archive.extract(0).unwrap_err();
    assert!(error.to_string().starts_with("Failed to"), "{error}");

    let file = fixture_file(SEVEN_ZIP);
    let mut archive = ImageArchive::open_spooling(file.try_clone().unwrap(), false, None).unwrap();
    replace_contents(&file, &[9; 64]);
    assert!(archive.extract(0).is_err());

    let two = seven_zip_of(&[], &[("a.png", b"one"), ("b.png", b"two")], 0);
    let file = fixture_file(&two);
    let mut archive = ImageArchive::open_spooling(file.try_clone().unwrap(), false, None).unwrap();
    replace_contents(&file, SEVEN_ZIP);
    assert!(archive.extract(1).is_err());
}

#[test]
fn a_seven_zip_member_name_that_climbs_out_fails_the_extraction() {
    let bytes = seven_zip_of(&[], &[("../a.png", b"one"), ("b.png", b"two")], 0);
    let mut archive = ImageArchive::open_spooling(fixture_file(&bytes), false, None).unwrap();
    let error = archive.extract(1).unwrap_err();
    assert!(error.to_string().contains("unsafe entry path"), "{error}");
}

#[test]
fn a_member_of_a_plain_rar_archive_is_decoded_alone() {
    for bytes in [RAR4, RAR5] {
        let file = fixture_file(bytes);
        let path = format!("/proc/self/fd/{}", file.as_raw_fd());
        let archive = rars::ArchiveReader::read_path(path).unwrap();
        let members = archive.members().count();
        for position in 0..members {
            let alone = rar::only_member(&archive, position).unwrap();
            let names: Vec<_> = alone.members().map(|member| member.meta.name).collect();
            let whole = archive.members().nth(position).unwrap().meta.name;
            assert_eq!(names, [whole]);
        }
        assert!(rar::only_member(&archive, members).is_none());
    }
    // The second image follows a link in the archive's order.
    let mut archive = ImageArchive::open_spooling(fixture_file(RAR4), false, None).unwrap();
    assert_eq!(archive.extract(1).unwrap(), b"test text document\r\n");
}

fn rar13_entry<'a>(name: &'a [u8], data: &'a [u8]) -> rars::rar13::StoredEntry<'a> {
    rars::rar13::StoredEntry {
        name,
        data,
        file_time: 0,
        file_attr: 0x20,
        password: None,
        file_comment: None,
    }
}

#[test]
fn a_member_of_a_rar_1_3_archive_is_decoded_alone() {
    let bytes = rars::rar13::write_stored_archive(
        &[
            rar13_entry(b"a.png", b"alpha"),
            rar13_entry(b"b.png", b"beta"),
        ],
        rars::rar13::WriterOptions::default(),
    )
    .unwrap();
    let archive = rars::ArchiveReader::read_owned(bytes).unwrap();
    let alone = rar::only_member(&archive, 1).unwrap();
    let names: Vec<_> = alone.members().map(|member| member.meta.name).collect();
    assert_eq!(names, [b"b.png".to_vec()]);
    assert!(rar::only_member(&archive, 2).is_none());
    let mut output = Vec::new();
    assert_eq!(rar::extract(&archive, None, 1, 4, &mut output).unwrap(), 4);
    assert_eq!(output, b"beta");
}

#[test]
fn a_member_that_continues_in_another_volume_is_not_decoded_alone() {
    let volumes = rars::rar13::write_stored_volumes(
        rar13_entry(b"a.png", b"split over volumes"),
        rars::rar13::WriterOptions::default(),
        8,
    )
    .unwrap();
    assert!(volumes.len() > 1);
    let first = rars::ArchiveReader::read_owned(volumes[0].clone()).unwrap();
    assert_eq!(first.members().count(), 1);
    assert!(rar::only_member(&first, 0).is_none());
}

#[test]
fn a_solid_member_of_a_rar5_archive_is_not_decoded_alone() {
    /// The solid bit of a RAR 5 member's compression information.
    const SOLID: u64 = 0x40;
    let mut archive = rars::ArchiveReader::read_owned(RAR5.to_vec()).unwrap();
    let rars::Archive::Rar50Plus(parsed) = &mut archive else {
        panic!("the fixture is a RAR 5 archive");
    };
    for block in &mut parsed.blocks {
        if let rars::rar50::Block::File(file) = block {
            file.compression_info |= SOLID;
        }
    }
    for position in 0..archive.members().count() {
        assert!(rar::only_member(&archive, position).is_none());
    }
}

#[test]
fn rar_replacement_and_damage_failures_are_errors() {
    let file = fixture_file(RAR4);
    let mut archive = ImageArchive::open_spooling(file.try_clone().unwrap(), false, None).unwrap();
    replace_contents(&file, &[9; 64]);
    assert!(archive.extract(0).is_err());

    for fixture in [RAR4, RAR5] {
        let detected = (0..fixture.len()).any(|at| {
            let mut damaged = fixture.to_vec();
            damaged[at] ^= 0x55;
            ImageArchive::open_spooling(fixture_file(&damaged), false, None).is_ok_and(
                |mut archive| (0..archive.entries().len()).any(|i| archive.extract(i).is_err()),
            )
        });
        assert!(detected);
    }
}

#[test]
fn an_unlocked_archive_without_images_is_an_error() {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    writer
        .start_file(
            "notes.txt",
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored)
                .with_aes_encryption(zip::AesMode::Aes256, "secret"),
        )
        .unwrap();
    writer.write_all(b"text").unwrap();
    let bytes = writer.finish().unwrap().into_inner();
    let mut archive = ImageArchive::open_spooling(fixture_file(&bytes), false, None).unwrap();
    assert!(archive.needs_password());
    assert!(matches!(
        archive.provide_password(b"secret"),
        Err(ImageArchiveError::NoImages)
    ));
}

#[test]
fn the_member_count_is_bounded() {
    scan::check_member_count(MAX_ARCHIVE_ENTRIES).unwrap();
    assert!(matches!(
        scan::check_member_count(MAX_ARCHIVE_ENTRIES + 1),
        Err(ImageArchiveError::TooManyEntries)
    ));
}

/// Bytes that do not compress, so a compressed stream stays long.
fn noise(seed: u64, length: usize) -> Vec<u8> {
    let mut state = seed;
    std::iter::repeat_with(|| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state.to_le_bytes()[0]
    })
    .take(length)
    .collect()
}

fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in entries {
        writer
            .start_file(
                *name,
                zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Stored),
            )
            .unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn gzip_of(bytes: &[u8]) -> Vec<u8> {
    let mut writer = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    writer.write_all(bytes).unwrap();
    writer.finish().unwrap()
}

#[test]
fn a_filtered_zip_reads_forward_past_the_decoder_buffers() {
    let first = noise(1, 150_000);
    let second = noise(2, 150_000);
    let bytes = gzip_of(&zip_of(&[("a.png", &first), ("b.png", &second)]));
    let mut archive = ImageArchive::open_spooling(fixture_file(&bytes), true, None).unwrap();
    assert_eq!(archive.extract(0).unwrap(), first);
    assert_eq!(archive.extract(1).unwrap(), second);
    assert_eq!(archive.extract(0).unwrap(), first);
}

/// The work meter of an archive that decodes its container as it reads it.
fn meter_of(archive: &ImageArchive) -> ReplayMeter {
    let ContainerCache::Tar(source) = &archive.cache else {
        panic!("a compressed tar keeps its source");
    };
    source.replay_meter().expect("the source is not spooled")
}

#[test]
fn a_compressed_tar_reads_forward_and_bounds_each_extraction_alone() {
    let (first, second, third) = (noise(1, 300_000), noise(2, 100_000), noise(3, 100_000));
    let bytes = gzip_of(&tar_of(&[
        ("a.png", &first),
        ("b.png", &second),
        ("c.png", &third),
    ]));
    let mut archive = ImageArchive::open_spooling(fixture_file(&bytes), true, None).unwrap();
    let meter = meter_of(&archive);
    assert_eq!(archive.extract(0).unwrap(), first);
    assert_eq!(archive.extract(1).unwrap(), second);
    assert!(meter.spent() < first.len() as u64, "{}", meter.spent());
    // Going back decodes from the start, which counts for that extraction only.
    for _ in 0..3 {
        assert_eq!(archive.extract(0).unwrap(), first);
        assert!(meter.spent() < 2 * first.len() as u64, "{}", meter.spent());
    }
    assert_eq!(archive.extract(2).unwrap(), third);
}

#[test]
fn a_spooled_container_is_read_at_any_position_and_leaves_no_file() {
    let directory = tempfile::tempdir().unwrap();
    let first = noise(1, 150_000);
    let second = noise(2, 150_000);
    let entries: &[(&str, &[u8])] = &[("a.png", &first), ("b.png", &second)];
    for container in [tar_of(entries), zip_of(entries)] {
        let mut source = fixture_file(&gzip_of(&container));
        source.seek(SeekFrom::Start(5)).unwrap();
        let mut archive =
            ImageArchive::open_spooling(source.try_clone().unwrap(), true, Some(directory.path()))
                .unwrap();
        assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 0);
        // The compressed file is no longer needed.
        replace_contents(&source, b"gone");
        assert_eq!(archive.extract(1).unwrap(), second);
        assert_eq!(archive.extract(0).unwrap(), first);
        assert_eq!(source.stream_position().unwrap(), 5);
    }
}

#[test]
fn a_spool_that_cannot_hold_the_stream_is_given_up() {
    let directory = tempfile::tempdir().unwrap();
    let mut spool = filtered::Spool::new(Some(directory.path()), 4);
    spool.write_all(b"four").unwrap();
    spool.flush().unwrap();
    let mut held = Vec::new();
    spool.into_file().unwrap().read_to_end(&mut held).unwrap();
    assert_eq!(held, b"four");

    let mut spool = filtered::Spool::new(Some(directory.path()), 4);
    spool.write_all(b"five!").unwrap();
    spool.write_all(b"more").unwrap();
    assert!(spool.into_file().is_none());

    let missing = directory.path().join("missing");
    assert!(
        filtered::Spool::new(Some(&missing), 4)
            .into_file()
            .is_none()
    );
    let mut archive =
        ImageArchive::open_spooling(fixture_file(TAR_GZ), false, Some(&missing)).unwrap();
    assert_eq!(archive.extract(0).unwrap(), PAGE);
}

#[test]
fn a_spool_leaves_space_free() {
    const MIB: u64 = 1024 * 1024;
    assert_eq!(filtered::spool_limit(None), 0);
    assert_eq!(filtered::spool_limit(Some(512 * MIB)), 0);
    assert_eq!(filtered::spool_limit(Some(612 * MIB)), 100 * MIB);
    assert_eq!(filtered::spool_limit(Some(u64::MAX)), 4096 * MIB);
}

#[test]
fn a_positioned_reader_ignores_the_shared_offset() {
    let mut shared = fixture_file(b"0123456789");
    let mut reader = filtered::Positioned::new(shared.try_clone().unwrap());
    assert_eq!(reader.seek(SeekFrom::End(-4)).unwrap(), 6);
    shared.seek(SeekFrom::Start(1)).unwrap();
    assert_eq!(reader.seek(SeekFrom::Current(1)).unwrap(), 7);
    let mut rest = Vec::new();
    reader.read_to_end(&mut rest).unwrap();
    assert_eq!(rest, b"789");
    assert!(reader.seek(SeekFrom::Current(-11)).is_err());
    assert_eq!(shared.stream_position().unwrap(), 1);
}

#[test]
fn a_solid_rar_archive_is_not_decoded_past_the_wanted_member() {
    /// The solid bit of a RAR 1.3 main header.
    const SOLID: u8 = 0x08;
    let mut bytes = rars::rar13::write_stored_archive(
        &[
            rar13_entry(b"a.png", b"alpha"),
            rar13_entry(b"b.png", b"beta"),
        ],
        rars::rar13::WriterOptions::default(),
    )
    .unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 0xff;
    let mut archive = rars::ArchiveReader::read_owned(bytes).unwrap();
    let rars::Archive::Rar13(parsed) = &mut archive else {
        panic!("the writer makes a RAR 1.3 archive");
    };
    parsed.main.flags |= SOLID;
    assert!(rar::only_member(&archive, 0).is_none());
    let mut output = Vec::new();
    assert_eq!(rar::extract(&archive, None, 0, 5, &mut output).unwrap(), 5);
    assert_eq!(output, b"alpha");
    // The damaged member itself still fails.
    assert!(rar::extract(&archive, None, 1, 4, &mut Vec::new()).is_err());
}

#[test]
fn a_seven_zip_dictionary_over_the_limit_fails_the_extraction() {
    // LZMA2 dictionary properties 29 and 34 declare 96 MiB and 512 MiB.
    let within = lzma2_seven_zip_of(&[("a.png", b"one")], 29);
    let mut archive = ImageArchive::open_spooling(fixture_file(&within), false, None).unwrap();
    assert_eq!(archive.extract(0).unwrap(), b"one");
    let over = lzma2_seven_zip_of(&[("a.png", b"one")], 34);
    let mut archive = ImageArchive::open_spooling(fixture_file(&over), false, None).unwrap();
    let error = archive.extract(0).unwrap_err();
    assert!(error.to_string().contains("memory"), "{error}");
}

#[test]
fn a_seven_zip_ppmd_model_over_the_limit_fails_the_extraction() {
    // Made by 7-Zip with a 16 MiB model.
    assert_plain(SEVEN_ZIP_PPMD, 1, b"ppmd page\nppmd page\nppmd page\n");
    // The PPMd coder declares the order, then the model size: 257 MiB.
    let mut coder = vec![0x23, 0x03, 0x04, 0x01, 0x05, 6];
    coder.extend((257_u32 << 20).to_le_bytes());
    let over = seven_zip_with(&coder, vec![0; 16], &[], &[("a.png", b"one")], &[], 0);
    let mut archive = ImageArchive::open_spooling(fixture_file(&over), false, None).unwrap();
    let error = archive.extract(0).unwrap_err();
    assert!(error.to_string().contains("memory"), "{error}");
}

/// The compression information of a compressed RAR 5 member with a 1 GiB
/// dictionary that builds on the members before it.
const RAR5_SOLID_1_GIB: u64 = 0x40 | (3 << 7) | (13 << 10);

/// A member of [`solid_rar5_of`]: its name, compression information, declared
/// size, packed bytes and header records.
struct Rar5Member<'a> {
    name: &'a str,
    compression: u64,
    size: u64,
    packed: &'a [u8],
    extra: &'a [u8],
}

/// A file encryption record: version 0, no flags, one KDF round, a salt and an
/// initialization vector.
const RAR5_ENCRYPTION: &[u8] = &{
    let mut record = [0; 37];
    record[0] = 36;
    record[1] = 1;
    record
};

/// A redirection record: a symbolic link to `a`.
const RAR5_LINK: &[u8] = &[5, 5, 1, 0, 1, b'a'];

/// A solid RAR 5 archive whose headers declare what `members` say.
fn solid_rar5_of(members: &[Rar5Member<'_>]) -> Vec<u8> {
    fn vint(mut value: u64) -> Vec<u8> {
        let mut bytes = Vec::new();
        while value >= 0x80 {
            bytes.push((value & 0x7f) as u8 | 0x80);
            value >>= 7;
        }
        bytes.push(u8::try_from(value).unwrap());
        bytes
    }
    fn block(body: &[u8]) -> Vec<u8> {
        let mut header = vint(body.len() as u64);
        header.extend_from_slice(body);
        let mut block = crc32fast::hash(&header).to_le_bytes().to_vec();
        block.extend(header);
        block
    }
    let mut archive = b"Rar!\x1a\x07\x01\x00".to_vec();
    // The main header: no header flags, the solid archive flag.
    archive.extend(block(&[1, 0, 0x04]));
    for member in members {
        // A file header with a data area, and an extra area when it has records.
        let mut body = vec![2, if member.extra.is_empty() { 0x02 } else { 0x03 }];
        if !member.extra.is_empty() {
            body.extend(vint(member.extra.len() as u64));
        }
        body.extend(vint(member.packed.len() as u64));
        body.push(0);
        body.extend(vint(member.size));
        body.push(0);
        body.extend(vint(member.compression));
        body.push(1);
        body.extend(vint(member.name.len() as u64));
        body.extend_from_slice(member.name.as_bytes());
        body.extend_from_slice(member.extra);
        archive.extend(block(&body));
        archive.extend_from_slice(member.packed);
    }
    archive.extend(block(&[5, 0, 0]));
    archive
}

#[test]
fn a_solid_rar_stream_over_the_history_limit_fails_the_extraction_before_decoding() {
    // The packed bytes are no compressed stream, so decoding them would fail
    // with the decoder's own error.
    let garbage = [0_u8; 16];
    let bytes = solid_rar5_of(&[
        Rar5Member {
            name: "a.png",
            compression: 0,
            size: 3,
            packed: b"one",
            extra: &[],
        },
        Rar5Member {
            name: "video.bin",
            compression: RAR5_SOLID_1_GIB,
            size: 1 << 30,
            packed: &garbage,
            extra: &[],
        },
        Rar5Member {
            name: "b.png",
            compression: RAR5_SOLID_1_GIB,
            size: 3,
            packed: &garbage,
            extra: &[],
        },
    ]);
    let mut archive = ImageArchive::open_spooling(fixture_file(&bytes), false, None).unwrap();
    assert_eq!(archive.entries().len(), 2);
    // The members after the wanted one are not decoded and do not count.
    assert_eq!(archive.extract(0).unwrap(), b"one");
    let error = archive.extract(1).unwrap_err();
    assert!(error.to_string().contains("dictionary"), "{error}");
}

#[test]
fn a_solid_rar_stream_over_the_history_limit_fails_the_password_check() {
    let garbage = [0_u8; 16];
    let bytes = solid_rar5_of(&[Rar5Member {
        name: "a.png",
        compression: RAR5_SOLID_1_GIB,
        size: 400 << 20,
        packed: &garbage,
        extra: RAR5_ENCRYPTION,
    }]);
    let mut archive = ImageArchive::open_spooling(fixture_file(&bytes), false, None).unwrap();
    assert!(archive.needs_password());
    let error = archive.provide_password(b"secret").unwrap_err();
    assert!(error.to_string().contains("dictionary"), "{error}");
    assert!(archive.needs_password());
}

#[test]
fn a_link_in_a_solid_rar_stream_is_not_counted() {
    let garbage = [0_u8; 16];
    let bytes = solid_rar5_of(&[
        Rar5Member {
            name: "link",
            compression: RAR5_SOLID_1_GIB,
            size: 1 << 30,
            packed: &garbage,
            extra: RAR5_LINK,
        },
        Rar5Member {
            name: "a.png",
            compression: 0,
            size: 3,
            packed: b"one",
            extra: &[],
        },
    ]);
    // The password check decodes every member but the links.
    rar::scan(&fixture_file(&bytes), Some(b"secret"), false, true).unwrap();
}

/// The redirection record of each kind of RAR 5 link: a Unix and a Windows
/// symbolic link, a junction, a hard link and a file copy, all to `a`.
fn rar5_links() -> impl Iterator<Item = [u8; 6]> {
    (1..=5).map(|kind| [5, 5, kind, 0, 1, b'a'])
}

/// A stored RAR 5 member with the given compression information.
fn stored<'a>(name: &'a str, compression: u64, data: &'a [u8]) -> Rar5Member<'a> {
    Rar5Member {
        name,
        compression,
        size: data.len() as u64,
        packed: data,
        extra: &[],
    }
}

/// A RAR 5 link: it has no data.
fn link<'a>(name: &'a str, size: u64, record: &'a [u8]) -> Rar5Member<'a> {
    Rar5Member {
        name,
        compression: 0,
        size,
        packed: &[],
        extra: record,
    }
}

/// The archive of [`solid_rar5_of`] without the solid flag in its main header.
fn without_the_solid_flag(mut archive: Vec<u8>) -> Vec<u8> {
    // The main header follows the signature: a checksum, its size and its
    // type, header flags and archive flags.
    let header = [3, 1, 0, 0];
    let mut block = crc32fast::hash(&header).to_le_bytes().to_vec();
    block.extend(header);
    archive.splice(8..16, block);
    archive
}

#[test]
fn a_rar5_link_does_not_shift_the_pages_after_it() {
    for record in rar5_links() {
        let bytes = solid_rar5_of(&[
            link("link", 0, &record),
            stored("a.png", 0, b"one"),
            stored("b.png", 0, b"two"),
        ]);
        let mut archive = ImageArchive::open_spooling(fixture_file(&bytes), false, None).unwrap();
        assert_eq!(archive.extract(0).unwrap(), b"one", "{record:?}");
        assert_eq!(archive.extract(1).unwrap(), b"two", "{record:?}");
    }
}

#[test]
fn a_rar5_link_does_not_shift_a_solid_member_of_an_archive_that_is_not_solid() {
    /// The solid bit of a RAR 5 member's compression information.
    const SOLID: u64 = 0x40;
    let bytes = without_the_solid_flag(solid_rar5_of(&[
        link("link", 0, RAR5_LINK),
        stored("a.png", SOLID, b"one"),
        stored("b.png", 0, b"two"),
    ]));
    let parsed = rars::ArchiveReader::read_owned(bytes.clone()).unwrap();
    assert!(rar::only_member(&parsed, 1).is_none());
    assert!(rar::only_member(&parsed, 2).is_some());
    let mut archive = ImageArchive::open_spooling(fixture_file(&bytes), false, None).unwrap();
    assert_eq!(archive.extract(0).unwrap(), b"one");
    assert_eq!(archive.extract(1).unwrap(), b"two");
}

#[test]
fn a_rar5_directory_is_opened_by_the_decoder_and_a_link_is_not() {
    /// The directory bit of a RAR 5 member's file flags.
    const DIRECTORY: u64 = 1;
    let bytes = solid_rar5_of(&[
        stored("pages", 0, b""),
        link("link", 0, RAR5_LINK),
        stored("a.png", 0, b"one"),
        stored("b.png", 0, b"two"),
    ]);
    let mut archive = rars::ArchiveReader::read_owned(bytes).unwrap();
    let rars::Archive::Rar50Plus(parsed) = &mut archive else {
        panic!("the headers are those of RAR 5");
    };
    for block in &mut parsed.blocks {
        if let rars::rar50::Block::File(file) = block
            && file.name == b"pages"
        {
            file.file_flags |= DIRECTORY;
        }
    }
    let mut output = Vec::new();
    assert_eq!(rar::extract(&archive, None, 2, 3, &mut output).unwrap(), 3);
    assert_eq!(output, b"one");
}

#[test]
fn a_member_after_the_wanted_one_does_not_count_for_the_history_behind_a_link() {
    let garbage = [0_u8; 16];
    let bytes = solid_rar5_of(&[
        link("link", 0, RAR5_LINK),
        stored("a.png", 0, b"one"),
        Rar5Member {
            name: "video.bin",
            compression: RAR5_SOLID_1_GIB,
            size: 1 << 30,
            packed: &garbage,
            extra: &[],
        },
    ]);
    let mut archive = ImageArchive::open_spooling(fixture_file(&bytes), false, None).unwrap();
    assert_eq!(archive.extract(0).unwrap(), b"one");
}

#[test]
fn a_rar5_link_with_an_image_name_is_not_a_page() {
    for record in rar5_links() {
        // A link declares no data, or the size of what it stands for.
        let bytes = solid_rar5_of(&[
            link("empty.png", 0, &record),
            link("sized.png", 3, &record),
            stored("a.png", 0, b"one"),
        ]);
        let mut archive = ImageArchive::open_spooling(fixture_file(&bytes), false, None).unwrap();
        let names: Vec<_> = archive.entries().iter().map(|entry| &entry.name).collect();
        assert_eq!(names, ["a.png"], "{record:?}");
        assert_eq!(archive.extract(0).unwrap(), b"one");
    }
}

#[test]
fn a_rar4_unix_symbolic_link_with_an_image_name_is_not_a_page() {
    const UNIX: u8 = 3;
    const WINDOWS: u8 = 2;
    const SYMBOLIC_LINK: u32 = 0o120_777;
    const REGULAR: u32 = 0o100_644;
    let entry = |name, data, host_os, file_attr| rars::rar15_40::FileEntry {
        name,
        data,
        file_time: 0,
        file_attr,
        host_os,
        password: None,
        file_comment: None,
    };
    for solid in [false, true] {
        let mut features = rars::FeatureSet::store_only();
        features.solid = solid;
        let bytes = rars::rar15_40::write_compressed_archive(
            &[
                entry(b"link.png", b"a.png", UNIX, SYMBOLIC_LINK),
                entry(b"a.png", b"one", UNIX, REGULAR),
                // Only Unix attributes are a file mode.
                entry(b"b.png", b"two", WINDOWS, SYMBOLIC_LINK),
            ],
            rars::rar15_40::WriterOptions::new(rars::ArchiveVersion::Rar29, features),
        )
        .unwrap();
        let mut archive = ImageArchive::open_spooling(fixture_file(&bytes), false, None).unwrap();
        let names: Vec<_> = archive.entries().iter().map(|entry| &entry.name).collect();
        assert_eq!(names, ["a.png", "b.png"], "solid: {solid}");
        assert_eq!(archive.extract(0).unwrap(), b"one");
        assert_eq!(archive.extract(1).unwrap(), b"two");
    }
}

#[test]
fn a_solid_rar_stream_within_the_history_limit_yields_its_members() {
    // The second page repeats the first, so it is packed as matches into the
    // history. The declared dictionary is above the limit; the stream is not.
    let page = noise(7, 64 * 1024);
    let entry = |name| rars::rar50::CompressedEntry {
        name,
        data: &page,
        mtime: None,
        attributes: 0x20,
        host_os: 1,
    };
    let mut features = rars::FeatureSet::store_only();
    features.solid = true;
    let options = rars::rar50::WriterOptions::new(rars::ArchiveVersion::Rar50, features)
        .with_compression_level(3)
        .with_dictionary_size(1 << 30);
    let bytes = rars::rar50::Rar50Writer::new(options)
        .compressed_entries(&[entry(b"a.png"), entry(b"b.png")])
        .finish()
        .unwrap();
    let parsed = rars::ArchiveReader::read_owned(bytes.clone()).unwrap();
    let rars::Archive::Rar50Plus(parsed) = &parsed else {
        panic!("the writer makes a RAR 5 archive");
    };
    let members: Vec<_> = parsed
        .files()
        .map(|file| (file.decoded_compression_info().unwrap(), file.packed_size()))
        .collect();
    assert_eq!(members[0].0.dictionary_size, 1 << 30);
    assert!(members[1].0.solid);
    assert!(members[1].1 < members[0].1 / 4);
    let mut archive = ImageArchive::open_spooling(fixture_file(&bytes), false, None).unwrap();
    assert_eq!(archive.extract(1).unwrap(), page);
}

#[test]
fn the_rar_history_is_the_smaller_of_the_dictionary_and_what_was_decoded() {
    const MIB: u64 = 1 << 20;
    const HUGE: u64 = 64 << 30;
    let fits = |members: &[(bool, u64, u64)]| rar::history_fits(members.iter().copied());

    // A large dictionary with a small total, and a large total with a
    // dictionary at the limit.
    assert!(fits(&[(false, HUGE, 100 * MIB), (true, HUGE, 156 * MIB)]));
    assert!(fits(&[
        (false, 256 * MIB, HUGE),
        (true, 256 * MIB, HUGE),
        (true, 256 * MIB, 1),
    ]));
    // A large dictionary with a large total.
    assert!(!fits(&[
        (false, HUGE, 100 * MIB),
        (true, HUGE, 156 * MIB + 1)
    ]));
    assert!(!fits(&[(false, 257 * MIB, MIB), (true, 257 * MIB, HUGE)]));
    // A smaller dictionary does not count as a trim: its member may end early.
    assert!(!fits(&[
        (false, HUGE, 200 * MIB),
        (true, 128 * 1024, 1),
        (true, HUGE, 57 * MIB),
    ]));
    // A member without the solid flag starts the history anew.
    assert!(fits(&[
        (false, HUGE, 200 * MIB),
        (false, HUGE, 200 * MIB),
        (true, HUGE, 56 * MIB),
    ]));
    // Alone, an image-sized member may keep its own size; what builds on it
    // or is larger than an image may not.
    assert!(fits(&[(false, HUGE, MAX_IMAGE_BYTES)]));
    assert!(!fits(&[(false, HUGE, MAX_IMAGE_BYTES + 1)]));
    assert!(!fits(&[(false, HUGE, 300 * MIB), (true, HUGE, 1)]));
    assert!(!fits(&[(true, HUGE, 300 * MIB)]));
    // Declared sizes at the end of the range do not wrap.
    assert!(!fits(&[(false, HUGE, 1), (true, u64::MAX, u64::MAX)]));
    assert!(fits(&[(false, MIB, u64::MAX), (true, MIB, u64::MAX)]));
}

#[test]
fn multi_page_extraction_reuses_container_state_out_of_order_and_across_formats() {
    let tar_bytes = tar_of(&[("a.png", b"alpha"), ("b.png", b"beta"), ("c.png", b"gamma")]);
    for bytes in [MIXED_ZIP, MIXED_ZIP_GZ, MIXED_ZIP_XZ, tar_bytes.as_slice()] {
        let mut source = fixture_file(bytes);
        source.seek(SeekFrom::Start(5)).unwrap();
        let mut archive =
            ImageArchive::open_spooling(source.try_clone().unwrap(), true, None).unwrap();
        let _ = format!("{archive:?}");
        assert_eq!(archive.entries().len(), 3);
        let second = archive.extract(2).unwrap();
        let zeroth = archive.extract(0).unwrap();
        let first = archive.extract(1).unwrap();
        assert_eq!(archive.extract(2).unwrap(), second);
        assert_eq!(archive.extract(0).unwrap(), zeroth);
        assert_ne!(zeroth, first);
        assert_eq!(source.stream_position().unwrap(), 5);
    }

    let mut locked = ImageArchive::open_spooling(fixture_file(ZIP_ENCRYPTED), false, None).unwrap();
    assert!(matches!(
        locked.extract_to(0, &mut Vec::new()),
        Err(ImageArchiveError::PasswordRequired)
    ));
    assert!(locked.provide_password(b"secret").unwrap());
    assert!(matches!(
        locked.extract_to(99, &mut Vec::new()),
        Err(ImageArchiveError::OutOfRange {
            index: 99,
            count: 1
        })
    ));
    assert_eq!(locked.extract(0).unwrap(), PAGE);
    assert_eq!(locked.extract(0).unwrap(), PAGE);
}

/// Two folder names that are not UTF-8 and read alike once their invalid bytes
/// are replaced, in their byte order: Shift-JIS "一話" and "二話", then GBK
/// "第三话" and "第六话".
const UNDECODABLE_FOLDERS: [(&[u8], &[u8]); 2] = [
    (b"\x88\xea\x98\x62", b"\x93\xf1\x98\x62"),
    (b"\xb5\xda\xc1\xf9\xbb\xb0", b"\xb5\xda\xc8\xfd\xbb\xb0"),
];

/// The pages of the two folders, interleaved, and the position each takes
/// among the sorted pages.
fn interleaved(first: &[u8], second: &[u8]) -> [(Vec<u8>, &'static [u8]); 4] {
    let page = |folder: &[u8], file: &str| [folder, file.as_bytes()].concat();
    [
        (page(second, "/10.png"), b"3"),
        (page(first, "/10.png"), b"1"),
        (page(second, "/2.png"), b"2"),
        (page(first, "/2.png"), b"0"),
    ]
}

fn sorted_contents(bytes: &[u8]) -> Vec<u8> {
    let mut archive = ImageArchive::open_spooling(fixture_file(bytes), true, None).unwrap();
    (0..archive.entries().len())
        .flat_map(|index| archive.extract(index).unwrap())
        .collect()
}

/// A RAR 4 archive storing the members under the given name bytes.
fn rar4_of(entries: &[(&[u8], &[u8])]) -> Vec<u8> {
    let entries: Vec<_> = entries
        .iter()
        .map(|&(name, data)| rars::rar15_40::StoredEntry {
            name,
            data,
            file_time: 0,
            file_attr: 0x20,
            host_os: 2,
            password: None,
            file_comment: None,
        })
        .collect();
    rars::rar15_40::write_stored_archive(&entries, rars::rar15_40::WriterOptions::default())
        .unwrap()
}

/// A ZIP whose members carry the given bytes as names.
fn zip_of_raw(entries: &[(Vec<u8>, &[u8])]) -> Vec<u8> {
    let placeholders: Vec<String> = entries
        .iter()
        .enumerate()
        .map(|(index, (name, _))| format!("{index}{}", "~".repeat(name.len() - 1)))
        .collect();
    let plain: Vec<(&str, &[u8])> = placeholders
        .iter()
        .zip(entries)
        .map(|(placeholder, (_, data))| (placeholder.as_str(), *data))
        .collect();
    let mut bytes = zip_of(&plain);
    for (placeholder, (name, _)) in placeholders.iter().zip(entries) {
        // The local header and the central directory.
        for _ in 0..2 {
            let at = bytes
                .windows(name.len())
                .position(|window| window == placeholder.as_bytes())
                .unwrap();
            bytes[at..at + name.len()].copy_from_slice(name);
        }
    }
    bytes
}

#[test]
fn names_that_are_not_utf8_sort_by_their_stored_bytes() {
    for (first, second) in UNDECODABLE_FOLDERS {
        assert_eq!(
            String::from_utf8_lossy(first),
            String::from_utf8_lossy(second)
        );
        let pages = interleaved(first, second);
        let mut tar = tar::Builder::new(Vec::new());
        for (name, data) in &pages {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            tar.append_data(&mut header, OsStr::from_bytes(name), *data)
                .unwrap();
        }
        assert_eq!(sorted_contents(&tar.into_inner().unwrap()), b"0123");

        assert_eq!(sorted_contents(&zip_of_raw(&pages)), b"0123");

        let members: Vec<_> = pages
            .iter()
            .map(|(name, data)| (name.as_slice(), *data))
            .collect();
        assert_eq!(sorted_contents(&rar4_of(&members)), b"0123");
    }
}

#[test]
fn apple_double_members_are_not_pages() {
    let entries: [(&str, &[u8]); 5] = [
        ("__MACOSX/g/._1.png", b"meta"),
        ("g/._1.png", b"meta"),
        ("g/1.png", b"page"),
        ("._cover.jpg", b""),
        ("__MACOSX/g/2.png", b"meta"),
    ];
    for bytes in [
        tar_of(&entries),
        zip_of(&entries),
        seven_zip_of(&[], &entries, 0),
    ] {
        let archive = ImageArchive::open_spooling(fixture_file(&bytes), true, None).unwrap();
        let names: Vec<_> = archive.entries().iter().map(|entry| &entry.name).collect();
        assert_eq!(names, ["g/1.png"]);
    }
    let rar = rar4_of(&[
        (b"__MACOSX\\1.png", b"meta"),
        (b"._1.png", b"meta"),
        (b"1.png", b"page"),
    ]);
    assert_eq!(sorted_contents(&rar), b"page");
}

#[test]
fn a_member_name_with_the_word_password_is_not_a_password_failure() {
    let bytes = seven_zip_of(&[], &[("../password.png", b"one")], 0);
    let result = seven_zip::scan(&fixture_file(&bytes), Some(b"secret"), false, true);
    assert!(matches!(result, Err(ImageArchiveError::SevenZip { .. })));
}

#[test]
fn a_rar_member_that_ends_short_reports_the_decoder_failure() {
    // No flags, method 3: the packed bytes are no compressed stream.
    let bytes = solid_rar5_of(&[Rar5Member {
        name: "a.png",
        compression: 3 << 7,
        size: 100,
        packed: &[0; 16],
        extra: &[],
    }]);
    let mut archive = ImageArchive::open_spooling(fixture_file(&bytes), false, None).unwrap();
    assert!(matches!(
        archive.extract(0),
        Err(ImageArchiveError::Rar { .. })
    ));
}

#[test]
fn an_archive_is_shown_without_its_password() {
    let mut archive =
        ImageArchive::open_spooling(fixture_file(ZIP_ENCRYPTED), false, None).unwrap();
    assert!(archive.provide_password(b"secret").unwrap());
    let shown = format!("{archive:?}");
    assert!(shown.starts_with("ImageArchive { kind: Zip, locked: false,"));
    assert!(!shown.contains("115, 101, 99"), "{shown}");
}
