//! Pages taken from earlier versions, a transfer that a download overtakes and
//! a download directory that is removed under a reader.

use std::collections::HashMap;
use std::io::{self, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_spider::event::PageState;
use ehviewer_spider::{
    BlobCache, Directory, Downloads, Mode, Queen, Registry, Services, StoredPage, StoredPages,
    copy_stored_page,
};
use ehviewer_testing::site::{Site, image_bytes, preview_html, ptoken};
use ehviewer_testing::{Chunk, Reply, until};
use sha1::{Digest, Sha1};
use tokio::sync::Notify;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use crate::rig::{Rig, finished, gallery, ready};

/// How the copy of one stored page goes.
#[derive(Clone)]
enum Stored {
    Image(Vec<u8>),
    /// Some bytes, then a failure.
    Broken,
    /// Some bytes, a report, then nothing until the job is cancelled.
    Stuck(UnboundedSender<()>),
}

#[derive(Default)]
struct Earlier {
    /// The pages of a token, the nearest first.
    pages: HashMap<String, Vec<Stored>>,
    stuck_ended: Mutex<Option<UnboundedSender<()>>>,
}

impl StoredPages for Earlier {
    fn find(&self, token: &str) -> Vec<StoredPage> {
        let found = self.pages.get(token).map_or(0, Vec::len);
        (0..found)
            .map(|page| StoredPage {
                // The token travels in the identifier's place for the fake.
                gallery_id: i64::from_str_radix(token, 16).unwrap(),
                page,
                extension: "png".to_owned(),
            })
            .collect()
    }

    fn copy(&self, page: &StoredPage, out: &mut dyn Write) -> io::Result<()> {
        let holders = self
            .pages
            .iter()
            .find(|(token, _)| i64::from_str_radix(token, 16).unwrap() == page.gallery_id)
            .unwrap()
            .1;
        match &holders[page.page] {
            Stored::Image(data) => out.write_all(data),
            Stored::Broken => {
                out.write_all(b"partial")?;
                Err(io::Error::other("damaged"))
            }
            Stored::Stuck(started) => {
                out.write_all(b"partial")?;
                started.send(()).unwrap();
                // Gives up, so that a copy that is never cancelled fails the
                // test instead of holding its runtime.
                let deadline = Instant::now() + Duration::from_secs(10);
                let refused = loop {
                    if let Err(error) = out.write(&[]) {
                        break error;
                    }
                    assert!(Instant::now() < deadline, "the copy was not cancelled");
                    std::thread::yield_now();
                };
                if let Some(ended) = self.stuck_ended.lock().unwrap().take() {
                    ended.send(()).unwrap();
                }
                Err(refused)
            }
        }
    }
}

struct WithEarlier {
    inner: Arc<dyn Downloads>,
    earlier: Arc<Earlier>,
    asked: AtomicUsize,
}

impl Downloads for WithEarlier {
    fn directory(
        &self,
        gallery: &GalleryItemSummary,
        create: bool,
    ) -> io::Result<Option<Arc<dyn Directory>>> {
        self.inner.directory(gallery, create)
    }

    fn earlier_pages(&self, _gallery: &GalleryItemSummary) -> Option<Arc<dyn StoredPages>> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        Some(Arc::clone(&self.earlier) as Arc<dyn StoredPages>)
    }

    fn artists_written(&self, gid: i64, artists: &[String]) {
        self.inner.artists_written(gid, artists);
    }
}

fn earlier(rig: &Rig, earlier: Earlier) -> (Registry, Arc<WithEarlier>) {
    let downloads = Arc::new(WithEarlier {
        inner: rig.downloads.clone(),
        earlier: Arc::new(earlier),
        asked: AtomicUsize::new(0),
    });
    let registry = Registry::new(
        Services {
            downloads: downloads.clone(),
            ..rig.services()
        },
        rig.config.clone().fixed(),
    );
    (registry, downloads)
}

fn holding(pages: impl IntoIterator<Item = (usize, Vec<Stored>)>) -> Earlier {
    Earlier {
        pages: pages
            .into_iter()
            .map(|(index, stored)| (ptoken(index), stored))
            .collect(),
        stuck_ended: Mutex::default(),
    }
}

fn image(text: &str) -> Vec<Stored> {
    vec![Stored::Image(text.as_bytes().to_vec())]
}

/// The pages whose images the site served.
fn served(rig: &Rig) -> Vec<String> {
    let mut paths: Vec<String> = rig
        .server
        .under("/img/")
        .iter()
        .map(|request| request.path().to_owned())
        .collect();
    paths.sort();
    paths
}

/// Downloads the gallery and returns its queen, which stays referenced.
async fn download(registry: &Registry, pages: i32) -> (Arc<Queen>, (usize, usize, bool)) {
    let (queen, mut events) = registry
        .obtain_followed(gallery(pages), Mode::Download)
        .unwrap();
    let outcome = finished(&mut events).await;
    (queen, outcome)
}

fn names(rig: &Rig) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(rig.directory())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[tokio::test]
async fn a_stored_page_of_an_earlier_version_is_copied_without_a_request_for_it() {
    let rig = Rig::new(&Site::new(3)).await;
    let (registry, downloads) =
        earlier(&rig, holding([(0, image("kept-0")), (1, image("kept-1"))]));
    let (queen, outcome) = download(&registry, 3).await;
    assert_eq!(outcome, (3, 3, false));
    assert_eq!(served(&rig), ["/img/42/2.jpg"]);
    // Neither the reader page nor the API is asked about a reused page.
    assert_eq!(rig.server.under("/s/").len(), 1);
    assert!(
        rig.server
            .under("/api.php")
            .iter()
            .all(|request| !request.body_text().contains("showpage"))
    );
    assert_eq!(downloads.asked.load(Ordering::SeqCst), 1);
    registry
        .release(&queen, Mode::Download, false)
        .await
        .unwrap();
    assert_eq!(
        names(&rig),
        [
            ".ehviewer",
            "00000001.png",
            "00000002.png",
            "00000003.jpg",
            "ComicInfo.xml"
        ]
    );
    let read = |name| std::fs::read(rig.directory().join(name)).unwrap();
    assert_eq!(read("00000001.png"), b"kept-0");
    assert_eq!(read("00000002.png"), b"kept-1");
}

#[tokio::test]
async fn a_stored_page_that_does_not_serve_is_fetched_and_leaves_no_partial_file() {
    let rig = Rig::new(&Site::new(3)).await;
    let (registry, _) = earlier(
        &rig,
        holding([
            (0, vec![Stored::Broken]),
            (1, image("")),
            // The next holder of the token serves.
            (2, vec![Stored::Broken, Stored::Image(b"second".to_vec())]),
        ]),
    );
    let (queen, outcome) = download(&registry, 3).await;
    assert_eq!(outcome, (3, 3, false));
    assert_eq!(served(&rig), ["/img/42/0.jpg", "/img/42/1.jpg"]);
    registry
        .release(&queen, Mode::Download, false)
        .await
        .unwrap();
    assert_eq!(
        names(&rig),
        [
            ".ehviewer",
            "00000001.jpg",
            "00000002.jpg",
            "00000003.png",
            "ComicInfo.xml"
        ]
    );
    let read = |name| std::fs::read(rig.directory().join(name)).unwrap();
    assert_eq!(read("00000001.jpg"), image_bytes(0));
    assert_eq!(read("00000003.png"), b"second");
}

#[tokio::test]
async fn a_forced_refetch_never_takes_a_stored_page() {
    let rig = Rig::new(&Site::new(1)).await;
    let (registry, _) = earlier(&rig, holding([(0, image("kept"))]));
    let (queen, _) = download(&registry, 1).await;
    assert_eq!(served(&rig), [] as [String; 0]);
    let mut events = queen.subscribe();
    queen.request(0, true, false).unwrap();
    ready(&mut events, 0).await;
    assert_eq!(served(&rig), ["/img/42/0.jpg"]);
    assert_eq!(queen.page_image(0).unwrap().data, image_bytes(0));
}

/// One page whose store flushes what it wrote.
struct Flushing;

impl StoredPages for Flushing {
    fn find(&self, _token: &str) -> Vec<StoredPage> {
        Vec::new()
    }

    fn copy(&self, _page: &StoredPage, out: &mut dyn Write) -> io::Result<()> {
        out.write_all(b"page")?;
        out.flush()
    }
}

/// An output that takes every byte and cannot keep them.
struct Unflushable;

impl Write for Unflushable {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Err(io::Error::other("not kept"))
    }
}

#[test]
fn a_copy_fails_when_its_output_cannot_be_flushed() {
    let page = StoredPage {
        gallery_id: 1,
        page: 0,
        extension: "png".to_owned(),
    };
    let copied = copy_stored_page(&Flushing, &page, "token", false, &mut Unflushable);
    assert_eq!(copied.unwrap_err().to_string(), "not kept");
}

/// The start of the SHA-1 of `data`, as the site names a page.
fn token_of(data: &[u8]) -> String {
    ehviewer_net::hex(&Sha1::digest(data))[..10].to_owned()
}

#[tokio::test]
async fn a_download_of_originals_takes_only_the_original_image_of_the_token() {
    let original = b"the original of page 0".to_vec();
    let tokens = [token_of(&original), token_of(b"the original of page 1")];
    let mut site = Site::new(2);
    let listed = tokens.clone();
    site.previews = Arc::new(move |preview, _| {
        let mut html = preview_html(2, 4, preview, 42);
        for (index, token) in listed.iter().enumerate() {
            html = html.replace(&ptoken(index), token);
        }
        Reply::ok(html)
    });
    let mut rig = Rig::new(&site).await;
    rig.config.download_original = true;
    let mut held = Earlier::default();
    held.pages
        .insert(tokens[0].clone(), vec![Stored::Image(original.clone())]);
    // A resample of page 1: it has the token and is not the original.
    held.pages.insert(
        tokens[1].clone(),
        vec![Stored::Image(b"a resample".to_vec())],
    );
    let (registry, _) = earlier(&rig, held);
    let (queen, outcome) = download(&registry, 2).await;
    assert_eq!(outcome, (2, 2, false));
    assert_eq!(queen.page_image(0).unwrap().data, original);
    assert_eq!(queen.page_image(1).unwrap().data, b"original-1");
    assert_eq!(rig.server.under("/orig/").len(), 1);
}

#[tokio::test]
async fn reading_takes_no_stored_page() {
    let rig = Rig::new(&Site::new(1)).await;
    let (registry, downloads) = earlier(&rig, holding([(0, image("kept"))]));
    let queen = registry.obtain(gallery(1), Mode::Read).unwrap();
    queen.await_ready().await.unwrap();
    let mut events = queen.subscribe();
    queen.request(0, false, false).unwrap();
    ready(&mut events, 0).await;
    assert_eq!(served(&rig), ["/img/42/0.jpg"]);
    assert_eq!(downloads.asked.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_download_stopped_in_the_middle_of_a_copy_leaves_no_file() {
    let rig = Rig::new(&Site::new(1)).await;
    let (started, mut copying) = unbounded_channel();
    let (ended, mut copied) = unbounded_channel();
    let mut held = holding([(0, vec![Stored::Stuck(started)])]);
    held.stuck_ended = Mutex::new(Some(ended));
    let (registry, _) = earlier(&rig, held);
    let queen = registry.obtain(gallery(1), Mode::Download).unwrap();
    copying.recv().await.unwrap();
    let release = registry.release(&queen, Mode::Download, false);
    tokio::time::timeout(Duration::from_secs(20), release)
        .await
        .expect("the copy stops with the job")
        .unwrap();
    // The release returned after the copy did.
    copied.try_recv().unwrap();
    assert_eq!(names(&rig), [".ehviewer", "ComicInfo.xml"]);
    assert_eq!(served(&rig), [] as [String; 0]);
}

#[tokio::test]
async fn a_transfer_that_a_download_overtakes_is_stored_in_the_directory() {
    let gate = Arc::new(Notify::new());
    let held = Arc::clone(&gate);
    let mut site = Site::new(3);
    site.image = Arc::new(move |index, _| {
        let image = image_bytes(index);
        if index != 0 {
            return Reply::ok(image);
        }
        // The head and a first part arrive, then the transfer stands.
        let (first, rest) = image.split_at(3);
        Reply::chunked(vec![
            Chunk::new(first),
            Chunk::new(rest).gated(Arc::clone(&held)),
        ])
    });
    let mut rig = Rig::new(&site).await;
    rig.config.timing.connect = Duration::from_secs(60);
    // No watchdog for the standing transfer.
    rig.config.timeout_speed_level = 3;
    let registry = rig.registry();
    let reading = registry.obtain(gallery(3), Mode::Read).unwrap();
    reading.await_ready().await.unwrap();
    let mut transfer = reading.subscribe();
    reading.request(0, false, false).unwrap();
    // Bytes of the page arrived, so its place in the read cache is chosen.
    until(&mut transfer, |event| {
        matches!(event, ehviewer_spider::Event::Download { index: 0, .. }).then_some(())
    })
    .await;

    let (queen, mut events) = registry
        .obtain_followed(gallery(3), Mode::Download)
        .unwrap();
    // The other pages are stored, so the download has begun.
    let mut stored = 0;
    until(&mut events, |event| {
        stored += usize::from(matches!(event, ehviewer_spider::Event::PageSuccess { .. }));
        (stored == 2).then_some(())
    })
    .await;
    assert!(!rig.directory().join("00000001.jpg").exists());
    gate.notify_one();
    assert_eq!(finished(&mut events).await, (3, 3, false));
    assert_eq!(
        std::fs::read(rig.directory().join("00000001.jpg")).unwrap(),
        image_bytes(0)
    );
    assert_eq!(queen.page_state(0), PageState::Finished);
}

#[tokio::test]
async fn pages_of_a_removed_directory_are_fetched_into_the_read_cache_again() {
    let rig = Rig::new(&Site::new(2)).await;
    let registry = rig.registry();
    let reading = registry.obtain(gallery(2), Mode::Read).unwrap();
    let (queen, _) = download(&registry, 2).await;
    registry
        .release(&queen, Mode::Download, false)
        .await
        .unwrap();
    assert_eq!(served(&rig).len(), 2);
    // One page lives in the read cache as well.
    rig.image_cache
        .write(
            &ehviewer_net::cache_keys::image_key(42, 1),
            "jpg",
            b"cached",
        )
        .unwrap();

    registry.let_go_of_directory(42);
    std::fs::remove_dir_all(rig.directory()).unwrap();
    assert_eq!(reading.page_state(0), PageState::None);
    assert_eq!(reading.page_state(1), PageState::Finished);
    assert_eq!(reading.page_image(1).unwrap().data, b"cached");

    let mut events = reading.subscribe();
    reading.request(0, false, false).unwrap();
    ready(&mut events, 0).await;
    assert_eq!(reading.page_image(0).unwrap().data, image_bytes(0));
    reading.request(1, true, false).unwrap();
    ready(&mut events, 1).await;
    assert!(!rig.directory().exists());
}
