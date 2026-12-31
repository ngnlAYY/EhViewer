//! Failing servers, caches and bytes.

use std::io;
use std::sync::Arc;

use ehviewer_engine::Engine;
use ehviewer_http::{Config as HttpConfig, MemoryJar};
use ehviewer_spider::{Blob, BlobCache};
use ehviewer_testing::{Reply, Server};
use ehviewer_thumbnail::downloaded::Galleries;
use ehviewer_thumbnail::error::Error;
use ehviewer_thumbnail::loader::{Config, Services, Thumbnails};
use ehviewer_thumbnail::request::Request;

use crate::rig::{Rig, device, fixture};

fn gallery() -> Request {
    Request::gallery("ab/cd/page.png", false, None)
}

#[tokio::test]
async fn a_missing_image_fails_and_the_failure_is_cached() {
    let rig = Rig::new(|_| Reply::status(404, "gone")).await;
    let failed = rig.thumbnails.load(&gallery()).await.unwrap_err();
    assert_eq!(failed.status(), Some(404));
    let again = rig.thumbnails.load(&gallery()).await.unwrap_err();
    assert!(matches!(again, Error::Status(404)));
    assert_eq!(rig.server.hits("/ab/cd/page.png"), 1);
}

#[tokio::test]
async fn a_server_error_is_not_cached() {
    let rig = Rig::new(|_| Reply::status(503, "busy")).await;
    for _ in 0..2 {
        let failed = rig.thumbnails.load(&gallery()).await.unwrap_err();
        assert!(matches!(failed, Error::Status(503)));
    }
    assert_eq!(rig.server.hits("/ab/cd/page.png"), 2);
}

#[tokio::test]
async fn an_empty_body_is_an_error_and_is_not_cached() {
    let rig = Rig::new(|_| Reply::ok("")).await;
    let failed = rig.thumbnails.load(&gallery()).await.unwrap_err();
    assert!(matches!(failed, Error::Empty));
    rig.thumbnails.load(&gallery()).await.unwrap_err();
    assert_eq!(rig.server.hits("/ab/cd/page.png"), 2);
}

#[tokio::test]
async fn a_body_over_the_limit_is_an_error() {
    let png = fixture("page.png");
    let rig = Rig::with(move |_| Reply::ok(&png), |config| config.max_body = 100).await;
    let failed = rig.thumbnails.load(&gallery()).await.unwrap_err();
    assert!(matches!(failed, Error::TooLarge { limit: 100 }));
}

#[tokio::test]
async fn bytes_that_are_no_image_fail_to_decode_but_stay_on_disk() {
    let rig = Rig::new(|_| Reply::ok("not an image")).await;
    let failed = rig.thumbnails.load(&gallery()).await.unwrap_err();
    assert!(matches!(failed, Error::Decode(_)));
    rig.thumbnails.load(&gallery()).await.unwrap_err();
    assert_eq!(rig.server.hits("/ab/cd/page.png"), 1);
}

#[tokio::test]
async fn a_refused_connection_is_an_http_error() {
    let rig = Rig::new(|_| Reply::ok("")).await;
    let request = Request::url("https://127.0.0.1:1/x.png");
    let failed = rig.thumbnails.load(&request).await.unwrap_err();
    assert!(matches!(failed, Error::Http(_)));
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

    fn update(
        &self,
        _key: &str,
        _tag: &str,
        _change: &mut dyn FnMut(Option<Blob>) -> Vec<u8>,
    ) -> io::Result<()> {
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

async fn over(cache: Broken) -> (Thumbnails, Server) {
    let png = fixture("page.png");
    let server = Server::start(move |_| Reply::ok(&png)).await;
    let mut http = HttpConfig::new("141.0.7390.122");
    http.routes = crate::rig::HOSTS
        .iter()
        .map(|host| ehviewer_http::Route {
            host: (*host).to_owned(),
            origin: server.origin(),
        })
        .collect();
    let thumbnails = Thumbnails::new(
        Config::new(device(34)),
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
    assert!(matches!(failed, Error::Storage(_)));
}

#[tokio::test]
async fn an_unwritable_disk_cache_fails_the_request() {
    let (thumbnails, _server) = over(Broken { reads: false }).await;
    let failed = thumbnails.load(&gallery()).await.unwrap_err();
    assert!(matches!(failed, Error::Storage(_)));
}

#[tokio::test]
async fn a_first_page_cover_loads_when_the_disk_cache_fails() {
    let rig = Rig::new(|_| Reply::status(404, "")).await;
    let page = crate::cover::png(1024, 1024, u8::MAX);
    std::fs::write(rig.download_directory("7-Title").join("00000001.png"), page).unwrap();
    for reads in [false, true] {
        let thumbnails = rig.loader_over(Arc::new(Broken { reads }));
        let loaded = thumbnails.load(&crate::cover::request()).await.unwrap();
        assert!(loaded.is_some());
    }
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
    let thumbnails = Thumbnails::new(Config::new(device(34)), services);
    let failed = thumbnails.load(&gallery()).await.unwrap_err();
    assert!(matches!(failed, Error::Task));
}
