use std::sync::Arc;

use ehviewer_domain::contracts::{GalleryRating, GalleryVersionSummary};
use ehviewer_domain::download::DownloadState;

use super::tests::{context, fetched, loaded, model, pumped};
use super::{Body, Content, Detail, Dialog, Notice, open_reader};
use crate::env::Details as _;
use crate::env::{DefaultLabel, Download, DownloadEvent, Failure};
use crate::gallery_actions::{Notice as ActionsNotice, Sheet};
use crate::navigator::Model as _;
use crate::navigator::{Command, Target};
use crate::testing::{DownloadCall, Host, detail_page, download_item, gallery, previews};
use ehviewer_domain::gallery_rules::CATEGORY_PRIVATE;

fn content(model: &super::GalleryDetailModel) -> Content {
    match model.view().body {
        Body::Content(content) => *content,
        other => panic!("no content: {other:?}"),
    }
}

fn list(mode: i32, category: i32, keyword: Option<&str>) -> Command {
    Command::Navigate {
        destination: super::list(mode, category, keyword.map(str::to_owned)),
        single_top: false,
    }
}

#[tokio::test(start_paused = true)]
async fn read_opens_the_reader_where_reading_stopped_once_the_page_loaded() {
    let host = Host::new();
    let _answer = host.details.fetches.expect();
    let mut waiting = model(&host).listed(gallery(5));
    waiting.read();
    assert_eq!(waiting.pump(), [] as [_; 0]);

    let mut model = loaded(&host).await;
    host.details.store_read(5, 7);
    pumped(&mut model).await;
    assert_eq!(content(&model).read_page, 7);
    model.read();
    assert_eq!(model.pump(), [open_reader(&gallery(5), 7)]);
}

#[tokio::test(start_paused = true)]
async fn a_downloaded_gallery_reads_before_its_page_loads() {
    let host = Host::new();
    let _answer = host.details.fetches.expect();
    *host.details.download.lock().unwrap() = Some(Download {
        state: DownloadState::Finished,
        dirname: None,
        pages: 10,
    });
    let mut model = model(&host).listed(gallery(5));
    assert_eq!(content(&model).download, Some(DownloadState::Finished));
    model.read();
    assert_eq!(model.pump().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn an_event_of_the_download_manager_redraws_the_download_button() {
    let host = Host::new();
    let answer = host.details.fetches.expect();
    let context = context(&host);
    let mut model = super::GalleryDetailModel::new(&context, 5, "token5", None);
    answer.send(Ok(fetched())).unwrap();
    pumped(&mut model).await;
    assert_eq!(content(&model).download, None);
    let before = context.changes.revision();

    *host.details.download.lock().unwrap() = Some(Download {
        state: DownloadState::Finished,
        dirname: None,
        pages: 10,
    });
    host.downloads.emit(&DownloadEvent::Finished(
        download_item(5, DownloadState::Finished, None).into(),
    ));
    pumped(&mut model).await;
    assert!(context.changes.revision() > before);
    assert_eq!(content(&model).download, Some(DownloadState::Finished));
}

#[tokio::test(start_paused = true)]
async fn only_a_change_of_the_gallerys_own_download_redraws_the_screen() {
    let host = Host::new();
    let answer = host.details.fetches.expect();
    let context = context(&host);
    let mut model = super::GalleryDetailModel::new(&context, 5, "token5", None);
    answer.send(Ok(fetched())).unwrap();
    pumped(&mut model).await;
    let revision = || context.changes.revision();
    let running = download_item(5, DownloadState::Downloading, None);

    let before = revision();
    host.downloads
        .emit(&DownloadEvent::Started(running.clone().into()));
    pumped(&mut model).await;
    assert!(revision() > before);

    let before = revision();
    let mut counted = running.clone();
    counted.finished = 3;
    for event in [
        DownloadEvent::Progress(counted.clone().into()),
        DownloadEvent::Changed(counted.into()),
        DownloadEvent::Changed(download_item(6, DownloadState::Finished, None).into()),
        DownloadEvent::Removed(download_item(6, DownloadState::Finished, None).into()),
        DownloadEvent::Fatal(ehviewer_spider::Fatal::IpBanned("banned".to_owned())),
    ] {
        host.downloads.emit(&event);
        pumped(&mut model).await;
    }
    assert_eq!(revision(), before);

    host.downloads.emit(&DownloadEvent::Cancelled(
        download_item(5, DownloadState::None, None).into(),
    ));
    pumped(&mut model).await;
    assert!(revision() > before);

    let before = revision();
    host.downloads.emit(&DownloadEvent::Removed(running.into()));
    pumped(&mut model).await;
    assert!(revision() > before);
}

#[tokio::test(start_paused = true)]
async fn download_asks_the_label_of_the_loaded_gallery_and_reports_a_failure() {
    let host = Host::new();
    host.downloads.set_labels(&["a"]);
    let _answer = host.details.fetches.expect();
    let mut waiting = model(&host).listed(gallery(5));
    waiting.download();
    pumped(&mut waiting).await;
    assert_eq!(host.downloads.calls(), [] as [_; 0]);

    let mut model = loaded(&host).await;
    model.download();
    assert_eq!(
        model.view().actions.sheet,
        Some(Sheet::DownloadLabel {
            labels: vec!["a".to_owned()]
        })
    );
    model.actions.pick_download_label(1, false);
    pumped(&mut model).await;
    assert_eq!(model.view().actions.notice, Some(ActionsNotice::Added));

    *host.downloads.failure.lock().unwrap() = Some(Failure::new("full"));
    model.actions.dismiss_notice();
    model.download();
    model.actions.pick_download_label(0, false);
    pumped(&mut model).await;
    assert_eq!(
        model.view().actions.notice,
        Some(ActionsNotice::Failed(Failure::new("full")))
    );
    assert_eq!(
        host.downloads.calls(),
        [
            DownloadCall::Start(5, Some("a".to_owned())),
            DownloadCall::Default(DefaultLabel::Ask),
            DownloadCall::Start(5, None),
            DownloadCall::Default(DefaultLabel::Ask)
        ]
    );

    *host.details.download.lock().unwrap() = Some(Download {
        state: DownloadState::Waiting,
        dirname: None,
        pages: 10,
    });
    model.download();
    assert!(matches!(
        model.view().actions.sheet,
        Some(Sheet::ConfirmRemove { .. })
    ));
}

#[tokio::test(start_paused = true)]
async fn a_downloaded_gallery_with_new_pages_updates_the_download() {
    let host = Host::new();
    let mut screen = loaded(&host).await;
    assert!(!screen.download_outdated());
    *host.details.download.lock().unwrap() = Some(Download {
        state: DownloadState::Finished,
        dirname: Some("5-title".to_owned()),
        pages: 6,
    });
    assert!(screen.download_outdated());
    screen.download();
    pumped(&mut screen).await;
    assert_eq!(screen.view().dialog, None);
    assert_eq!(host.downloads.calls(), [DownloadCall::Start(5, None)]);
    assert_eq!(screen.view().actions.notice, Some(ActionsNotice::Added));

    for state in [
        DownloadState::Invalid,
        DownloadState::Waiting,
        DownloadState::Downloading,
    ] {
        *host.details.download.lock().unwrap() = Some(Download {
            state,
            dirname: None,
            pages: 6,
        });
        assert!(!screen.download_outdated(), "{state:?}");
    }
    *host.details.download.lock().unwrap() = Some(Download {
        state: DownloadState::Finished,
        dirname: None,
        pages: 6,
    });
    *host.details.download.lock().unwrap() = None;
    assert!(!screen.download_outdated());
    *host.details.download.lock().unwrap() = Some(Download {
        state: DownloadState::Finished,
        dirname: None,
        pages: 12,
    });
    assert!(screen.download_outdated());
    *host.details.download.lock().unwrap() = Some(Download {
        state: DownloadState::Finished,
        dirname: None,
        pages: 10,
    });
    assert!(!screen.download_outdated());
    let pending_host = Host::new();
    let _answer = pending_host.details.fetches.expect();
    let pending = super::tests::model(&pending_host);
    *pending_host.details.download.lock().unwrap() = Some(Download {
        state: DownloadState::Finished,
        dirname: None,
        pages: 1,
    });
    assert!(!pending.download_outdated());
}

#[tokio::test(start_paused = true)]
async fn the_previews_fill_the_thumbnail_columns_and_at_least_one() {
    let host = Host::new();
    let model = loaded(&host).await;
    assert_eq!(model.preview_columns(), 3);
    host.lists.display.lock().unwrap().thumb_columns = 5;
    assert_eq!(model.preview_columns(), 5);
    host.lists.display.lock().unwrap().thumb_columns = 0;
    assert_eq!(model.preview_columns(), 1);
}

#[tokio::test(start_paused = true)]
async fn the_vote_status_shows_as_its_setting_says() {
    let host = Host::new();
    let model = loaded(&host).await;
    assert!(!model.shows_vote_status());
    host.lists.display.lock().unwrap().vote_status = true;
    assert!(model.shows_vote_status());
}

#[tokio::test(start_paused = true)]
async fn the_chips_list_the_category_and_the_uploader() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    model.category();
    model.uploader();
    model.tag_tapped("female:glasses");
    assert_eq!(
        model.pump(),
        [
            list(0, 2, None),
            list(1, -1, Some("uploader")),
            list(2, -1, Some("female:glasses")),
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn private_and_disowned_galleries_list_nothing() {
    let host = Host::new();
    let answer = host.details.fetches.expect();
    let mut model = model(&host);
    model.category();
    model.uploader();
    let mut page = fetched();
    let detail = &mut Arc::make_mut(&mut page.page).detail;
    detail.gallery_info.category = CATEGORY_PRIVATE;
    detail.gallery_info.uploader = Some("(Disowned)".to_owned());
    answer.send(Ok(page)).unwrap();
    pumped(&mut model).await;
    model.category();
    model.uploader();
    model.block_uploader();
    assert_eq!(model.pump(), [] as [_; 0]);
    assert_eq!(model.view().dialog, None);
}

#[tokio::test(start_paused = true)]
async fn the_uploader_is_filtered_once_confirmed() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    model.block_uploader();
    assert_eq!(
        model.view().dialog,
        Some(Dialog::FilterUploader {
            uploader: "uploader".to_owned()
        })
    );
    model.dismiss_dialog();
    assert!(host.details.filters.lock().unwrap().is_empty());

    model.block_uploader();
    model.confirm();
    assert_eq!(*host.details.filters.lock().unwrap(), ["uploader"]);
    assert_eq!(model.view().notice, Some(Notice::FilterAdded));

    *host.details.filter_failure.lock().unwrap() = Some(Failure::new("disk"));
    model.block_uploader();
    model.confirm();
    assert_eq!(host.details.filters.lock().unwrap().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn the_information_sheet_needs_the_page() {
    let host = Host::new();
    let _answer = host.details.fetches.expect();
    let mut waiting = model(&host).listed(gallery(5));
    waiting.info();
    assert_eq!(waiting.view().dialog, None);
    let mut model = loaded(&host).await;
    model.info();
    assert_eq!(model.view().dialog, Some(Dialog::Info));
    model.confirm();
    assert_eq!(model.view().dialog, Some(Dialog::Info));
}

#[tokio::test(start_paused = true)]
async fn rating_asks_a_guest_to_sign_in_and_sends_the_rating_of_anyone_else() {
    let host = Host::new();
    let answer = host.details.fetches.expect();
    let mut model = model(&host);
    model.rate();
    assert_eq!(model.view().dialog, None);
    let mut guest = fetched();
    Arc::make_mut(&mut guest.page).detail.api_uid = -1;
    answer.send(Ok(guest)).unwrap();
    pumped(&mut model).await;
    model.rate();
    assert_eq!(model.view().notice, Some(Notice::SignInFirst));

    let host = Host::new();
    let mut model = loaded(&host).await;
    model.rating_chosen(3.0);
    model.rate();
    assert_eq!(model.view().dialog, Some(Dialog::Rating { initial: 4.5 }));
    host.details
        .rates
        .expect()
        .send(Ok(GalleryRating {
            rating: 4.0,
            rating_count: 11,
        }))
        .unwrap();
    model.rating_chosen(0.0);
    pumped(&mut model).await;
    assert_eq!(model.view().notice, Some(Notice::Rated));
    let Detail::Loaded(loaded) = content(&model).detail else {
        panic!("loaded")
    };
    assert_eq!((loaded.rating.value, loaded.rating.count), (4.0, 11));
    assert_eq!(loaded.rating.bucket, Some(8));
    assert_eq!(host.details.cached(5).unwrap().detail.rating_count, 11);

    host.details
        .rates
        .expect()
        .send(Err(Failure::new("no")))
        .unwrap();
    model.rate();
    model.rating_chosen(5.0);
    pumped(&mut model).await;
    assert_eq!(model.view().notice, Some(Notice::RateFailed));
}

#[tokio::test(start_paused = true)]
async fn a_newer_version_opens_its_own_screen() {
    let host = Host::new();
    let answer = host.details.fetches.expect();
    let mut model = model(&host);
    model.newer_version(0);
    let mut page = detail_page(5, previews(0, 4), 10);
    page.detail.newer_versions = vec![GalleryVersionSummary {
        gallery_id: 9,
        token: "t9".to_owned(),
        title: "v2".to_owned(),
        posted: "2026".to_owned(),
    }];
    answer
        .send(Ok(super::Fetched {
            page: Arc::new(page),
            notice: None,
        }))
        .unwrap();
    pumped(&mut model).await;
    model.newer_version(3);
    model.newer_version(0);
    assert_eq!(
        model.pump(),
        [Command::Navigate {
            destination: Target::GalleryDetail {
                gid: 9,
                token: "t9".to_owned(),
                page: 0
            },
            single_top: false
        }]
    );
}

#[tokio::test(start_paused = true)]
async fn a_rating_answered_after_new_comments_keeps_them() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    let answer = host.details.rates.expect();
    model.rate();
    model.rating_chosen(4.0);
    let mut newer = (*fetched().page).clone();
    newer.comments.comments = vec![crate::testing::comment(9, "z")];
    host.details.cache(Arc::new(newer));
    answer
        .send(Ok(GalleryRating {
            rating: 4.0,
            rating_count: 11,
        }))
        .unwrap();
    pumped(&mut model).await;
    let cached = host.details.cached(5).unwrap();
    assert_eq!(cached.detail.rating_count, 11);
    assert_eq!(cached.comments.comments.len(), 1);
}
