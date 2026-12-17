//! Failing servers, caches and bytes.

use std::io;
use std::sync::Arc;

use ehviewer_engine::Engine;
use ehviewer_http::{Config as HttpConfig, MemoryJar};
use ehviewer_spider::{Blob, BlobCache};
use ehviewer_thumbnail::downloaded::Galleries;
use ehviewer_thumbnail::error::{Error, ErrorImage};
use ehviewer_thumbnail::loader::{Config, Services, Thumbnails};
use ehviewer_thumbnail::memory::MemoryBudget;
use ehviewer_thumbnail::request::Request;

use crate::rig::{Rig, device, fixture};
use crate::server::Reply;

fn gallery() -> Request {
    Request::gallery("ab/cd/page.png", false, None)
}

#[tokio::test]
async fn a_missing_image_fails_and_the_failure_is_cached() {
    let rig = Rig::new(|_| Reply::status(404, "gone")).await;
    let failed = rig.thumbnails.load(&gallery()).await.unwrap_err();
    assert!(matches!(failed.error, Error::Status(404)));
    assert_eq!(failed.image, ErrorImage::ImageFailed);
    assert!(failed.error.refreshes_profile());
    let again = rig.thumbnails.load(&gallery()).await.unwrap_err();
    assert!(matches!(again.error, Error::Status(404)));
    assert_eq!(rig.server.hits("/ab/cd/page.png"), 1);
}

#[tokio::test]
async fn a_server_error_is_not_cached() {
    let rig = Rig::new(|_| Reply::status(503, "busy")).await;
    for _ in 0..2 {
        let failed = rig.thumbnails.load(&gallery()).await.unwrap_err();
        assert!(matches!(failed.error, Error::Status(503)));
        assert!(!failed.error.refreshes_profile());
    }
    assert_eq!(rig.server.hits("/ab/cd/page.png"), 2);
}

#[tokio::test]
async fn an_empty_body_is_an_error_and_is_not_cached() {
    let rig = Rig::new(|_| Reply::ok("")).await;
    let failed = rig.thumbnails.load(&gallery()).await.unwrap_err();
    assert!(matches!(failed.error, Error::Empty));
    rig.thumbnails.load(&gallery()).await.unwrap_err();
    assert_eq!(rig.server.hits("/ab/cd/page.png"), 2);
}

#[tokio::test]
async fn a_body_over_the_limit_is_an_error() {
    let png = fixture("page.png");
    let rig = Rig::with(34, move |_| Reply::ok(&png), |config| config.max_body = 100).await;
    let failed = rig.thumbnails.load(&gallery()).await.unwrap_err();
    assert!(matches!(failed.error, Error::TooLarge { limit: 100 }));
}

#[tokio::test]
async fn bytes_that_are_no_image_fail_to_decode_but_stay_on_disk() {
    let rig = Rig::new(|_| Reply::ok("not an image")).await;
    let failed = rig.thumbnails.load(&gallery()).await.unwrap_err();
    assert!(matches!(failed.error, Error::Decode(_)));
    assert_eq!(rig.thumbnails.memory_size(), 0);
    rig.thumbnails.load(&gallery()).await.unwrap_err();
    assert_eq!(rig.server.hits("/ab/cd/page.png"), 1);
}

#[tokio::test]
async fn a_refused_connection_is_an_http_error() {
    let rig = Rig::new(|_| Reply::ok("")).await;
    let mut request = Request::url("https://127.0.0.1:1/x.png");
    request.memory_policy = ehviewer_thumbnail::request::CachePolicy::DISABLED;
    let failed = rig.thumbnails.load(&request).await.unwrap_err();
    assert!(matches!(failed.error, Error::Http(_)));
}

#[derive(Debug)]
struct Broken {
    reads: bool,
}

impl BlobCache for Broken {
    fn contains(&self, _key: &str) -> bool {
        false
    }

    fn read(&self, _key: &str) -> io::Result<Option<Blob>> {
        if self.reads {
            Err(io::Error::other("unreadable"))
        } else {
            Ok(None)
        }
    }

    fn write(&self, _key: &str, _tag: &str, _data: &[u8]) -> io::Result<()> {
        Err(io::Error::other("full"))
    }

    fn remove(&self, _key: &str) -> bool {
        false
    }
}

struct Nothing;

impl Galleries for Nothing {
    fn directory(&self, _dirname: &str) -> io::Result<Option<Arc<dyn ehviewer_spider::Directory>>> {
        Ok(None)
    }

    fn record_thumb_key(&self, _gid: i64, _key: &str) -> io::Result<()> {
        Ok(())
    }
}

async fn over(cache: Broken) -> (Thumbnails, crate::server::Server) {
    let png = fixture("page.png");
    let server = crate::server::Server::start(move |_| Reply::ok(&png)).await;
    let mut http = HttpConfig::new("141.0.7390.122");
    http.routes = crate::rig::HOSTS
        .iter()
        .map(|host| ehviewer_http::Route {
            host: (*host).to_owned(),
            origin: server.origin(),
        })
        .collect();
    let thumbnails = Thumbnails::new(
        Config::new(device(34), MemoryBudget { bytes: 1 << 20 }),
        Services {
            engine: Engine::new(http, Arc::new(MemoryJar::new())).unwrap(),
            cache: Arc::new(cache),
            galleries: Arc::new(Nothing),
            platform: None,
        },
    );
    (thumbnails, server)
}

#[tokio::test]
async fn an_unreadable_disk_cache_fails_the_request() {
    let (thumbnails, _server) = over(Broken { reads: true }).await;
    let failed = thumbnails.load(&gallery()).await.unwrap_err();
    assert!(matches!(failed.error, Error::Storage(_)));
}

#[tokio::test]
async fn an_unwritable_disk_cache_fails_the_request() {
    let (thumbnails, _server) = over(Broken { reads: false }).await;
    let failed = thumbnails.load(&gallery()).await.unwrap_err();
    assert!(matches!(failed.error, Error::Storage(_)));
}

#[derive(Debug)]
struct Panicking;

impl ehviewer_reader::decode::PlatformDecoder for Panicking {
    fn decode(
        &self,
        _request: &ehviewer_reader::decode::PlatformRequest<'_>,
    ) -> Result<ehviewer_reader::decode::PlatformImage, ehviewer_reader::decode::Error> {
        panic!("the platform decoder panics");
    }
}

#[tokio::test]
async fn a_decoder_that_panics_is_a_failed_task() {
    let mut heic = vec![0, 0, 0, 24];
    heic.extend_from_slice(b"ftypheic");
    heic.extend_from_slice(&[0; 12]);
    let rig = Rig::new(move |_| Reply::ok(&heic)).await;
    let services = Services {
        engine: {
            let mut http = HttpConfig::new("141.0.7390.122");
            http.routes = crate::rig::HOSTS
                .iter()
                .map(|host| ehviewer_http::Route {
                    host: (*host).to_owned(),
                    origin: rig.server.origin(),
                })
                .collect();
            Engine::new(http, Arc::new(MemoryJar::new())).unwrap()
        },
        cache: Arc::clone(&rig.cache) as Arc<dyn BlobCache>,
        galleries: Arc::new(Nothing),
        platform: Some(Arc::new(Panicking)),
    };
    let thumbnails = Thumbnails::new(
        Config::new(device(34), MemoryBudget { bytes: 1 << 20 }),
        services,
    );
    let failed = thumbnails.load(&gallery()).await.unwrap_err();
    assert!(matches!(failed.error, Error::Task));
}
