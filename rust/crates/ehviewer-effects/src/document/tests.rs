use std::fs::File;
use std::io::{self, Write};
use std::sync::mpsc::{Receiver, channel};

use super::DocumentWriter;

/// A writer over a file, and what its closing told.
fn writer(file: File) -> (DocumentWriter, Receiver<bool>) {
    let (told, telling) = channel();
    let writer = DocumentWriter::new(file, move |whole| {
        told.send(whole).map_err(io::Error::other)
    });
    (writer, telling)
}

#[test]
fn a_finished_document_is_told_as_whole_once() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let path = directory.path().join("document");
    let (mut document, telling) = writer(File::create(&path).expect("created"));
    document.write_all(b"page").expect("written");
    document.flush().expect("flushed");
    assert!(telling.try_recv().is_err());
    assert!(format!("{document:?}").contains("failed: false"));
    document.finish().expect("finished");
    assert_eq!(telling.try_iter().collect::<Vec<_>>(), [true]);
    assert_eq!(std::fs::read(&path).expect("read back"), b"page");
}

#[test]
fn a_dropped_document_is_told_too() {
    let (document, telling) = writer(tempfile::tempfile().expect("temporary file"));
    drop(document);
    assert_eq!(telling.try_iter().collect::<Vec<_>>(), [true]);
}

#[test]
fn a_failed_write_is_told_as_not_whole() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let path = directory.path().join("document");
    File::create(&path).expect("created");
    let (mut document, telling) = writer(File::open(&path).expect("opened for reading"));
    document.write_all(b"page").expect_err("read only");
    drop(document);
    assert_eq!(telling.try_iter().collect::<Vec<_>>(), [false]);
}

#[test]
fn a_provider_that_cannot_be_told_fails_the_finish() {
    let document = DocumentWriter::new(tempfile::tempfile().expect("temporary file"), |_| {
        Err(io::ErrorKind::BrokenPipe.into())
    });
    let error = document.finish().expect_err("not told");
    assert_eq!(error.kind(), io::ErrorKind::BrokenPipe);
}
