//! The gallery loader against loopback servers that play the site.

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_engine::Engine;
use ehviewer_http::{Config as HttpConfig, MemoryJar, Route};
use ehviewer_net::gallery::GallerySite;
use ehviewer_reader::decode::StandardDecoder;
use ehviewer_reader::eh::{EhPageLoader, OpenError};
use ehviewer_reader::loader::{Config, PageLoader};
use ehviewer_reader::memory::MemoryPolicy;
use ehviewer_reader::page::PageStatus;
use ehviewer_spider::storage::{DiskCache, HostDownloads};
use ehviewer_spider::{Gallery, Mode, Registry, Services, Timing};
use ehviewer_testing::site::page_markup;
use ehviewer_testing::{Chunk, Recorded, Reply, Server};
use tempfile::TempDir;
use tokio::sync::Notify;

use crate::fixtures::{bytes, options};

const GID: i64 = 42;
const HOSTS: [&str; 6] = [
    "e-hentai.org",
    "exhentai.org",
    "api.e-hentai.org",
    "s.exhentai.org",
    "forums.e-hentai.org",
    "img.test",
];

fn ptoken(index: usize) -> String {
    format!("{index:010x}")
}

/// The site: preview pages, reader pages, the show-page API and the images.
fn site(
    pages: usize,
    image: impl Fn(usize) -> Reply + Send + Sync + 'static,
) -> impl Fn(&Recorded) -> Reply + Send + Sync + 'static {
    move |request| {
        let path = request.path();
        if path.starts_with("/g/") {
            let preview = request.query("p");
            let mut html = format!(
                "<!doctype html><html><body><div id=\"gdd\"><table><tr><td class=\"gdt1\">Length:</td><td class=\"gdt2\">{pages} pages</td></tr></table></div><div id=\"gdt\">"
            );
            for index in (preview * 4)..pages.min((preview + 1) * 4) {
                write!(
                    html,
                    "<a href=\"https://e-hentai.org/s/{}/{GID}-{}\"><div title=\"Page {}\" style=\"width:100px;height:150px;background:url(https://img.example/{index}.jpg)\"></div></a>",
                    ptoken(index),
                    index + 1,
                    index + 1
                )
                .unwrap();
            }
            html.push_str("</div></body></html>");
            Reply::ok(html)
        } else if let Some(rest) = path.strip_prefix("/s/") {
            let ordinal: usize = rest.rsplit('-').next().unwrap().parse().unwrap();
            let index = ordinal - 1;
            Reply::ok(format!(
                "<html><body><script>var showkey=\"show{index}\";</script><img src=\"http://img.test/img/{index}.jpg\" style=\"width:1px\"><a onclick=\"return nl('skip{index}')\">retry</a></body></html>"
            ))
        } else if path == "/api.php" && request.body_text().contains("\"gdata\"") {
            Reply::ok(format!(
                "{{\"gmetadata\":[{{\"gid\":{GID},\"title\":\"Title\",\"title_jpn\":\"\",\"category\":\"Misc\",\"thumb\":\"https://ehgt.org/key.jpg\",\"uploader\":null,\"posted\":\"1\",\"filecount\":\"{pages}\",\"rating\":\"4.5\",\"tags\":[\"language:english\"]}}]}}"
            ))
        } else if path == "/api.php" {
            let page = request
                .body_text()
                .split("\"page\":")
                .nth(1)
                .and_then(|rest| rest.split([',', '}']).next())
                .and_then(|digits| digits.parse::<usize>().ok())
                .unwrap_or(1);
            let index = page - 1;
            Reply::ok(format!(
                "{{\"i\":\"<img src=\\\"http://img.test/img/{index}.jpg\\\" style=\\\"width:1px\\\"><a onclick=\\\"return nl('skip{index}')\\\">retry</a>\",\"s\":\"var showkey=\\\"show{index}\\\";\"}}"
            ))
        } else if let Some(name) = path.strip_prefix("/img/") {
            image(name.trim_end_matches(".jpg").parse().unwrap())
        } else {
            Reply::status(404, "")
        }
    }
}

fn summary(pages: i32) -> GalleryItemSummary {
    GalleryItemSummary {
        title_japanese: Some("タイトル".to_owned()),
        page_count: pages,
        ..GalleryItemSummary::sample(GID)
    }
}

struct Rig {
    server: Server,
    server_paths: Box<dyn Fn() -> Vec<String>>,
    _temp: TempDir,
    registry: Arc<Registry>,
}

async fn rig(handler: impl Fn(&Recorded) -> Reply + Send + Sync + 'static, threads: usize) -> Rig {
    let server = Server::start(handler).await;
    let mut http = HttpConfig::new("141.0.7390.122");
    http.routes = HOSTS
        .iter()
        .map(|host| Route {
            host: (*host).to_owned(),
            origin: server.origin(),
        })
        .collect();
    let temp = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(temp.path().join("download")).unwrap();
    let services = Services {
        engine: Engine::new(http, Arc::new(MemoryJar::new())).unwrap(),
        downloads: Arc::new(HostDownloads::new(temp.path().join("download"))),
        image_cache: Arc::new(DiskCache::images(temp.path().join("images"), 640).unwrap()),
        info_cache: Arc::new(DiskCache::info(temp.path().join("info")).unwrap()),
    };
    let mut config = ehviewer_spider::Config::new(GallerySite::Public);
    config.delay = Duration::ZERO;
    config.threads = threads;
    config.timing = Timing {
        connect: Duration::from_secs(5),
        speed_window: Duration::from_millis(200),
        speed_sample: Duration::from_millis(50),
    };
    let paths = server.paths_handle();
    Rig {
        server,
        server_paths: Box::new(paths),
        _temp: temp,
        registry: Arc::new(Registry::new(services, config.fixed())),
    }
}

fn loader_config(prefetch: u32) -> Config {
    let mut config = Config::new(
        MemoryPolicy::plan(512 << 20, 0, false),
        Arc::new(StandardDecoder::new(options())),
    );
    config.prefetch_pages = prefetch;
    config
}

async fn open(rig: &Rig, pages: i32, prefetch: u32) -> PageLoader {
    EhPageLoader::open(
        Arc::clone(&rig.registry),
        Gallery {
            summary: summary(pages),
            tag_groups: None,
        },
        false,
        loader_config(prefetch),
    )
    .await
    .unwrap()
}

async fn until(
    loader: &PageLoader,
    index: usize,
    done: impl Fn(&PageStatus) -> bool,
) -> PageStatus {
    let mut receiver = loader.pages()[index].subscribe();
    tokio::time::timeout(
        Duration::from_secs(20),
        receiver.wait_for(|status| done(status)),
    )
    .await
    .unwrap_or_else(|_| {
        panic!(
            "page {index} did not reach the status, it is {:?}",
            loader.pages()[index].status()
        )
    })
    .unwrap()
    .clone()
}

fn is_ready(status: &PageStatus) -> bool {
    matches!(status, PageStatus::Ready(_))
}

fn size(status: &PageStatus) -> (u32, u32) {
    match status {
        PageStatus::Ready(image) => (image.size().width, image.size().height),
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn a_gallery_page_is_fetched_decoded_and_preloaded_around() {
    let rig = rig(site(20, |_| Reply::ok(bytes("page.png"))), 3).await;
    let loader = open(&rig, 20, 2).await;
    assert_eq!(loader.size(), 20);
    assert_eq!(loader.title(), "Title");
    loader.request(0).unwrap();
    assert_eq!(size(&until(&loader, 0, is_ready).await), (32, 48));
    for index in [1, 2] {
        assert_eq!(size(&until(&loader, index, is_ready).await), (32, 48));
    }
    assert!(matches!(loader.pages()[3].status(), PageStatus::Wait));
    loader.request(1).unwrap();
    assert_eq!(size(&until(&loader, 1, is_ready).await), (32, 48));
    assert_eq!(
        (rig.server_paths)()
            .iter()
            .filter(|path| *path == "/img/1.jpg")
            .count(),
        1
    );
    assert_eq!(loader.image_filename(0).as_deref(), Some("Title - 1.jpg"));
    let mut saved = Vec::new();
    assert!(loader.save(0, &mut saved));
    assert_eq!(saved, bytes("page.png"));
    assert!(!loader.save(5, &mut saved));
    assert_eq!(loader.image_filename(5), None);
    let progress = loader.close().unwrap();
    assert_eq!((progress.gallery_id, progress.page), (GID, 0));
    tokio::task::yield_now().await;
}

#[tokio::test]
async fn a_stored_gallery_page_is_decoded_again_without_a_request_or_a_download() {
    let rig = rig(site(20, |_| Reply::ok(bytes("page.png"))), 3).await;
    let loader = open(&rig, 20, 2).await;
    loader.request(0).unwrap();
    let mut images = Vec::new();
    for index in 0..3 {
        match until(&loader, index, is_ready).await {
            PageStatus::Ready(image) => images.push(image),
            other => panic!("{other:?}"),
        }
    }
    // The images go and the files stay: the pages around the reader are
    // decoded from them.
    loader.cancel_request(0);
    loader.restart();
    for (index, old) in images.iter().enumerate() {
        until(
            &loader,
            index,
            |status| matches!(status, PageStatus::Ready(image) if !Arc::ptr_eq(image, old)),
        )
        .await;
    }
    let paths = (rig.server_paths)();
    for index in 0..3 {
        let image = format!("/img/{index}.jpg");
        assert_eq!(paths.iter().filter(|path| **path == image).count(), 1);
    }
    loader.close();
}

#[tokio::test]
async fn download_progress_shows_while_a_page_arrives_and_a_stalled_page_fails() {
    let image = bytes("page.png");
    let half = image.len() / 2;
    let stall = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let flag = Arc::clone(&stall);
    let rig = rig(
        site(3, move |_| {
            if flag.load(std::sync::atomic::Ordering::SeqCst) {
                Reply::ok(bytes("page.png")).stalling_after(half)
            } else {
                Reply::ok(bytes("page.png"))
            }
        }),
        3,
    )
    .await;
    let loader = open(&rig, 3, 0).await;
    loader.request(0).unwrap();
    let loading = until(
        &loader,
        0,
        |status| matches!(status, PageStatus::Loading { progress } if *progress > 0.0),
    )
    .await;
    let PageStatus::Loading { progress } = loading else {
        unreachable!()
    };
    assert!((0.3..0.7).contains(&progress), "{progress}");
    let failed = until(&loader, 0, |status| matches!(status, PageStatus::Failed(_))).await;
    assert!(
        matches!(failed, PageStatus::Failed(Some(ref error)) if error.text() == "Timeout"),
        "{failed:?}"
    );
    stall.store(false, std::sync::atomic::Ordering::SeqCst);
    loader.retry_page(0, false).unwrap();
    assert_eq!(size(&until(&loader, 0, is_ready).await), (32, 48));
    loader.close();
}

#[tokio::test]
async fn a_page_sent_without_its_length_is_shown() {
    let rig = rig(
        site(3, |_| {
            let image = bytes("page.png");
            let (first, rest) = image.split_at(image.len() / 2);
            Reply::chunked(vec![Chunk::new(first), Chunk::new(rest)])
        }),
        3,
    )
    .await;
    let loader = open(&rig, 3, 0).await;
    loader.request(0).unwrap();
    assert_eq!(size(&until(&loader, 0, is_ready).await), (32, 48));
    loader.close();
}

#[tokio::test]
async fn a_page_beyond_the_quota_fails_with_its_reason_and_loads_once_there_is_some() {
    let exhausted = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let flag = Arc::clone(&exhausted);
    let pages = site(3, |_| Reply::ok(bytes("page.png")));
    let rig = rig(
        move |request| {
            if request.path().starts_with("/s/") && flag.load(std::sync::atomic::Ordering::SeqCst) {
                Reply::ok(page_markup(0, "https://ehgt.org/g/509.gif"))
            } else {
                pages(request)
            }
        },
        3,
    )
    .await;
    let loader = open(&rig, 3, 0).await;
    loader.request(0).unwrap();
    let failed = until(&loader, 0, |status| matches!(status, PageStatus::Failed(_))).await;
    assert!(
        matches!(failed, PageStatus::Failed(Some(ref error)) if error.text() == "Image quota exhausted"),
        "{failed:?}"
    );
    exhausted.store(false, std::sync::atomic::Ordering::SeqCst);
    loader.retry_page(0, false).unwrap();
    assert_eq!(size(&until(&loader, 0, is_ready).await), (32, 48));
    loader.close();
}

#[tokio::test]
async fn the_page_on_screen_is_fetched_before_the_pages_preloaded_ahead_of_it() {
    let gate = Arc::new(Notify::new());
    let server_gate = Arc::clone(&gate);
    let rig = rig(
        site(20, move |index| {
            let reply = Reply::ok(bytes("page.png"));
            if index == 0 {
                reply.gated(Arc::clone(&server_gate))
            } else {
                reply
            }
        }),
        1,
    )
    .await;
    let loader = open(&rig, 20, 2).await;
    loader.request(0).unwrap();
    rig.server.wait_under("/img/0.jpg", 1).await;
    loader.set_start_page(2);
    gate.notify_one();
    for index in [0, 2, 1] {
        until(&loader, index, is_ready).await;
    }
    rig.server.wait_under("/img/1.jpg", 1).await;
    let images: Vec<String> = (rig.server_paths)()
        .into_iter()
        .filter(|path| path.starts_with("/img/"))
        .collect();
    assert_eq!(images, ["/img/0.jpg", "/img/2.jpg", "/img/1.jpg"]);
    loader.close();
}

#[tokio::test]
async fn jumping_ahead_cancels_the_queued_preloads_behind() {
    let gate = Arc::new(Notify::new());
    let server_gate = Arc::clone(&gate);
    let rig = rig(
        site(20, move |index| {
            let reply = Reply::ok(bytes("page.png"));
            if index == 0 {
                reply.gated(Arc::clone(&server_gate))
            } else {
                reply
            }
        }),
        1,
    )
    .await;
    let loader = open(&rig, 20, 2).await;
    loader.request(0).unwrap();
    rig.server.wait_under("/img/0.jpg", 1).await;
    loader.request(12).unwrap();
    gate.notify_waiters();
    for index in 0..3 {
        let failed = until(&loader, index, |status| {
            matches!(status, PageStatus::Failed(_))
        })
        .await;
        assert!(
            matches!(failed, PageStatus::Failed(Some(ref error)) if error.text() == "Cancelled"),
            "page {index}: {failed:?}"
        );
    }
    until(&loader, 12, is_ready).await;
    // The pages ahead are fetched, and decoded once they are stored.
    for index in [13, 14] {
        until(&loader, index, |status| {
            matches!(status, PageStatus::Loading { .. } | PageStatus::Ready(_))
        })
        .await;
    }
    let paths = (rig.server_paths)();
    assert!(!paths.contains(&"/img/1.jpg".to_owned()), "{paths:?}");
    assert!(!paths.contains(&"/img/2.jpg".to_owned()), "{paths:?}");
    loader.close();
}

#[tokio::test]
async fn a_gallery_without_pages_does_not_open_and_releases_its_reference() {
    let rig = rig(|_| Reply::status(500, ""), 3).await;
    let error = EhPageLoader::open(
        Arc::clone(&rig.registry),
        Gallery {
            summary: summary(0),
            tag_groups: None,
        },
        false,
        loader_config(2),
    )
    .await
    .err()
    .unwrap();
    assert!(matches!(error, OpenError::Spider(_)), "{error}");
    assert_eq!(error.to_string(), "the gallery has no usable page count");
}

#[tokio::test]
async fn a_dropped_open_gives_its_reference_back() {
    let gate = Arc::new(Notify::new());
    let server_gate = Arc::clone(&gate);
    let rig = rig(move |_| Reply::ok("").gated(Arc::clone(&server_gate)), 3).await;
    let opening = tokio::spawn(EhPageLoader::open(
        Arc::clone(&rig.registry),
        Gallery {
            summary: summary(5),
            tag_groups: None,
        },
        false,
        loader_config(2),
    ));
    rig.server.wait_under("/g/", 1).await;
    opening.abort();
    assert!(
        opening
            .await
            .err()
            .is_some_and(|error| error.is_cancelled())
    );
    gate.notify_waiters();
    tokio::task::yield_now().await;
    // Nothing else holds the gallery, so a new reference is the last one.
    let queen = rig
        .registry
        .obtain(
            Gallery {
                summary: summary(5),
                tag_groups: None,
            },
            Mode::Read,
        )
        .unwrap();
    assert!(
        rig.registry
            .release(&queen, Mode::Read, false)
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn dropping_a_gallery_loader_or_closing_it_twice_stops_its_pump_cleanly() {
    let first = rig(site(2, |_| Reply::ok(bytes("page.png"))), 1).await;
    let loader = open(&first, 2, 0).await;
    assert!(loader.close().is_some());
    assert!(loader.close().is_none());

    let rig = rig(site(2, |_| Reply::ok(bytes("page.png"))), 1).await;
    let held = rig
        .registry
        .obtain(
            Gallery {
                summary: summary(2),
                tag_groups: None,
            },
            Mode::Read,
        )
        .unwrap();
    let loader = open(&rig, 2, 0).await;
    let mut events = held.subscribe();
    drop(loader);
    held.request(0, false, false).unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        while let Some(event) = events.recv().await {
            if matches!(event, ehviewer_spider::Event::PageReady { index: 0 }) {
                break;
            }
        }
    })
    .await
    .expect("page ready");
    // The dropped loader has given its reference back, so this one is the last.
    assert!(
        rig.registry
            .release(&held, Mode::Read, false)
            .await
            .unwrap()
    );
}

#[test]
fn a_loader_error_opens_with_its_own_message() {
    let error = OpenError::from(ehviewer_reader::loader::Error::NoPages);
    assert_eq!(error.to_string(), "the gallery has no pages");
}
