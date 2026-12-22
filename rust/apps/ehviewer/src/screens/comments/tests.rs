use std::sync::Arc;

use ehviewer_domain::contracts::GalleryDetailPage;
use ehviewer_net::gallery::detail;
use ehviewer_screens::env::Env;
use tokio::runtime::Runtime;

use crate::services::testing::{Reply, Server, closed_origin, routes};
use crate::services::{Desktop, Services};

const DETAIL: &str =
    include_str!("../../../../../crates/ehviewer-net/test_data/gallery_detail.html");
const VOTE: &str =
    include_str!("../../../../../crates/ehviewer-net/test_data/gallery_comment_vote.json");

struct Rig {
    runtime: Runtime,
    services: Arc<Services>,
    server: Server,
    _root: tempfile::TempDir,
}

fn rig(origin: Option<&str>) -> Rig {
    let runtime = Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(|request| {
        let target = request.target.as_str();
        if target.starts_with("/api.php") {
            Reply::ok(VOTE)
        } else {
            Reply::ok(DETAIL)
        }
    }));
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

fn page() -> GalleryDetailPage {
    detail::parse(DETAIL).expect("detail")
}

#[test]
fn every_comment_loads_from_the_site() {
    let rig = rig(None);
    let info = page().detail.gallery_info;
    let comments = rig
        .runtime
        .block_on(
            rig.services
                .comments()
                .load_all(info.gallery_id, info.token),
        )
        .unwrap();
    assert_ne!(comments.comments, [] as [_; 0]);
    assert!(
        rig.server
            .targets()
            .iter()
            .any(|target| target.contains("hc=1"))
    );
}

#[test]
fn a_posted_comment_returns_the_comments_the_site_shows() {
    let rig = rig(None);
    let info = page().detail.gallery_info;
    let comments = rig
        .runtime
        .block_on(rig.services.comments().post(
            info.gallery_id,
            info.token,
            "hello".to_owned(),
            Some(3),
        ))
        .unwrap();
    assert_ne!(comments.comments, [] as [_; 0]);
}

#[test]
fn a_vote_returns_the_sites_answer() {
    let rig = rig(None);
    let vote = rig
        .runtime
        .block_on(
            rig.services
                .comments()
                .vote(Arc::new(page()), 1_234_567_890_123, true),
        )
        .unwrap();
    assert_eq!((vote.id, vote.vote), (1_234_567_890_123, 1));
}

#[test]
fn a_commenter_is_filtered_by_name() {
    let rig = rig(None);
    rig.services.comments().filter_commenter("someone").unwrap();
    let filters = rig.services.data.filters().unwrap();
    assert!(filters.iter().any(|filter| filter.text == "someone"));
}

#[test]
fn a_site_that_fails_gives_a_reason() {
    let rig = rig(Some(&closed_origin()));
    let comments = rig.services.comments();
    let info = page().detail.gallery_info;
    assert!(
        rig.runtime
            .block_on(comments.load_all(info.gallery_id, info.token.clone()))
            .is_err()
    );
    assert!(
        rig.runtime
            .block_on(comments.post(info.gallery_id, info.token, "x".to_owned(), None))
            .is_err()
    );
    assert!(
        rig.runtime
            .block_on(comments.vote(Arc::new(page()), 1, false))
            .is_err()
    );
}
