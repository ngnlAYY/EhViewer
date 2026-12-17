use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use super::*;
use crate::storage::{BlobCache, HostDownloads};
use crate::testing::{Flaky, MemoryCache, summary};

struct Fixture {
    _temp: tempfile::TempDir,
    root: std::path::PathBuf,
    cache: Arc<MemoryCache>,
    den: Den,
}

fn fixture() -> Fixture {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().to_path_buf();
    let cache = Arc::new(MemoryCache::default());
    let downloads = Arc::new(HostDownloads::new(&root));
    let den = Den::new(5, downloads, cache.clone());
    Fixture {
        _temp: temp,
        root,
        cache,
        den,
    }
}

fn gallery() -> GalleryItemSummary {
    summary(5, "Title")
}

/// A writer that always fails.
struct Broken;

impl Write for Broken {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::other("full"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn write_page(den: &Den, index: usize, extension: &str, data: &[u8]) {
    let mut sink = den.open_sink(index, extension).unwrap().unwrap();
    sink.write(data).unwrap();
    den.finish(sink).unwrap();
}

#[test]
fn page_names_count_from_one_and_pad_to_eight() {
    assert_eq!(page_name(0, "jpg"), "00000001.jpg");
    assert_eq!(page_name(41, ""), "00000042.");
}

#[test]
fn the_extension_comes_from_the_last_path_segment_of_the_url() {
    assert_eq!(extension_of("https://h.example/a/b.png?x=1#f"), "png");
    assert_eq!(extension_of("https://h.example/a/b.tar.gz"), "gz");
    assert_eq!(extension_of("https://h.example/a/b"), "jpg");
    assert_eq!(extension_of("https://h.example/a/b."), "jpg");
    assert_eq!(extension_of("https://h.example/a/"), "jpg");
    assert_eq!(extension_of("https://h.example/a b.png"), "jpg");
    assert_eq!(extension_of("b.webp"), "webp");
    assert_eq!(extension_of("#frag.png"), "jpg");
}

#[test]
fn a_read_den_without_directory_keeps_pages_in_the_cache() {
    let f = fixture();
    f.den.find_directory(&gallery()).unwrap();
    assert!(f.den.directory().is_none());
    assert!(!f.den.contains(0).unwrap());
    write_page(&f.den, 0, "png", b"image");
    assert!(f.den.contains(0).unwrap());
    let page = f.den.page_image(0).unwrap();
    assert_eq!(
        (page.extension.as_str(), page.data.as_slice()),
        ("png", &b"image"[..])
    );
    assert_eq!(f.den.extension(0).as_deref(), Some("png"));
    let mut out = Vec::new();
    assert!(f.den.save_to(0, &mut out));
    assert_eq!(out, b"image");
    f.den.remove_intermediate(0);
    assert!(!f.den.contains(0).unwrap());
    write_page(&f.den, 1, "png", b"x");
    write_page(&f.den, 2, "png", b"x");
    f.den.clear_cache(3);
    assert!(!f.cache.contains(&f.den.key(1)) && !f.cache.contains(&f.den.key(2)));
}

#[test]
fn a_page_goes_through_a_temporary_file_into_the_directory() {
    let f = fixture();
    f.den.set_mode(Mode::Download, &gallery()).unwrap();
    let directory = f.den.directory().unwrap();
    let mut sink = f.den.open_sink(2, "jpg").unwrap().unwrap();
    sink.write(b"abc").unwrap();
    assert_eq!(directory.names().unwrap(), ["00000003.jpg.tmp"]);
    assert!(!f.den.contains(2).unwrap());
    f.den.finish(sink).unwrap();
    assert_eq!(directory.names().unwrap(), ["00000003.jpg"]);
    assert!(f.den.contains(2).unwrap());
    // A later download of the page replaces the file.
    write_page(&f.den, 2, "jpg", b"new");
    let page = f.den.page_image(2).unwrap();
    assert_eq!(
        (page.extension.as_str(), page.data.as_slice()),
        ("jpg", &b"new"[..])
    );
    assert!(!f.cache.contains(&f.den.key(2)));
}

#[test]
fn an_interrupted_page_leaves_no_temporary_file() {
    let f = fixture();
    f.den.set_mode(Mode::Download, &gallery()).unwrap();
    let directory = f.den.directory().unwrap();
    let mut sink = f.den.open_sink(0, "jpg").unwrap().unwrap();
    sink.write(b"partial").unwrap();
    drop(sink);
    f.den.remove_intermediate(0);
    assert_eq!(directory.names().unwrap(), Vec::<String>::new());
    // Nothing to remove the second time.
    f.den.remove_intermediate(0);
}

#[test]
fn removing_a_temporary_file_that_resists_is_logged() {
    let f = fixture();
    f.den.set_mode(Mode::Download, &gallery()).unwrap();
    let flaky = Flaky::new(&f.root.join("5-Title"));
    let flaky_den = Den::new(5, Arc::new(HostDownloads::new(&f.root)), f.cache.clone());
    flaky_den.state.locked().directory = Some(flaky.clone());
    let sink = flaky_den.open_sink(0, "jpg").unwrap().unwrap();
    drop(sink);
    flaky.fail_delete.store(true, Ordering::SeqCst);
    flaky_den.remove_intermediate(0);
    assert_eq!(flaky.names().unwrap(), ["00000001.jpg.tmp"]);
}

#[test]
fn a_cached_page_is_copied_into_the_directory_in_download_mode() {
    let f = fixture();
    f.cache.write(&f.den.key(1), "png", b"cached").unwrap();
    f.den.set_mode(Mode::Download, &gallery()).unwrap();
    assert!(f.den.contains(1).unwrap());
    let directory = f.den.directory().unwrap();
    assert_eq!(directory.names().unwrap(), ["00000002.png"]);
    assert!(!f.den.contains(0).unwrap());
}

#[test]
fn a_cached_page_that_cannot_be_copied_is_not_stored() {
    let f = fixture();
    f.cache.write(&f.den.key(1), "png", b"cached").unwrap();
    f.den.set_mode(Mode::Download, &gallery()).unwrap();
    let flaky = Flaky::new(&f.root.join("5-Title"));
    flaky.fail_create.store(true, Ordering::SeqCst);
    f.den.state.locked().directory = Some(flaky);
    assert!(!f.den.contains(1).unwrap());
    f.cache.fail_reads.store(true, Ordering::SeqCst);
    assert!(!f.den.contains(1).unwrap());
}

#[test]
fn a_download_den_without_directory_has_nowhere_to_copy_or_save() {
    let f = fixture();
    {
        let mut state = f.den.state.locked();
        state.mode = Mode::Download;
    }
    assert!(!f.den.contains(0).unwrap());
    assert!(f.den.open_sink(0, "jpg").unwrap().is_none());
}

#[test]
fn a_listing_failure_is_reported() {
    let f = fixture();
    let flaky = Flaky::new(&f.root);
    flaky.fail_names.store(true, Ordering::SeqCst);
    f.den.state.locked().directory = Some(flaky.clone());
    assert!(f.den.contains(0).is_err());
    assert!(f.den.open_sink(0, "jpg").is_err() || f.den.contains(0).is_err());
    assert!(f.den.extension(0).is_none());
    assert!(!f.den.save_to(0, &mut Vec::new()));
}

#[test]
fn the_directory_is_only_made_in_download_mode() {
    let f = fixture();
    f.den.set_mode(Mode::Read, &gallery()).unwrap();
    assert!(f.den.directory().is_none());
    f.den.set_mode(Mode::Download, &gallery()).unwrap();
    assert!(f.root.join("5-Title").is_dir());
    f.den.set_mode(Mode::Read, &gallery()).unwrap();
    assert!(f.den.directory().is_some());
}

#[test]
fn an_existing_directory_is_found_with_its_pages() {
    let f = fixture();
    std::fs::create_dir(f.root.join("5-Title")).unwrap();
    std::fs::write(f.root.join("5-Title/00000001.jpg"), b"disk").unwrap();
    std::fs::write(f.root.join("5-Title/00000002.jpg.tmp"), b"half").unwrap();
    f.den.find_directory(&gallery()).unwrap();
    assert!(f.den.contains(0).unwrap());
    assert!(!f.den.contains(1).unwrap());
    let page = f.den.page_image(0).unwrap();
    assert_eq!(
        (page.extension.as_str(), page.data.as_slice()),
        ("jpg", &b"disk"[..])
    );
    assert_eq!(f.den.extension(0).as_deref(), Some("jpg"));
    let mut out = Vec::new();
    assert!(f.den.save_to(0, &mut out));
    assert_eq!(out, b"disk");
    f.den.remove_intermediate(1);
    assert!(!f.root.join("5-Title/00000002.jpg.tmp").exists());
}

#[test]
fn a_page_that_is_not_stored_is_not_found() {
    let f = fixture();
    f.den.find_directory(&gallery()).unwrap();
    let error = f.den.page_image(4).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::NotFound);
    assert_eq!(f.den.extension(4), None);
    let mut out = Vec::new();
    assert!(!f.den.save_to(4, &mut out));
}

#[test]
fn saving_fails_when_the_cache_or_the_output_fails() {
    let f = fixture();
    f.cache.write(&f.den.key(0), "jpg", b"cached").unwrap();
    assert!(!f.den.save_to(0, &mut Broken));
    f.cache.fail_reads.store(true, Ordering::SeqCst);
    assert!(!f.den.save_to(0, &mut Vec::new()));
}

#[test]
fn a_finished_cache_page_reports_a_failed_write() {
    let f = fixture();
    let sink = f.den.open_sink(0, "jpg").unwrap().unwrap();
    f.cache.fail_writes.store(true, Ordering::SeqCst);
    assert!(f.den.finish(sink).is_err());
}

#[test]
fn a_file_page_reports_a_failed_replacement() {
    let f = fixture();
    f.den.set_mode(Mode::Download, &gallery()).unwrap();
    let flaky = Flaky::new(&f.root.join("5-Title"));
    f.den.state.locked().directory = Some(flaky.clone());
    let sink = f.den.open_sink(0, "jpg").unwrap().unwrap();
    flaky.fail_delete.store(true, Ordering::SeqCst);
    assert!(f.den.finish(sink).is_err());
}

#[test]
fn the_cache_wins_in_read_mode_and_the_file_in_download_mode() {
    let f = fixture();
    std::fs::create_dir(f.root.join("5-Title")).unwrap();
    std::fs::write(f.root.join("5-Title/00000001.jpg"), b"disk").unwrap();
    f.den.find_directory(&gallery()).unwrap();
    f.cache.write(&f.den.key(0), "png", b"cache").unwrap();
    assert_eq!(f.den.page_image(0).unwrap().data, b"cache");
    f.den.set_mode(Mode::Download, &gallery()).unwrap();
    assert_eq!(f.den.page_image(0).unwrap().data, b"disk");
    // A read failure of the cache is not hidden.
    f.den.set_mode(Mode::Read, &gallery()).unwrap();
    f.cache.fail_reads.store(true, Ordering::SeqCst);
    assert!(f.den.page_image(0).is_err());
}

#[test]
fn a_file_that_cannot_be_opened_is_an_error_and_none_without_a_directory() {
    let f = fixture();
    std::fs::create_dir(f.root.join("5-Title")).unwrap();
    std::fs::write(f.root.join("5-Title/00000001.jpg"), b"disk").unwrap();
    let flaky = Flaky::new(&f.root.join("5-Title"));
    f.den.state.locked().directory = Some(flaky.clone());
    flaky.fail_open.store(true, Ordering::SeqCst);
    assert!(f.den.page_image(0).is_err());
    f.den.state.locked().directory = None;
    assert_eq!(f.den.read_file(0).unwrap(), None);
}

#[tokio::test]
async fn sink_write_chunk_writes_files_and_cache_and_enforces_cache_limit() {
    let f = fixture();
    let cache_sink = f.den.open_sink(0, "png").unwrap().unwrap();
    let cache_sink = cache_sink
        .write_chunk(bytes::Bytes::from_static(b"hello"))
        .await
        .unwrap();
    let oversized = vec![0_u8; 128 * 1024 * 1024 + 1];
    let mut cache_sink = cache_sink;
    let err = cache_sink.write(&oversized).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    let err = cache_sink
        .write_chunk(bytes::Bytes::from(oversized))
        .await
        .err()
        .unwrap();
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    let cache_sink = f.den.open_sink(2, "png").unwrap().unwrap();
    let cache_sink = cache_sink
        .write_chunk(bytes::Bytes::from_static(b"hello"))
        .await
        .unwrap();
    f.den.finish(cache_sink).unwrap();
    assert_eq!(f.den.page_image(2).unwrap().data, b"hello");

    f.den.set_mode(Mode::Download, &gallery()).unwrap();
    let file_sink = f.den.open_sink(1, "jpg").unwrap().unwrap();
    let file_sink = file_sink
        .write_chunk(bytes::Bytes::from_static(b"file-bytes"))
        .await
        .unwrap();
    f.den.finish(file_sink).unwrap();
    assert_eq!(f.den.page_image(1).unwrap().data, b"file-bytes");
}

struct DummyDir;

impl crate::Directory for DummyDir {
    fn names(&self) -> io::Result<Vec<String>> {
        Ok(Vec::new())
    }
    fn exists(&self, _name: &str) -> io::Result<bool> {
        Ok(false)
    }
    fn open(&self, _name: &str) -> io::Result<Box<dyn io::Read + Send>> {
        Err(io::Error::from(io::ErrorKind::NotFound))
    }
    fn open_seekable(&self, _name: &str) -> io::Result<Box<dyn crate::ReadSeek>> {
        Err(io::Error::from(io::ErrorKind::NotFound))
    }
    fn create(&self, _name: &str) -> io::Result<Box<dyn io::Write + Send>> {
        Err(io::Error::other("unused"))
    }
    fn rename(&self, _from: &str, _to: &str) -> io::Result<()> {
        Ok(())
    }
    fn delete(&self, _name: &str) -> io::Result<()> {
        Ok(())
    }
}

struct FailingWriter;

impl io::Write for FailingWriter {
    fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
        Err(io::Error::other("write error"))
    }
    fn flush(&mut self) -> io::Result<()> {
        Err(io::Error::other("flush error"))
    }
}

#[tokio::test]
async fn sink_file_errors_and_cancelled_blocking_fail() {
    let broken_chunk = super::sink::Sink::File {
        directory: Arc::new(DummyDir),
        temp: "broken.tmp".to_owned(),
        name: "broken.png".to_owned(),
        writer: Box::new(FailingWriter),
    };
    assert!(
        broken_chunk
            .write_chunk(bytes::Bytes::from_static(b"x"))
            .await
            .is_err()
    );
    let broken_finish = super::sink::Sink::File {
        directory: Arc::new(DummyDir),
        temp: "broken2.tmp".to_owned(),
        name: "broken2.png".to_owned(),
        writer: Box::new(FailingWriter),
    };
    assert!(broken_finish.finish().is_err());

    let dead_rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let dead_handle = dead_rt.handle().clone();
    dead_rt.shutdown_background();
    let _dead_guard = dead_handle.enter();
    let cancelled_sink = super::sink::Sink::File {
        directory: Arc::new(DummyDir),
        temp: "cancel.tmp".to_owned(),
        name: "cancel.png".to_owned(),
        writer: Box::new(FailingWriter),
    };
    let mut pinned = std::pin::pin!(cancelled_sink.write_chunk(bytes::Bytes::from_static(b"x")));
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    assert!(matches!(
        std::future::Future::poll(pinned.as_mut(), &mut cx),
        std::task::Poll::Ready(Err(_))
    ));
}
