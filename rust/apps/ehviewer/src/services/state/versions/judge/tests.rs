use std::collections::BTreeMap;
use std::fs;

use ehviewer_domain::gallery_versions::{Depth, Reuse, VersionKey};
use ehviewer_domain::spider_info::SpiderInfo;
use ehviewer_storage::downloads::DownloadInfo;
use ehviewer_testing::site::{preview_html, ptoken};
use tokio::runtime::Runtime;

use crate::services::testing::{Reply, Server, desktop, download, start_listing};
use crate::services::{Host, Services};

/// Services with a download of gallery 1 that holds its first page, and a site
/// whose gallery 2 has the same three pages.
fn rig() -> (Runtime, Server, tempfile::TempDir, Services) {
    let site = Runtime::new().unwrap();
    let server = site.block_on(Server::start(|request| {
        if request.path().starts_with("/g/2/") {
            Reply::ok(preview_html(3, 4, 0, 2))
        } else {
            Reply::status(404, "")
        }
    }));
    let root = tempfile::tempdir().unwrap();
    let earlier = DownloadInfo {
        dirname: Some("1-gallery".to_owned()),
        ..download(1, 3)
    };
    let services = start_listing(root.path(), &server.origin(), &[earlier]);
    let directory = desktop(root.path(), &server.origin())
        .environment()
        .downloads
        .join("1-gallery");
    let info = SpiderInfo {
        gid: 1,
        token: download(1, 3).gallery.token,
        pages: 3,
        p_token_map: BTreeMap::from([(0, ptoken(0))]),
        preview_per_page: -1,
    };
    fs::write(directory.join(".ehviewer"), info.to_cbor()).unwrap();
    services.versions.follow(1, 2);
    (site, server, root, services)
}

fn newer() -> VersionKey {
    VersionKey {
        gallery_id: 2,
        token: "abcdef1234".to_owned(),
    }
}

#[test]
fn two_judgements_of_one_gallery_at_once_send_each_request_once() {
    let (_site, server, _root, services) = rig();
    let (judgements, newer, known) = (&services.judgements, newer(), BTreeMap::new());
    let (first, second) = services.handle().block_on(async {
        tokio::join!(
            judgements.judge(&newer, None, &known, Depth::Exact),
            judgements.judge(&newer, None, &known, Depth::Exact),
        )
    });
    let expected = Reuse::Incremental {
        shared: 1,
        pages: 3,
        exact: true,
    };
    assert_eq!(first.unwrap(), expected);
    assert_eq!(second.unwrap(), expected);
    assert_eq!(server.under("/g/2/").len(), 1);
}

#[test]
fn the_listed_earlier_versions_of_a_gallery_are_known() {
    let (_site, _server, _root, services) = rig();
    services.versions.follow(9, 2);
    assert_eq!(services.judgements.earlier_downloads(2), [1]);
    assert_eq!(services.judgements.earlier_downloads(1), [] as [i64; 0]);
}
