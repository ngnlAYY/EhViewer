use ehviewer_domain::session::Failure;
use ehviewer_engine::Error;
use ehviewer_net::gallery::archive::parse_list;
use ehviewer_net::{home, torrent};
use ehviewer_testing::{Reply, Server};

use crate::support::{
    EX, PUBLIC, answering, answering_without_timeouts, engine_for, failure, fixture, serving,
    serving_without_timeouts, shared_fixture,
};

const FUNDS: &str = "<p>Available: 1,234 Credits</p><p>Available: 56 kGP</p>";
const GALLERY: &str = "https://e-hentai.org/g/42/0123456789";

fn archive_link(target: &str) -> String {
    format!(
        "<!doctype html><html><body><div id=\"continue\"><a href=\"{target}\">Continue</a></div></body></html>"
    )
}

#[tokio::test]
async fn the_torrent_list_is_the_parsers_page() {
    let (engine, server) = serving(fixture("torrent_list.html")).await;
    let page = engine.torrent_list(PUBLIC, 42, "0123456789").await.unwrap();
    assert_eq!(page, torrent::parse(&fixture("torrent_list.html")).unwrap());
    assert_ne!(page.torrents, [] as [_; 0]);
    let request = &server.requests()[0];
    assert_eq!(request.target, "/gallerytorrents.php?gid=42&t=0123456789");
    assert_eq!(request.header("Referer"), Some(GALLERY));
}

#[tokio::test]
async fn the_torrent_key_needs_a_signed_in_user() {
    let (engine, server) = serving("Your current key is: <b>abc</b>").await;
    assert_eq!(engine.torrent_key().await.unwrap(), None);
    assert_eq!(server.requests(), [] as [_; 0]);
}

#[tokio::test]
async fn the_torrent_key_is_prefixed_with_the_user_id() {
    let server = Server::start(|_| Reply::ok("Your current key is: <b>abc</b>")).await;
    let (engine, jar) = engine_for(&server);
    ehviewer_http::CookieJar::store(
        &*jar,
        &"https://e-hentai.org/".parse().unwrap(),
        "ipb_member_id=777",
    );
    assert_eq!(
        engine.torrent_key().await.unwrap().as_deref(),
        Some("777xabc")
    );
    assert_eq!(server.requests()[0].path(), "/home.php");
}

#[tokio::test]
async fn a_home_page_without_a_key_is_a_parse_failure() {
    let server = Server::start(|_| Reply::ok("<html>no key</html>")).await;
    let (engine, jar) = engine_for(&server);
    ehviewer_http::CookieJar::store(
        &*jar,
        &"https://e-hentai.org/".parse().unwrap(),
        "ipb_member_id=777",
    );
    assert!(matches!(
        engine.torrent_key().await,
        Err(ehviewer_engine::Error::ParseFailure)
    ));
}

#[tokio::test]
async fn the_archive_list_of_the_public_site_carries_the_pages_funds() {
    let (engine, server) = serving(shared_fixture("archives_with_funds.html")).await;
    let page = engine.archive_list(PUBLIC, 42, "0123456789").await.unwrap();
    assert_eq!(
        page,
        parse_list(&shared_fixture("archives_with_funds.html"), true).unwrap()
    );
    assert!(page.funds.is_some());
    let request = &server.requests()[0];
    assert_eq!(request.target, "/archiver.php?gid=42&token=0123456789");
    assert_eq!(request.header("Referer"), Some(GALLERY));
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn the_archive_list_of_exhentai_reads_the_funds_page_too() {
    let (engine, server) = answering(|request| match request.path() {
        "/exchange.php" => Reply::ok(FUNDS),
        _ => Reply::ok(shared_fixture("archives_with_funds.html")),
    })
    .await;
    let page = engine.archive_list(EX, 42, "0123456789").await.unwrap();
    let expected = parse_list(&shared_fixture("archives_with_funds.html"), false).unwrap();
    assert_eq!(page.options, expected.options);
    assert_eq!(page.funds, Some(home::parse_funds(FUNDS).unwrap()));
    let mut paths = server.paths();
    paths.sort_unstable();
    assert_eq!(paths, ["/archiver.php", "/exchange.php"]);
}

#[tokio::test]
async fn an_archive_page_without_funds_is_the_parsers_failure() {
    let (engine, _server) =
        serving("<!doctype html><html><body><div id=\"db\"><div></div></div></body></html>").await;
    assert!(matches!(
        failure(engine.archive_list(PUBLIC, 42, "0123456789").await),
        Failure::Other(_)
    ));
}

#[tokio::test]
async fn an_archive_download_returns_the_url_the_site_prepares() {
    let target = "https://archive.example/dl/abc?start=1";
    let (engine, server) = serving(archive_link(target)).await;
    let url = engine
        .archive_download(PUBLIC, 42, "0123456789", "org", false)
        .await
        .unwrap();
    assert_eq!(url.as_deref(), Some(target));
    let request = &server.requests()[0];
    assert_eq!(request.method, "POST");
    assert_eq!(request.target, "/archiver.php?gid=42&token=0123456789");
    assert_eq!(
        request.body_text(),
        "dltype=org&dlcheck=Download+Original+Archive"
    );
    assert_eq!(request.header("Origin"), Some("https://e-hentai.org"));
    assert_eq!(request.header("Referer"), Some(GALLERY));
}

#[tokio::test(start_paused = true)]
async fn a_resample_archive_asks_again_a_second_later() {
    let count = std::sync::atomic::AtomicUsize::new(0);
    let (engine, server) = answering_without_timeouts(move |_| {
        if count.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
            Reply::ok("<!doctype html><html><body>preparing</body></html>")
        } else {
            Reply::ok(archive_link("https://archive.example/dl/x?start=1"))
        }
    })
    .await;
    let started = tokio::time::Instant::now();
    let url = engine
        .archive_download(PUBLIC, 42, "0123456789", "640", false)
        .await
        .unwrap();
    assert_eq!(url.as_deref(), Some("https://archive.example/dl/x?start=1"));
    assert!(started.elapsed() >= std::time::Duration::from_secs(1));
    let requests = server.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(
        requests[1].body_text(),
        "dltype=640&dlcheck=Download+Resample+Archive"
    );
}

#[tokio::test(start_paused = true)]
async fn an_archive_that_stays_unprepared_is_unavailable() {
    let (engine, server) =
        serving_without_timeouts("<!doctype html><html><body>preparing</body></html>").await;
    let result = engine
        .archive_download(PUBLIC, 42, "640", "640", false)
        .await;
    assert_eq!(
        failure(result),
        Failure::Other("Archive unavailable".to_owned())
    );
    assert_eq!(server.requests().len(), 2);
}

#[tokio::test]
async fn an_h_at_h_download_has_no_url_and_is_asked_once() {
    let (engine, server) = serving(archive_link("https://archive.example/dl/x?start=1")).await;
    let result = engine
        .archive_download(PUBLIC, 42, "0123456789", "org", true)
        .await
        .unwrap();
    assert_eq!(result, None);
    assert_eq!(server.requests()[0].body_text(), "hathdl_xres=org");
    let (engine, server) = serving("<!doctype html><html><body>queued</body></html>").await;
    let result = engine
        .archive_download(PUBLIC, 42, "0123456789", "org", true)
        .await
        .unwrap();
    assert_eq!(result, None);
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn an_archive_download_reports_the_sites_refusals() {
    let (engine, _server) = serving(
        "<html>You must have a H@H client assigned to your account to use this feature.</html>",
    )
    .await;
    let result = engine
        .archive_download(PUBLIC, 42, "0123456789", "org", true)
        .await;
    assert_eq!(failure(result), Failure::NoHathClient);
    let (engine, _server) =
        serving("<html>You do not have enough funds to download this archive.</html>").await;
    let result = engine
        .archive_download(PUBLIC, 42, "0123456789", "org", false)
        .await;
    assert_eq!(failure(result), Failure::InsufficientFunds);
}

#[tokio::test]
async fn an_archive_list_and_download_take_a_plain_text_answer_for_a_ban() {
    let body = "Your IP address has been temporarily banned";
    let (engine, _server) = serving(body).await;
    let list = engine.archive_list(PUBLIC, 42, "0123456789").await;
    assert_eq!(failure(list), Failure::IpBanned(body.to_owned()));
    let download = engine
        .archive_download(PUBLIC, 42, "0123456789", "org", false)
        .await;
    assert_eq!(failure(download), Failure::IpBanned(body.to_owned()));
}

#[tokio::test]
async fn an_hath_download_the_site_does_not_take_fails() {
    let (engine, _server) = answering(|_| Reply::status(503, "<!DOCTYPE html><html></html>")).await;
    let result = engine
        .archive_download(PUBLIC, 42, "0123456789", "org", true)
        .await;
    assert!(matches!(result, Err(Error::HttpStatus(503))), "{result:?}");
}
