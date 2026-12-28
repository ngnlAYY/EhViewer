//! The newer versions the page shows, the card that offers an update and its
//! dialog.

use std::sync::Arc;

use ehviewer_domain::contracts::{GalleryDetailPage, GalleryPreview, GalleryVersionSummary};
use ehviewer_domain::download::DownloadState;
use ehviewer_domain::gallery_versions::{Depth, Reuse};

use super::tests::{model, pumped};
use super::{Body, Detail, GalleryDetailModel, Loaded, UpdateKind};
use crate::env::{Details as _, Download, DownloadEvent};
use crate::gallery_update::State;
use crate::navigator::{Command, Model as _, Target};
use crate::testing::{
    Asked, DownloadCall, Host, VersionCall, detail_page, download_item, gallery, settle,
};

const REUSE: Reuse = Reuse::Incremental {
    shared: 1,
    pages: 10,
    exact: false,
};

fn listed_version(gallery_id: i64) -> GalleryVersionSummary {
    GalleryVersionSummary {
        gallery_id,
        token: format!("token{gallery_id}"),
        title: "newer".to_owned(),
        posted: String::new(),
    }
}

fn page(newer: Vec<GalleryVersionSummary>) -> Arc<GalleryDetailPage> {
    let previews = vec![
        GalleryPreview::v1("https://t/0.jpg", 0, "0123456789"),
        GalleryPreview::v1("https://t/1.jpg", 1, ""),
        GalleryPreview::v1("https://t/2.jpg", 2, "abcdef0123"),
    ];
    let mut page = detail_page(5, previews, 10);
    page.detail.newer_versions = newer;
    Arc::new(page)
}

/// A host whose downloads are `downloaded`, all finished.
fn host(downloaded: &[i64], newer: Vec<GalleryVersionSummary>) -> Arc<Host> {
    let host = Host::new();
    host.details.cache(page(newer));
    *host.details.download.lock().unwrap() = Some(Download {
        state: DownloadState::Finished,
        dirname: None,
        pages: 10,
    });
    *host.details.downloaded.lock().unwrap() = Some(downloaded.iter().copied().collect());
    host
}

fn loaded(model: &GalleryDetailModel) -> Loaded {
    let Body::Content(content) = model.view().body else {
        panic!("no content");
    };
    let Detail::Loaded(loaded) = content.detail else {
        panic!("no page");
    };
    *loaded
}

fn versions(model: &GalleryDetailModel) -> Vec<(i64, String)> {
    loaded(model)
        .newer_versions
        .into_iter()
        .map(|version| (version.gallery_id, version.title))
        .collect()
}

fn card(model: &GalleryDetailModel) -> Option<(UpdateKind, Option<Reuse>, bool)> {
    loaded(model)
        .update
        .map(|card| (card.kind, card.reuse, card.checking))
}

#[tokio::test(start_paused = true)]
async fn the_newest_known_version_joins_a_page_that_lags_behind() {
    let host = host(&[], vec![listed_version(7)]);
    host.versions.newest.lock().unwrap().insert(5, 7);
    let mut model = model(&host);
    pumped(&mut model).await;
    assert_eq!(versions(&model), [(7, "newer".to_owned())]);

    // Learned on a screen above.
    host.versions.newest.lock().unwrap().insert(5, 9);
    model.on_resume();
    assert_eq!(
        versions(&model),
        [(7, "newer".to_owned()), (9, String::new())]
    );
    model.newer_version(1);
    assert_eq!(
        host.versions.calls().last(),
        Some(&VersionCall::Follow(5, 9))
    );
    assert!(matches!(
        model.pump().as_slice(),
        [Command::Navigate {
            destination: Target::GalleryDetail { gid: 9, token, .. },
            ..
        }] if token == "token9"
    ));
}

#[tokio::test(start_paused = true)]
async fn a_downloaded_gallery_offers_the_newest_version() {
    let host = host(&[5], vec![listed_version(6), listed_version(7)]);
    let answer = host.versions.expect_judgement();
    let mut model = model(&host);
    pumped(&mut model).await;
    assert_eq!(card(&model), Some((UpdateKind::Downloaded, None, true)));
    assert_eq!(
        host.versions.asked(),
        [Asked {
            newer: 7,
            pages: None,
            known: Vec::new(),
            depth: Depth::Quick,
        }]
    );
    answer.send(Ok(REUSE)).unwrap();
    pumped(&mut model).await;
    assert_eq!(
        card(&model),
        Some((UpdateKind::Downloaded, Some(REUSE), false))
    );
    // Back from another screen, the verdict stands and is not asked again.
    model.on_resume();
    assert_eq!(
        card(&model),
        Some((UpdateKind::Downloaded, Some(REUSE), false))
    );
    assert_eq!(host.versions.asked().len(), 1);

    // The newest version enters the downloads: the line is back.
    host.details
        .downloaded
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .insert(7);
    host.downloads
        .emit(&DownloadEvent::Started(Arc::new(download_item(
            7,
            DownloadState::Waiting,
            None,
        ))));
    pumped(&mut model).await;
    assert_eq!(card(&model), None);
    assert_eq!(versions(&model).len(), 2);
}

#[tokio::test(start_paused = true)]
async fn an_earlier_download_offers_this_version_with_the_pages_own_tokens() {
    let host = host(&[4], Vec::new());
    host.versions.earlier.lock().unwrap().insert(5, vec![4, 3]);
    let mut model = model(&host);
    pumped(&mut model).await;
    assert_eq!(card(&model), Some((UpdateKind::Earlier, None, true)));
    assert_eq!(
        host.versions.asked(),
        [Asked {
            newer: 5,
            pages: Some(10),
            known: vec![0, 2],
            depth: Depth::Quick,
        }]
    );

    let summary = host.versions.expect_summary();
    let exact = host.versions.expect_judgement();
    model.open_update();
    summary.send(Ok(gallery(5))).unwrap();
    exact.send(Ok(REUSE)).unwrap();
    pumped(&mut model).await;
    assert_eq!(host.versions.asked()[1].known, [0, 2]);
    assert_eq!(host.versions.asked()[1].depth, Depth::Exact);
    assert_eq!(
        model.view().update.map(|view| view.state),
        Some(State::Offered(Ok(REUSE)))
    );
    // The card takes the dialog's verdict.
    assert_eq!(
        card(&model),
        Some((UpdateKind::Earlier, Some(REUSE), false))
    );

    host.versions.earlier.lock().unwrap().clear();
    host.details
        .downloaded
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .clear();
    host.downloads
        .emit(&DownloadEvent::Removed(Arc::new(download_item(
            4,
            DownloadState::Finished,
            None,
        ))));
    pumped(&mut model).await;
    settle().await;
    assert_eq!(card(&model), None);
    assert_eq!(model.view().update, None);
}

#[tokio::test(start_paused = true)]
async fn a_running_earlier_download_is_judged_once_it_has_stopped() {
    let host = host(&[4], Vec::new());
    host.versions.earlier.lock().unwrap().insert(5, vec![4]);
    host.details
        .download
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .state = DownloadState::Downloading;
    let mut model = model(&host);
    pumped(&mut model).await;
    assert_eq!(card(&model), Some((UpdateKind::Earlier, None, false)));
    assert_eq!(host.versions.asked(), []);
    host.details
        .download
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .state = DownloadState::Finished;
    host.downloads
        .emit(&DownloadEvent::Finished(Arc::new(download_item(
            4,
            DownloadState::Finished,
            None,
        ))));
    pumped(&mut model).await;
    assert_eq!(host.versions.asked().len(), 1);
    drop(model);
    settle().await;
    assert_eq!(*host.versions.ended.lock().unwrap(), [5]);
}

#[tokio::test(start_paused = true)]
async fn a_gallery_without_an_earlier_download_has_no_card() {
    let host = host(&[], vec![listed_version(6)]);
    let mut model = model(&host);
    pumped(&mut model).await;
    model.open_update();
    assert_eq!(card(&model), None);
    assert_eq!(model.view().update, None);
}

fn changed(gallery_id: i64, state: DownloadState) -> DownloadEvent {
    DownloadEvent::Changed(Arc::new(download_item(gallery_id, state, None)))
}

fn set_state(host: &Host, state: DownloadState) {
    host.details
        .download
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .state = state;
}

#[tokio::test(start_paused = true)]
async fn an_earlier_download_that_runs_again_loses_its_verdict() {
    let host = host(&[4], Vec::new());
    host.versions.earlier.lock().unwrap().insert(5, vec![4]);
    let answer = host.versions.expect_judgement();
    let mut model = model(&host);
    pumped(&mut model).await;
    answer.send(Ok(REUSE)).unwrap();
    pumped(&mut model).await;

    set_state(&host, DownloadState::Downloading);
    // Another gallery's download moves nothing.
    host.downloads
        .emit(&changed(99, DownloadState::Downloading));
    pumped(&mut model).await;
    assert_eq!(
        card(&model),
        Some((UpdateKind::Earlier, Some(REUSE), false))
    );
    host.downloads.emit(&changed(4, DownloadState::Downloading));
    pumped(&mut model).await;
    assert_eq!(card(&model), Some((UpdateKind::Earlier, None, false)));
}

#[tokio::test(start_paused = true)]
async fn a_change_of_the_newest_versions_download_moves_the_card() {
    let host = host(&[5], vec![listed_version(7)]);
    let mut model = model(&host);
    pumped(&mut model).await;
    assert!(card(&model).is_some());
    host.details
        .downloaded
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .insert(7);
    host.downloads.emit(&changed(7, DownloadState::Finished));
    pumped(&mut model).await;
    assert_eq!(card(&model), None);
}

#[tokio::test(start_paused = true)]
async fn the_dialog_for_a_newer_gallery_takes_no_tokens_of_the_shown_one() {
    let host = host(&[5], vec![listed_version(7)]);
    let mut model = model(&host);
    pumped(&mut model).await;
    let summary = host.versions.expect_summary();
    let exact = host.versions.expect_judgement();
    model.open_update();
    summary.send(Ok(gallery(7))).unwrap();
    exact.send(Ok(REUSE)).unwrap();
    pumped(&mut model).await;
    let asked = host.versions.asked();
    let asked = asked.last().unwrap();
    assert_eq!((asked.newer, asked.depth), (7, Depth::Exact));
    assert_eq!(asked.known, [] as [i32; 0]);

    model.gallery_update().unwrap().confirm();
    pumped(&mut model).await;
    assert_eq!(model.view().update, None);
    assert!(host.versions.calls().contains(&VersionCall::Follow(5, 7)));
    assert!(
        host.downloads
            .calls()
            .iter()
            .any(|call| matches!(call, DownloadCall::Start(7, _)))
    );
}

#[tokio::test(start_paused = true)]
async fn a_page_that_has_not_arrived_offers_no_update() {
    let host = Host::new();
    let _answer = host.details.fetches.expect();
    let mut model = model(&host);
    model.open_update();
    assert_eq!(model.view().update, None);
    assert_eq!(host.versions.asked(), []);
}
