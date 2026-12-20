//! Requests that only warm the disk cache.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use ehviewer_domain::contracts::GalleryPreview;
use ehviewer_spider::storage::DiskCache;
use ehviewer_spider::{Blob, BlobCache};
use ehviewer_thumbnail::error::Error;
use ehviewer_thumbnail::loader::Origin;
use ehviewer_thumbnail::request::{CachePolicy, Request};
use tokio::sync::{Barrier, Notify};

use crate::rig::{Rig, fixture};
use crate::server::Reply;

/// A disk cache that counts the reads that reach it.
struct Counting {
    inner: Arc<DiskCache>,
    reads: AtomicUsize,
}

impl BlobCache for Counting {
    fn contains(&self, key: &str) -> bool {
        self.inner.contains(key)
    }

    fn read(&self, key: &str) -> io::Result<Option<Blob>> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        self.inner.read(key)
    }

    fn write(&self, key: &str, tag: &str, data: &[u8]) -> io::Result<()> {
        self.inner.write(key, tag, data)
    }

    fn remove(&self, key: &str) -> bool {
        self.inner.remove(key)
    }
}

fn gated_png(gate: &Arc<Notify>) -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    let (png, gate) = (fixture("page.png"), Arc::clone(gate));
    move |_| Reply::ok(&png).gated(Arc::clone(&gate))
}

#[tokio::test]
async fn warming_an_entry_the_disk_cache_holds_reads_nothing() {
    let png = fixture("page.png");
    let rig = Rig::new(move |_| Reply::ok(&png)).await;
    let counting = Arc::new(Counting {
        inner: Arc::clone(&rig.cache),
        reads: AtomicUsize::new(0),
    });
    let loader = rig.loader_over(Arc::clone(&counting) as Arc<dyn BlobCache>);
    let request = Request::gallery("ab/cd/page.png", false, None).just_download();
    let first = loader.load(&request).await.unwrap();
    assert_eq!(first.origin, Origin::Network);
    let second = loader.load(&request).await.unwrap();
    assert_eq!(second.origin, Origin::Disk);
    assert_eq!(second.disk_key.as_deref(), Some("ab/cd/page.png"));
    assert!(second.image.is_none());
    assert_eq!(counting.reads.load(Ordering::SeqCst), 1);
    assert_eq!(rig.server.hits("/ab/cd/page.png"), 1);
}

#[tokio::test]
async fn a_warm_and_a_visible_request_of_one_disk_key_share_one_fetch() {
    let gate = Arc::new(Notify::new());
    let rig = Arc::new(Rig::new(gated_png(&gate)).await);
    let warm = Request::gallery("ab/cd/page.png", false, None).just_download();
    let mut visible = Request::gallery("ab/cd/page.png", false, None);
    visible.memory_policy = CachePolicy::DISABLED;
    let first = {
        let rig = Arc::clone(&rig);
        tokio::spawn(async move { rig.thumbnails.load(&warm).await.unwrap() })
    };
    rig.server.wait_hits("/ab/cd/page.png", 1).await;
    let second = {
        let rig = Arc::clone(&rig);
        tokio::spawn(async move { rig.thumbnails.load(&visible).await.unwrap() })
    };
    tokio::task::yield_now().await;
    gate.notify_one();
    assert_eq!(first.await.unwrap().origin, Origin::Network);
    let visible = second.await.unwrap();
    assert_eq!(visible.origin, Origin::Disk);
    assert!(visible.image.is_some());
    assert_eq!(rig.server.hits("/ab/cd/page.png"), 1);
}

#[tokio::test]
async fn the_previews_of_one_sprite_warmed_together_fetch_it_once() {
    let gate = Arc::new(Notify::new());
    let rig = Arc::new(Rig::new(gated_png(&gate)).await);
    let url = "https://x.hath.network/cm/token1/123-1.png";
    let mut tasks = Vec::new();
    for position in 0..4 {
        let rig = Arc::clone(&rig);
        let preview = GalleryPreview::v2(url, position, "", position * 8, 8, 24);
        tasks.push(tokio::spawn(async move {
            rig.thumbnails
                .load(&Request::preview(&preview).just_download())
                .await
                .unwrap()
        }));
    }
    rig.server.wait_hits("/cm/token1/123-1.png", 1).await;
    tokio::task::yield_now().await;
    gate.notify_one();
    for task in tasks {
        task.await.unwrap();
    }
    assert_eq!(rig.server.hits("/cm/token1/123-1.png"), 1);
}

#[tokio::test]
async fn the_requests_that_waited_for_a_fetch_without_an_answer_to_keep_fetch_together() {
    let gate = Arc::new(Notify::new());
    let together = Arc::new(Barrier::new(2));
    let answered = AtomicUsize::new(0);
    let rig = Arc::new(
        Rig::new({
            let gate = Arc::clone(&gate);
            move |_| {
                let reply = Reply::status(503, "");
                if answered.fetch_add(1, Ordering::SeqCst) == 0 {
                    reply.gated(Arc::clone(&gate))
                } else {
                    reply.with_barrier(Arc::clone(&together))
                }
            }
        })
        .await,
    );
    let load = || {
        let rig = Arc::clone(&rig);
        tokio::spawn(async move {
            let mut request = Request::gallery("ab/cd/page.png", false, None);
            request.memory_policy = CachePolicy::DISABLED;
            rig.thumbnails.load(&request).await.unwrap_err().error
        })
    };
    let first = load();
    rig.server.wait_hits("/ab/cd/page.png", 1).await;
    let waiting = [load(), load()];
    tokio::task::yield_now().await;
    gate.notify_one();
    assert!(matches!(first.await.unwrap(), Error::Status(503)));
    for waited in waiting {
        assert!(matches!(waited.await.unwrap(), Error::Status(503)));
    }
    assert_eq!(rig.server.hits("/ab/cd/page.png"), 3);
}
