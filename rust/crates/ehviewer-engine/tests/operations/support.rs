//! The engine under test and the fixtures it reads.

use std::path::PathBuf;
use std::sync::Arc;

use ehviewer_domain::session::Failure;
use ehviewer_engine::{Engine, Error};
use ehviewer_http::{Config, MemoryJar, Route};
use ehviewer_net::gallery::GallerySite;
use ehviewer_testing::{Recorded, Reply, Server};

pub const CHROME: &str = "141.0.7390.122";

/// Every host the engine addresses.
const HOSTS: [&str; 5] = [
    "e-hentai.org",
    "exhentai.org",
    "api.e-hentai.org",
    "s.exhentai.org",
    "forums.e-hentai.org",
];

pub const PUBLIC: GallerySite = GallerySite::Public;
pub const EX: GallerySite = GallerySite::ExHentai;

/// The configuration that serves every site host from `server`.
pub fn routed(server: &Server) -> Config {
    let mut config = Config::new(CHROME);
    config.routes = HOSTS
        .iter()
        .map(|host| Route {
            host: (*host).to_owned(),
            origin: server.origin(),
        })
        .collect();
    config
}

/// An engine whose every site host is served by `server`, and its cookie jar.
pub fn engine_for(server: &Server) -> (Engine, Arc<MemoryJar>) {
    let config = routed(server);
    let jar = Arc::new(MemoryJar::new());
    let engine = Engine::new(config, jar.clone()).expect("engine");
    (engine, jar)
}

/// A server that answers every request with `body`, and an engine for it.
pub async fn serving(body: impl AsRef<[u8]> + Send + Sync + 'static) -> (Engine, Server) {
    answering(move |_| Reply::ok(&body)).await
}

/// Like [`serving`], with transport timeouts disabled for `start_paused` tests.
pub async fn serving_without_timeouts(
    body: impl AsRef<[u8]> + Send + Sync + 'static,
) -> (Engine, Server) {
    answering_without_timeouts(move |_| Reply::ok(&body)).await
}

/// A server running `handler`, and an engine for it.
pub async fn answering(
    handler: impl Fn(&Recorded) -> Reply + Send + Sync + 'static,
) -> (Engine, Server) {
    let server = Server::start(handler).await;
    let (engine, _) = engine_for(&server);
    (engine, server)
}

/// Like [`answering`], with transport timeouts disabled for `start_paused` tests.
pub async fn answering_without_timeouts(
    handler: impl Fn(&Recorded) -> Reply + Send + Sync + 'static,
) -> (Engine, Server) {
    let server = Server::start(handler).await;
    let mut config = routed(&server);
    config.timeouts = ehviewer_net::http_defaults::Timeouts::default();
    let engine = Engine::new(config, Arc::new(MemoryJar::new())).expect("engine");
    (engine, server)
}

/// An engine whose hosts are routed to a port nothing listens on.
pub fn unreachable_engine() -> Engine {
    let mut config = Config::new(CHROME);
    config.routes = HOSTS
        .iter()
        .map(|host| Route {
            host: (*host).to_owned(),
            origin: "http://127.0.0.1:1".to_owned(),
        })
        .collect();
    Engine::new(config, Arc::new(MemoryJar::new())).expect("engine")
}

/// The business failure of an error, which the test expects to be one.
pub fn failure<T: std::fmt::Debug>(result: Result<T, Error>) -> Failure {
    match result {
        Err(Error::Failure(failure)) => failure,
        other => panic!("expected a business failure, got {other:?}"),
    }
}

fn directory(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(relative)
}

/// A fixture of `ehviewer-net`.
pub fn fixture(name: &str) -> String {
    std::fs::read_to_string(directory("../ehviewer-net/test_data").join(name)).expect("fixture")
}

/// A fixture shared by several crates.
pub fn shared_fixture(name: &str) -> String {
    std::fs::read_to_string(directory("../../test_data").join(name)).expect("shared fixture")
}
