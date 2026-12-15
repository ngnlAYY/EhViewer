use std::sync::Arc;

use ehviewer_domain::contracts::ArchiveOption;
use ehviewer_preferences::preferences::Value;
use ehviewer_screens::env::Env;
use tokio::runtime::Runtime;

use crate::services::testing::{Reply, Server, closed_origin, routes};
use crate::services::{Desktop, Services};

const TORRENTS: &str =
    include_str!("../../../../../crates/ehviewer-net/test_data/torrent_list.html");
const ARCHIVES: &str = include_str!("../../../../../test_data/archives_with_funds.html");
const LINK: &str = "<!doctype html><html><body><div id=\"continue\"><a href=\"https://archive.example/dl\">Continue</a></div></body></html>";

struct Rig {
    runtime: Runtime,
    services: Arc<Services>,
    server: Server,
    _root: tempfile::TempDir,
}

fn rig(origin: Option<&str>, reply: impl Fn(&str) -> Reply + Send + Sync + 'static) -> Rig {
    let runtime = Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(reply));
    let root = tempfile::tempdir().unwrap();
    let origin = origin.map_or_else(|| server.origin(), str::to_owned);
    let services =
        Services::start(&Desktop::new(root.path()).with_routes(routes(&origin))).unwrap();
    services.wait_for_background();
    Rig {
        runtime,
        services: Arc::new(services),
        server,
        _root: root,
    }
}

fn torrent_site(target: &str) -> Reply {
    if target.starts_with("/gallerytorrents.php") {
        Reply::ok(TORRENTS).with(
            "Set-Cookie",
            "ipb_member_id=777; Domain=.e-hentai.org; Path=/",
        )
    } else {
        Reply::ok("Your current key is: <b>abc</b>")
    }
}

#[test]
fn the_torrents_come_with_the_tracker_key_of_the_signed_in_user() {
    let rig = rig(None, torrent_site);
    let transfers = rig.services.transfers();
    let guest = rig
        .runtime
        .block_on(transfers.torrents(42, "0123456789".to_owned()))
        .unwrap();
    assert_eq!(guest.torrents.len(), 2);
    assert_eq!(guest.key, None);

    let member = rig
        .runtime
        .block_on(transfers.torrents(42, "0123456789".to_owned()))
        .unwrap();
    assert_eq!(member.key.as_deref(), Some("777xabc"));
    assert!(
        rig.server
            .targets()
            .iter()
            .any(|target| target == "/gallerytorrents.php?gid=42&t=0123456789")
    );
}

#[test]
fn the_archive_options_carry_the_funds() {
    let rig = rig(None, |_| Reply::ok(ARCHIVES));
    let page = rig
        .runtime
        .block_on(
            rig.services
                .transfers()
                .archives(42, "0123456789".to_owned()),
        )
        .unwrap();
    assert!(!page.options.is_empty());
    assert!(page.funds.is_some());
}

#[test]
fn an_archive_request_returns_the_address_the_site_prepares() {
    let rig = rig(None, |_| Reply::ok(LINK));
    let option = ArchiveOption {
        resolution: "org".to_owned(),
        name: String::new(),
        size: "1 MiB".to_owned(),
        cost: "Free!".to_owned(),
        is_hath: false,
    };
    let address = rig
        .runtime
        .block_on(
            rig.services
                .transfers()
                .request_archive(42, "0123456789".to_owned(), option),
        )
        .unwrap();
    assert_eq!(
        address.as_deref(),
        Some("https://archive.example/dl?start=1")
    );
}

#[test]
fn a_site_that_fails_gives_a_reason() {
    let rig = rig(Some(&closed_origin()), |_| Reply::ok(""));
    let transfers = rig.services.transfers();
    let option = ArchiveOption {
        resolution: "org".to_owned(),
        name: String::new(),
        size: String::new(),
        cost: String::new(),
        is_hath: true,
    };
    assert!(
        rig.runtime
            .block_on(transfers.torrents(42, "t".to_owned()))
            .is_err()
    );
    assert!(
        rig.runtime
            .block_on(transfers.archives(42, "t".to_owned()))
            .is_err()
    );
    assert!(
        rig.runtime
            .block_on(transfers.request_archive(42, "t".to_owned(), option))
            .is_err()
    );
}

#[test]
fn the_japanese_title_follows_the_setting() {
    let rig = rig(None, |_| Reply::ok(""));
    let transfers = rig.services.transfers();
    assert!(!transfers.prefers_japanese_title());
    rig.services
        .settings
        .change(|preferences| {
            preferences.set("show_jpn_title".to_owned(), Value::Boolean(true));
        })
        .unwrap();
    assert!(transfers.prefers_japanese_title());
}
