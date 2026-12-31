//! Archive galleries: page order, names, passwords and decoding.

use std::fs::File;
use std::io::{Cursor, Write};
use std::sync::Arc;
use std::time::Duration;

use ehviewer_archive::image_archive::ImageArchiveError;
use ehviewer_reader::archive::{
    ArchiveError, ArchiveFile, ArchiveGallery, ArchivePageLoader, OpenedArchive, Opening,
};
use ehviewer_reader::decode::StandardDecoder;
use ehviewer_reader::loader::{Config, PageLoader};
use ehviewer_reader::memory::MemoryPolicy;
use ehviewer_reader::page::PageStatus;
use tempfile::TempDir;
use zip::write::SimpleFileOptions;
use zip::{AesMode, CompressionMethod, ZipWriter};

use crate::fixtures::{bytes, options};

fn zip(entries: &[(&str, Vec<u8>)], password: Option<&str>) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let mut file_options =
        SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    if let Some(password) = password {
        file_options = file_options.with_aes_encryption(AesMode::Aes256, password);
    }
    for (name, data) in entries {
        if name.ends_with('/') {
            writer
                .add_directory(*name, SimpleFileOptions::default())
                .unwrap();
        } else {
            writer.start_file(*name, file_options).unwrap();
            writer.write_all(data).unwrap();
        }
    }
    writer.finish().unwrap().into_inner()
}

fn tar(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    for (name, data) in entries {
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        builder
            .append_data(&mut header, name, data.as_slice())
            .unwrap();
    }
    builder.into_inner().unwrap()
}

fn gzip(data: &[u8]) -> Vec<u8> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

fn written(directory: &TempDir, name: &str, data: &[u8]) -> File {
    let path = directory.path().join(name);
    std::fs::write(&path, data).unwrap();
    File::open(path).unwrap()
}

fn config() -> Config {
    let memory = MemoryPolicy::plan(512 << 20, 0, false);
    Config::new(memory, Arc::new(StandardDecoder::new(options())))
}

fn open(
    data: &[u8],
    name: &str,
    gallery: Option<ArchiveGallery>,
    saved: &[&str],
) -> Result<Opening, ArchiveError> {
    let directory = tempfile::tempdir().unwrap();
    let archive = ArchiveFile {
        file: written(&directory, "archive.bin", data),
        name: name.to_owned(),
        gallery,
    };
    let saved: Vec<String> = saved
        .iter()
        .map(|password| (*password).to_owned())
        .collect();
    ArchivePageLoader::open(archive, &saved, config())
}

fn opened(opening: Result<Opening, ArchiveError>) -> OpenedArchive {
    match opening {
        Ok(Opening::Ready(opened)) => opened,
        Ok(Opening::PasswordRequired(_)) => panic!("the archive asked for a password"),
        Err(error) => panic!("{error}"),
    }
}

fn saved(loader: &PageLoader, index: usize) -> Vec<u8> {
    let mut saved = Vec::new();
    assert!(loader.save(index, &mut saved));
    saved
}

fn gallery() -> ArchiveGallery {
    ArchiveGallery {
        id: 5,
        title: "Gallery Title".to_owned(),
    }
}

async fn size_of(loader: &PageLoader, index: usize) -> (u32, u32) {
    loader.request(index).unwrap();
    let mut receiver = loader.pages()[index].subscribe();
    let status = tokio::time::timeout(
        Duration::from_secs(10),
        receiver.wait_for(|status| matches!(status, PageStatus::Ready(_) | PageStatus::Failed(_))),
    )
    .await
    .unwrap()
    .unwrap()
    .clone();
    match status {
        PageStatus::Ready(image) => (image.size().width, image.size().height),
        other => panic!("{other:?}"),
    }
}

fn pages() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("p10.png", bytes("sample.bmp")),
        ("notes.txt", b"not an image".to_vec()),
        ("dir/", Vec::new()),
        ("p2.PNG", bytes("bordered.png")),
        ("p1.png", bytes("page.png")),
    ]
}

#[tokio::test]
async fn a_zip_is_sorted_naturally_and_its_images_decode() {
    let archive = opened(open(&zip(&pages(), None), "My Book.zip", None, &[]));
    let loader = &archive.loader;
    assert_eq!(loader.size(), 3);
    assert_eq!(loader.title(), "My Book");
    assert_eq!(size_of(loader, 0).await, (32, 48));
    assert_eq!(size_of(loader, 1).await, (40, 30));
    assert_eq!(size_of(loader, 2).await, (6, 4));
    assert_eq!(loader.image_filename(1).as_deref(), Some("My Book - 2.png"));
    assert_eq!(saved(loader, 0), bytes("page.png"));
    assert_eq!(saved(loader, 1), bytes("bordered.png"));
    assert_eq!(saved(loader, 2), bytes("sample.bmp"));
    assert!(loader.close().is_none());
}

#[tokio::test]
async fn an_archive_page_ahead_of_the_reader_is_decoded_before_it_is_requested() {
    use crate::loader::until;

    let archive = opened(open(&zip(&pages(), None), "book.zip", None, &[]));
    let loader = &archive.loader;
    assert_eq!(size_of(loader, 0).await, (32, 48));
    let ready = until(loader, 1, |status| matches!(status, PageStatus::Ready(_))).await;
    let PageStatus::Ready(image) = ready else {
        unreachable!("the page is ready")
    };
    assert_eq!((image.size().width, image.size().height), (40, 30));
    assert_eq!(size_of(loader, 2).await, (6, 4));
}

#[tokio::test]
async fn a_downloaded_gallery_keeps_the_archive_order_unless_it_is_a_zip() {
    let kept = opened(open(
        &zip(&pages(), None),
        "gallery.cbz",
        Some(gallery()),
        &[],
    ));
    assert_eq!(saved(&kept.loader, 0), bytes("sample.bmp"));
    assert_eq!(saved(&kept.loader, 1), bytes("bordered.png"));
    assert_eq!(saved(&kept.loader, 2), bytes("page.png"));
    assert_eq!(kept.loader.title(), "Gallery Title");
    kept.loader.set_start_page(2);
    let progress = kept.loader.close().unwrap();
    assert_eq!((progress.gallery_id, progress.page), (5, 2));
    let sorted = opened(open(
        &zip(&pages(), None),
        "gallery.zip",
        Some(gallery()),
        &[],
    ));
    assert_eq!(saved(&sorted.loader, 0), bytes("page.png"));
}

#[tokio::test]
async fn tar_and_compressed_archives_are_read_like_zips() {
    let archive = tar(&pages()
        .into_iter()
        .filter(|(name, _)| !name.ends_with('/'))
        .collect::<Vec<_>>());
    let plain = opened(open(&archive, "book.tar", None, &[]));
    assert_eq!(plain.loader.size(), 3);
    assert_eq!(size_of(&plain.loader, 0).await, (32, 48));
    let compressed = opened(open(&gzip(&archive), "book.tar.gz", None, &[]));
    assert_eq!(compressed.loader.size(), 3);
    assert_eq!(saved(&compressed.loader, 2), bytes("sample.bmp"));
    assert_eq!(size_of(&compressed.loader, 2).await, (6, 4));
    let zipped = opened(open(&gzip(&zip(&pages(), None)), "book.zip.gz", None, &[]));
    assert_eq!(zipped.loader.size(), 3);
    assert_eq!(size_of(&zipped.loader, 1).await, (40, 30));
}

#[tokio::test]
async fn archives_the_decoders_cannot_use_fail_to_open() {
    let empty = zip(&[("notes.txt", b"text".to_vec())], None);
    assert!(matches!(
        open(&empty, "a.zip", None, &[]),
        Err(ArchiveError::Archive(ImageArchiveError::NoImages))
    ));
    let hollow = zip(&[("a.png", Vec::new())], None);
    assert!(matches!(
        open(&hollow, "a.zip", None, &[]),
        Err(ArchiveError::Archive(ImageArchiveError::EmptyEntry))
    ));
    let garbage = vec![7_u8; 2000];
    assert!(open(&garbage, "a.bin", None, &[]).is_err());
    assert!(open(&[], "a.bin", None, &[]).is_err());
}

#[tokio::test]
async fn a_member_over_the_extraction_limit_fails_the_open() {
    // The central directory declares 600 MiB for the member; the data is never read.
    let mut data = zip(&[("big.png", vec![1; 64])], None);
    let declared = 600_u32 << 20;
    for at in 0..data.len() - 4 {
        if data[at..at + 4] == 64_u32.to_le_bytes() {
            data[at..at + 4].copy_from_slice(&declared.to_le_bytes());
        }
    }
    assert!(matches!(
        open(&data, "a.zip", None, &[]),
        Err(ArchiveError::Archive(ImageArchiveError::EntryTooLarge))
    ));
}

fn locked() -> Vec<u8> {
    zip(
        &[("a.png", bytes("page.png")), ("b.png", bytes("sample.bmp"))],
        Some("secret"),
    )
}

#[tokio::test]
async fn a_locked_archive_is_a_typed_state_a_password_answers() {
    let Ok(Opening::PasswordRequired(mut prompt)) = open(&locked(), "a.cbz", None, &[]) else {
        panic!("the archive must ask for a password");
    };
    assert!(matches!(
        prompt.provide_password("sec\0ret"),
        Err(ArchiveError::Archive(ImageArchiveError::InvalidPassword))
    ));
    assert!(!prompt.provide_password("wrong").unwrap());
    assert!(!prompt.provide_password("").unwrap());
    let Ok(Opening::PasswordRequired(prompt)) = open(&locked(), "a.cbz", None, &[]) else {
        panic!("locked");
    };
    assert!(matches!(
        prompt.into_opened(),
        Err(ArchiveError::Archive(ImageArchiveError::PasswordRequired))
    ));
    let Ok(Opening::PasswordRequired(mut prompt)) = open(&locked(), "a.cbz", None, &[]) else {
        panic!("locked");
    };
    assert!(prompt.provide_password("secret").unwrap());
    assert!(prompt.provide_password("anything now").unwrap());
    let archive = prompt.into_opened().unwrap();
    assert_eq!(archive.loader.size(), 2);
    assert_eq!(size_of(&archive.loader, 0).await, (32, 48));
    assert_eq!(size_of(&archive.loader, 1).await, (6, 4));
}

#[tokio::test]
async fn saved_passwords_unlock_the_archive_without_a_prompt() {
    let archive = opened(open(
        &locked(),
        "a.cbz",
        None,
        &["nope", "secret", "unused"],
    ));
    assert_eq!(size_of(&archive.loader, 0).await, (32, 48));
    assert!(matches!(
        open(&locked(), "a.cbz", None, &["nope"]),
        Ok(Opening::PasswordRequired(_))
    ));
    let compressed = opened(open(&gzip(&locked()), "a.zip.gz", None, &["secret"]));
    assert_eq!(compressed.loader.size(), 2);
    assert_eq!(size_of(&compressed.loader, 1).await, (6, 4));
}

const RAR4: &[u8] = include_bytes!("../../../ehviewer-archive/test_data/rar4-images.rar");
const RAR5_ENCRYPTED: &[u8] =
    include_bytes!("../../../ehviewer-archive/test_data/rar5-encrypted-images.rar");
const SEVEN_ZIP: &[u8] = include_bytes!("../../../ehviewer-archive/test_data/images.7z");
const SEVEN_ZIP_ENCRYPTED: &[u8] =
    include_bytes!("../../../ehviewer-archive/test_data/encrypted-images.7z");

#[tokio::test]
async fn rar_and_7z_archives_open_as_pages() {
    let rar = opened(open(RAR4, "a.rar", None, &[]));
    assert_eq!(rar.loader.size(), 2);
    assert_eq!(
        rar.loader.image_filename(0).unwrap().rsplit('.').next(),
        Some("png")
    );
    assert_eq!(rar.loader.pages().len(), 2);
    let seven = opened(open(SEVEN_ZIP, "a.7z", Some(gallery()), &[]));
    assert_eq!(seven.loader.size(), 1);
    assert_eq!(saved(&seven.loader, 0).len(), 16);
    assert_eq!(seven.loader.title(), "Gallery Title");
}

#[tokio::test]
async fn locked_rar_and_7z_archives_take_saved_and_typed_passwords() {
    let unlocked = opened(open(RAR5_ENCRYPTED, "a.rar", None, &["nope", "password"]));
    assert_eq!(unlocked.loader.size(), 1);
    let Ok(Opening::PasswordRequired(mut prompt)) =
        open(SEVEN_ZIP_ENCRYPTED, "a.7z", None, &["nope"])
    else {
        panic!("the 7z archive must ask for a password");
    };
    assert!(!prompt.provide_password("wrong").unwrap());
    assert!(prompt.provide_password("secret").unwrap());
    assert_eq!(prompt.into_opened().unwrap().loader.size(), 1);
}

#[test]
fn archive_errors_state_what_failed() {
    let messages = [
        ArchiveError::from(ImageArchiveError::NoImages).to_string(),
        ArchiveError::from(ImageArchiveError::EmptyEntry).to_string(),
        ArchiveError::from(ImageArchiveError::EntryTooLarge).to_string(),
        ArchiveError::from(ImageArchiveError::PasswordRequired).to_string(),
        ArchiveError::from(ImageArchiveError::InvalidPassword).to_string(),
        ArchiveError::from(ImageArchiveError::OutOfRange { index: 3, count: 2 }).to_string(),
        ArchiveError::from(ehviewer_reader::loader::Error::NoPages).to_string(),
    ];
    assert_eq!(messages[5], "image 3 is outside the archive's 2 images");
    assert!(messages.iter().all(|message| !message.is_empty()));
}

/// Four images in two solid blocks of two; the encrypted one takes the
/// password `secret`.
const SOLID_SEVEN_ZIP: &[u8] =
    include_bytes!("../../../ehviewer-archive/test_data/solid-images.7z");
const SOLID_SEVEN_ZIP_ENCRYPTED: &[u8] =
    include_bytes!("../../../ehviewer-archive/test_data/solid-encrypted-images.7z");

#[tokio::test]
async fn a_solid_archive_is_read_from_the_images_its_decoder_keeps() {
    for (data, passwords) in [
        (SOLID_SEVEN_ZIP, &[] as &[&str]),
        (SOLID_SEVEN_ZIP_ENCRYPTED, &["secret"]),
    ] {
        let directory = tempfile::tempdir().unwrap();
        let file = written(&directory, "book.7z", data);
        let mut config = config();
        config.spool_directory = Some(directory.path().to_path_buf());
        let saved_passwords: Vec<String> = passwords.iter().map(ToString::to_string).collect();
        let archive = opened(ArchivePageLoader::open(
            ArchiveFile {
                file,
                name: "book.7z".to_owned(),
                gallery: None,
            },
            &saved_passwords,
            config,
        ));
        let loader = &archive.loader;
        loader.set_start_page(3);
        // A page asked for before the decoder has kept it arrives all the same.
        assert_eq!(size_of(loader, 3).await, (40, 30));
        assert_eq!(size_of(loader, 0).await, (32, 48));
        assert_eq!(saved(loader, 1), bytes("bordered.png"));
        assert_eq!(saved(loader, 2), bytes("page.png"));
        // Nothing of the file is read again for images already kept.
        std::fs::write(directory.path().join("book.7z"), b"gone").unwrap();
        for (index, name) in ["page.png", "bordered.png", "page.png", "bordered.png"]
            .into_iter()
            .enumerate()
        {
            assert_eq!(saved(loader, index), bytes(name));
        }
        assert!(loader.close().is_none());
    }
}
