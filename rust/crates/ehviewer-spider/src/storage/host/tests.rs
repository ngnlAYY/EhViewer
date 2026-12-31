use std::io::{Read, Seek, SeekFrom, Write};

use crate::storage::{Directory, Downloads, HostDirectory, HostDownloads, replace_file};
use crate::testing::summary;

#[test]
fn a_directory_creates_lists_reads_renames_and_deletes_files() {
    let temp = tempfile::tempdir().unwrap();
    let directory = HostDirectory::new(temp.path());
    assert!(!directory.exists("a.txt").unwrap());
    let mut writer = directory.create("a.txt").unwrap();
    writer.write_all(b"hello").unwrap();
    writer.flush().unwrap();
    drop(writer);
    assert!(directory.exists("a.txt").unwrap());
    let mut text = String::new();
    directory
        .open("a.txt")
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    assert_eq!(text, "hello");
    directory.rename("a.txt", "b.txt").unwrap();
    assert_eq!(directory.names().unwrap(), ["b.txt"]);
    directory.delete("b.txt").unwrap();
    directory.delete("b.txt").unwrap();
    assert_eq!(directory.names().unwrap(), Vec::<String>::new());
}

#[test]
fn a_seekable_file_repositions_and_a_missing_one_does_not_open() {
    let temp = tempfile::tempdir().unwrap();
    let directory = HostDirectory::new(temp.path());
    directory.write_file("a.txt", b"hello").unwrap();
    let mut file = directory.open_seekable("a.txt").unwrap();
    file.seek(SeekFrom::Start(3)).unwrap();
    let mut rest = String::new();
    file.read_to_string(&mut rest).unwrap();
    assert_eq!(rest, "lo");
    let error = directory.open_seekable("missing").err().unwrap();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
}

#[test]
fn a_failed_write_is_reported_when_its_temporary_file_cannot_be_removed_either() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("file");
    std::fs::write(&file, b"").unwrap();
    // Every path below a file fails.
    let error = replace_file(&HostDirectory::new(&file), "a.txt", b"hello").unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::NotADirectory);
}

/// A directory that only streams its files.
struct Streams;

impl Directory for Streams {
    fn names(&self) -> std::io::Result<Vec<String>> {
        Ok(Vec::new())
    }

    fn exists(&self, _name: &str) -> std::io::Result<bool> {
        Ok(false)
    }

    fn open(&self, _name: &str) -> std::io::Result<Box<dyn Read + Send>> {
        Err(std::io::ErrorKind::NotFound.into())
    }

    fn open_seekable(&self, _name: &str) -> std::io::Result<Box<dyn crate::storage::ReadSeek>> {
        Err(std::io::ErrorKind::NotFound.into())
    }

    fn create(&self, _name: &str) -> std::io::Result<Box<dyn Write + Send>> {
        Err(std::io::ErrorKind::Unsupported.into())
    }

    fn rename(&self, _from: &str, _to: &str) -> std::io::Result<()> {
        Ok(())
    }

    fn delete(&self, _name: &str) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_plain_directory_hands_out_the_file_and_a_streaming_one_does_not() {
    let temp = tempfile::tempdir().unwrap();
    let directory = HostDirectory::new(temp.path());
    directory.write_file("a.txt", b"hello").unwrap();
    let mut text = String::new();
    directory
        .open_file("a.txt")
        .unwrap()
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    assert_eq!(text, "hello");
    assert_eq!(
        directory.open_file("missing").err().unwrap().kind(),
        std::io::ErrorKind::NotFound
    );
    assert!(Streams.open_file("a.txt").unwrap().is_none());
}

#[test]
fn a_file_is_flushed_to_the_device_and_a_stream_has_nothing_to_flush() {
    let temp = tempfile::tempdir().unwrap();
    let directory = HostDirectory::new(temp.path());
    directory.write_file("a.txt", b"hello").unwrap();
    directory.sync("a.txt").unwrap();
    assert_eq!(
        directory.sync("missing").unwrap_err().kind(),
        std::io::ErrorKind::NotFound
    );
    Streams.sync("a.txt").unwrap();
    // A device that refuses `fsync` with `EINVAL`.
    std::os::unix::fs::symlink("/dev/null", temp.path().join("null")).unwrap();
    directory.sync("null").unwrap();
}

#[test]
fn listing_skips_subdirectories_and_missing_files_do_not_open() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::create_dir(temp.path().join("sub")).unwrap();
    let directory = HostDirectory::new(temp.path());
    assert_eq!(directory.names().unwrap(), Vec::<String>::new());
    let error = directory.open("missing").err().unwrap();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
}

#[test]
fn a_name_is_one_path_component() {
    let temp = tempfile::tempdir().unwrap();
    let directory = HostDirectory::new(temp.path());
    for name in ["../escape", "a/b", "", "/absolute", ".."] {
        let error = directory.create(name).err().unwrap();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput, "{name:?}");
    }
}

#[test]
fn a_gallery_directory_is_named_from_its_id_and_first_title() {
    let temp = tempfile::tempdir().unwrap();
    let downloads = HostDownloads::new(temp.path());
    let gallery = summary(42, "A: title?");
    assert!(downloads.directory(&gallery, false).unwrap().is_none());
    let directory = downloads.directory(&gallery, true).unwrap().unwrap();
    directory.create("x").unwrap();
    assert!(temp.path().join("42-A_ title_").is_dir());
    // The name is kept when the title changes.
    let renamed = summary(42, "Other");
    let again = downloads.directory(&renamed, false).unwrap().unwrap();
    assert_eq!(again.names().unwrap(), ["x"]);
}

#[test]
fn written_artists_are_kept_by_gallery() {
    let temp = tempfile::tempdir().unwrap();
    let downloads = HostDownloads::new(temp.path());
    assert_eq!(downloads.artists(1), None);
    downloads.artists_written(1, &["a".to_owned(), "b".to_owned()]);
    assert_eq!(
        downloads.artists(1),
        Some(vec!["a".to_owned(), "b".to_owned()])
    );
}

#[test]
fn a_file_whose_name_is_not_utf_8_is_not_listed() {
    use std::os::unix::ffi::OsStringExt;

    let temp = tempfile::tempdir().unwrap();
    let name = std::ffi::OsString::from_vec(b"\xff.jpg".to_vec());
    std::fs::write(temp.path().join(name), b"x").unwrap();
    std::fs::write(temp.path().join("a.jpg"), b"x").unwrap();
    let directory = HostDirectory::new(temp.path());
    assert_eq!(directory.names().unwrap(), ["a.jpg"]);
}
