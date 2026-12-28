//! Downloads of newer versions: the pages an earlier download holds are copied,
//! and a removed download lets the readers of its gallery go on.

use std::sync::Arc;

use ehviewer_domain::download::DownloadState;
use ehviewer_preferences::preferences::Value;
use ehviewer_spider::event::PageState;
use ehviewer_spider::{Event as Spider, Gallery, Mode};
use ehviewer_testing::site::{GID, OTHER, Site, image_bytes, preview_html, ptoken};
use ehviewer_testing::{Reply, until};

use crate::rig::{Rig, ended, gallery};

/// The newer gallery: a new first page, then the first two pages of the
/// earlier one, so their numbers move.
fn updated() -> Site {
    let mut site = Site::new(3);
    let previews = Arc::clone(&site.previews);
    site.previews = Arc::new(move |preview, request| {
        if !request.path().starts_with(&format!("/g/{OTHER}/")) {
            return previews(preview, request);
        }
        let mut html = preview_html(3, 4, preview, OTHER);
        for (from, to) in [(0, 9), (1, 0), (2, 1)] {
            html = html.replace(&ptoken(from), &ptoken(to));
        }
        Reply::ok(html)
    });
    site.image = Arc::new(|index, request| {
        if request.path().starts_with(&format!("/img/{OTHER}/")) {
            Reply::ok(format!("new-{index}"))
        } else {
            Reply::ok(image_bytes(index))
        }
    });
    site
}

#[tokio::test]
async fn an_update_takes_the_pages_of_the_archived_download_under_their_new_numbers() {
    let rig = Rig::with(&updated(), &[("save_as_cbz", Value::Boolean(true))]).await;
    rig.library.set_earlier_versions(
        Arc::new(|gallery_id| {
            if gallery_id == OTHER {
                vec![GID]
            } else {
                Vec::new()
            }
        }),
        rig.info_cache.clone(),
    );
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 3), None)
        .await
        .expect("start");
    ended(&mut events, GID).await;
    rig.idle().await;
    // Only the archive is left of the earlier download.
    assert!(!rig.dir(GID).join(".ehviewer").exists());
    assert!(!rig.dir(GID).join("00000001.jpg").exists());
    let archive = std::fs::read(rig.dir(GID).join("42.cbz")).expect("archive");

    rig.manager
        .start_download(&gallery(OTHER, 3), None)
        .await
        .expect("start");
    let item = ended(&mut events, OTHER).await;
    assert_eq!(item.state, DownloadState::Finished);
    assert_eq!((item.finished, item.downloaded, item.total), (3, 3, 3));
    rig.idle().await;

    assert_eq!(rig.server.under("/img/43/").len(), 1);
    let file = std::fs::File::open(rig.dir(OTHER).join("43.cbz")).expect("new archive");
    let mut zip = zip::ZipArchive::new(file).expect("zip");
    let mut pages = Vec::new();
    for name in ["00000001.jpg", "00000002.jpg", "00000003.jpg"] {
        let mut data = Vec::new();
        std::io::Read::read_to_end(&mut zip.by_name(name).expect("page"), &mut data).expect("read");
        pages.push(data);
    }
    assert_eq!(pages, [b"new-0".to_vec(), image_bytes(0), image_bytes(1)]);
    assert!(zip.by_name("ComicInfo.xml").is_ok());
    // The earlier download is only read.
    assert_eq!(
        std::fs::read(rig.dir(GID).join("42.cbz")).expect("archive"),
        archive
    );
}

#[tokio::test]
async fn a_reader_goes_on_when_the_download_of_its_gallery_is_removed() {
    let rig = Rig::new(&Site::new(2)).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("start");
    ended(&mut events, GID).await;
    rig.idle().await;
    let reading = rig
        .registry
        .obtain(
            Gallery {
                summary: gallery(GID, 2),
                tag_groups: None,
            },
            Mode::Read,
        )
        .expect("read");
    reading.await_ready().await.expect("pages");
    let mut pages = reading.subscribe();
    reading.request(0, false, false).expect("request");
    until(&mut pages, |event| {
        matches!(event, Spider::PageReady { index: 0 }).then_some(())
    })
    .await;

    rig.manager
        .delete_download(GID, true)
        .await
        .expect("delete");
    assert!(!rig.dir(GID).exists());
    assert_eq!(reading.page_state(0), PageState::None);
    reading.request(0, false, false).expect("request");
    until(&mut pages, |event| {
        matches!(event, Spider::PageReady { index: 0 }).then_some(())
    })
    .await;
    assert_eq!(reading.page_image(0).expect("page").data, image_bytes(0));
    assert!(!rig.dir(GID).exists());
}
