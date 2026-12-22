//! The services of the application as it is built for release, seen from
//! outside the crate.

use std::thread;
use std::time::{Duration, Instant};

use ehviewer::services::{Desktop, Services};
use ehviewer_http::Route;
use ehviewer_testing::closed_origin;

#[test]
fn the_startup_tasks_run_on_after_the_start_returns() {
    let root = tempfile::tempdir().unwrap();
    let origin = closed_origin();
    let routes = [
        "e-hentai.org",
        "api.e-hentai.org",
        "raw.githubusercontent.com",
    ]
    .map(|host| Route {
        host: host.to_owned(),
        origin: origin.clone(),
    });
    let host = Desktop::new(root.path()).with_routes(routes.into());
    let services = Services::start(&host).unwrap();
    let limit = Instant::now() + Duration::from_secs(10);
    while !services.initialized() {
        assert!(Instant::now() < limit, "the download list was not prepared");
        thread::sleep(Duration::from_millis(5));
    }
}
