use ehviewer_domain::contracts::ArchiveFunds;
use ehviewer_effects::port::Error as PortError;
use ehviewer_effects::request::Request as Platform;

use super::tests::{fetched, loaded, model, pumped};
use super::{ArchiveLabel, ArchiveRow, CostLabel, Dialog, GalleryDetailModel, Notice};
use crate::env::{Failure, Torrents};
use crate::navigator::{Answer, Command, Model as _};
use crate::testing::{Host, archive, archives, settle, torrent};

const MAGNET: &str = "magnet:?xt=urn:btih:abc123&dn=Name%20One&tr=https%3A%2F%2Fehtracker.org%2F5%2F7xkey%2Fannounce";

fn torrents() -> Torrents {
    Torrents {
        torrents: vec![torrent("Name One", "abc123"), torrent("Name Two", "def456")],
        key: Some("7xkey".to_owned()),
    }
}

fn platform(commands: &[Command]) -> Vec<(Platform, u64)> {
    commands
        .iter()
        .filter_map(|command| match command {
            Command::Platform { request, tag } => Some((request.clone(), *tag)),
            _ => None,
        })
        .collect()
}

#[tokio::test(start_paused = true)]
async fn the_torrent_list_shows_once_and_a_pick_opens_its_magnet_link() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    let answer = host.transfers.torrents.expect();
    model.torrents_tapped();
    assert!(model.view().busy);
    answer.send(Ok(torrents())).unwrap();
    pumped(&mut model).await;
    assert!(!model.view().busy);
    assert!(matches!(
        model.view().dialog,
        Some(Dialog::Torrents { ref torrents }) if torrents.len() == 2
    ));

    model.dismiss_dialog();
    model.torrents_tapped();
    assert!(matches!(model.view().dialog, Some(Dialog::Torrents { .. })));
    assert_eq!(*host.transfers.reads.lock().unwrap(), 1);

    model.torrent_chosen(7);
    assert!(matches!(model.view().dialog, Some(Dialog::Torrents { .. })));
    model.torrent_chosen(0);
    assert_eq!(model.view().dialog, None);
    let opened = platform(&model.pump());
    assert_eq!(
        opened,
        [(
            Platform::OpenWith {
                url: MAGNET.to_owned(),
                mime: None
            },
            opened[0].1
        )]
    );
    model.answered(opened[0].1, Answer::Done);
    assert_eq!(model.pump(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn a_magnet_link_nobody_takes_is_copied() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    let answer = host.transfers.torrents.expect();
    model.torrents_tapped();
    answer.send(Ok(torrents())).unwrap();
    pumped(&mut model).await;
    model.torrent_chosen(0);
    let tag = platform(&model.pump())[0].1;
    model.answered(tag, Answer::Failed(PortError::NoHandler));
    model.answered(tag, Answer::Failed(PortError::NoHandler));
    model.answered(tag + 100, Answer::Done);
    assert_eq!(
        platform(&model.pump())
            .into_iter()
            .map(|(request, _)| request)
            .collect::<Vec<_>>(),
        [Platform::CopyText {
            text: MAGNET.to_owned(),
            sensitive: false
        }]
    );
}

#[tokio::test(start_paused = true)]
async fn the_torrent_button_says_why_nothing_shows() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    model.torrent_chosen(0);
    let answer = host.transfers.torrents.expect();
    model.torrents_tapped();
    answer
        .send(Ok(Torrents {
            torrents: Vec::new(),
            key: None,
        }))
        .unwrap();
    pumped(&mut model).await;
    assert_eq!(model.view().notice, Some(Notice::NoTorrents));
    assert_eq!(model.view().dialog, None);

    let failed = host.transfers.torrents.expect();
    model.dismiss_notice();
    model.transfer.forget();
    model.torrents_tapped();
    failed.send(Err(Failure::new("offline"))).unwrap();
    pumped(&mut model).await;
    assert_eq!(
        model.view().notice,
        Some(Notice::TransferFailed(Failure::new("offline")))
    );

    let host = Host::new();
    let answer = host.details.fetches.expect();
    let mut none = model_without_torrents(&host, answer);
    pumped(&mut none).await;
    none.torrents_tapped();
    assert_eq!(none.view().notice, Some(Notice::NoTorrents));
    assert_eq!(*host.transfers.reads.lock().unwrap(), 0);
}

fn model_without_torrents(
    host: &std::sync::Arc<Host>,
    answer: tokio::sync::oneshot::Sender<
        Result<std::sync::Arc<ehviewer_domain::contracts::GalleryDetailPage>, Failure>,
    >,
) -> GalleryDetailModel {
    let mut page = fetched();
    std::sync::Arc::make_mut(&mut page).detail.torrent_count = 0;
    answer.send(Ok(page)).unwrap();
    model(host)
}

#[tokio::test(start_paused = true)]
async fn the_buttons_wait_for_the_page() {
    let host = Host::new();
    let _answer = host.details.fetches.expect();
    let mut model = model(&host);
    model.torrents_tapped();
    model.archives_tapped();
    model.archive_chosen(0);
    settle().await;
    assert_eq!(model.view().notice, None);
    assert_eq!(*host.transfers.reads.lock().unwrap(), 0);
}

#[tokio::test(start_paused = true)]
async fn the_archive_list_names_the_options_and_shows_the_funds() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    let answer = host.transfers.archives.expect();
    model.archives_tapped();
    assert!(model.view().busy);
    answer
        .send(Ok(archives(vec![
            archive("org", "", "Free!", false),
            archive("1280", "", "1,200 GP", false),
            archive("org", "H@H original", "Free", true),
            archive("780", "780x", "40 GP", true),
        ])))
        .unwrap();
    pumped(&mut model).await;
    assert!(!model.view().busy);
    let row = |source, name, cost: CostLabel, size: &str| ArchiveRow {
        source,
        name,
        cost,
        size: size.to_owned(),
    };
    assert_eq!(
        model.view().dialog,
        Some(Dialog::Archives {
            funds: Some(ArchiveFunds { gp: 12, credit: 3 }),
            regular: vec![
                row(0, ArchiveLabel::Original, CostLabel::Free, "10 MiB"),
                row(
                    1,
                    ArchiveLabel::Resample,
                    CostLabel::Text("1,200 GP".to_owned()),
                    "10 MiB"
                ),
            ],
            hath: vec![
                row(2, ArchiveLabel::Original, CostLabel::Free, "10 MiB"),
                row(
                    3,
                    ArchiveLabel::Server("780x".to_owned()),
                    CostLabel::Text("40 GP".to_owned()),
                    "10 MiB"
                ),
            ],
        })
    );
    model.archive_chosen(9);
    assert!(matches!(model.view().dialog, Some(Dialog::Archives { .. })));
}

#[tokio::test(start_paused = true)]
async fn the_archive_button_says_why_nothing_shows() {
    let host = Host::new();
    let answer = host.details.fetches.expect();
    let mut guest_page = fetched();
    std::sync::Arc::make_mut(&mut guest_page).detail.api_uid = -1;
    answer.send(Ok(guest_page)).unwrap();
    let mut guest = model(&host);
    pumped(&mut guest).await;
    guest.archives_tapped();
    assert_eq!(guest.view().notice, Some(Notice::SignInFirst));
    assert_eq!(*host.transfers.reads.lock().unwrap(), 0);

    let host = Host::new();
    let mut model = loaded(&host).await;
    let empty = host.transfers.archives.expect();
    model.archives_tapped();
    empty.send(Ok(archives(Vec::new()))).unwrap();
    pumped(&mut model).await;
    assert_eq!(model.view().notice, Some(Notice::NoArchives));

    let failed = host.transfers.archives.expect();
    model.transfer.forget();
    model.archives_tapped();
    failed.send(Err(Failure::new("no funds"))).unwrap();
    pumped(&mut model).await;
    assert_eq!(
        model.view().notice,
        Some(Notice::TransferFailed(Failure::new("no funds")))
    );
}

async fn archive_dialog(host: &std::sync::Arc<Host>) -> GalleryDetailModel {
    let mut model = loaded(host).await;
    let answer = host.transfers.archives.expect();
    model.archives_tapped();
    answer
        .send(Ok(archives(vec![archive("org", "", "Free!", false)])))
        .unwrap();
    pumped(&mut model).await;
    model
}

#[tokio::test(start_paused = true)]
async fn an_archive_address_opens_as_a_zip_and_its_name_is_copied() {
    let host = Host::new();
    let mut model = archive_dialog(&host).await;
    let answer = host.transfers.requests.expect();
    model.archive_chosen(0);
    assert_eq!(model.view().dialog, None);
    answer
        .send(Ok(Some("https://archive.example/zip".to_owned())))
        .unwrap();
    let commands = pumped(&mut model).await;
    assert_eq!(model.view().notice, Some(Notice::ArchiveStarted));
    assert_eq!(*host.transfers.requested.lock().unwrap(), ["org"]);
    let opened = platform(&commands);
    assert_eq!(
        opened[0].0,
        Platform::OpenWith {
            url: "https://archive.example/zip".to_owned(),
            mime: Some("application/zip".to_owned())
        }
    );
    model.answered(opened[0].1, Answer::Done);
    assert_eq!(
        platform(&model.pump())[0].0,
        Platform::CopyText {
            text: "5-gallery 5.zip".to_owned(),
            sensitive: false
        }
    );
}

#[tokio::test(start_paused = true)]
async fn an_archive_nobody_opens_is_queued_with_the_download_manager() {
    let host = Host::new();
    *host.transfers.japanese.lock().unwrap() = true;
    let mut model = archive_dialog(&host).await;
    let answer = host.transfers.requests.expect();
    model.archive_chosen(0);
    answer
        .send(Ok(Some("https://archive.example/zip".to_owned())))
        .unwrap();
    let opened = platform(&pumped(&mut model).await);
    model.answered(opened[0].1, Answer::Failed(PortError::NoHandler));
    let queued = platform(&model.pump());
    assert_eq!(
        queued[0].0,
        Platform::QueueDownload {
            url: "https://archive.example/zip".to_owned(),
            path: "EhViewer/5-gallery 5.zip".to_owned(),
        }
    );
    model.answered(queued[0].1, Answer::Done);
    assert_eq!(model.pump(), [] as [_; 0]);
    assert_eq!(model.view().notice, Some(Notice::ArchiveStarted));
}

#[tokio::test(start_paused = true)]
async fn a_refused_queue_says_the_archive_download_failed_and_writes_nothing() {
    let host = Host::new();
    *host.transfers.metadata.lock().unwrap() = true;
    let mut model = archive_dialog(&host).await;
    let answer = host.transfers.requests.expect();
    model.archive_chosen(0);
    answer
        .send(Ok(Some("https://archive.example/zip".to_owned())))
        .unwrap();
    let opened = platform(&pumped(&mut model).await);
    model.answered(opened[0].1, Answer::Failed(PortError::NoHandler));
    let queued = platform(&model.pump());
    model.dismiss_notice();
    model.answered(queued[0].1, Answer::Failed(PortError::Unsupported));
    assert_eq!(model.view().notice, Some(Notice::ArchiveDownloadFailed));
    settle().await;
    assert!(host.transfers.written.lock().unwrap().is_empty());
}

#[tokio::test(start_paused = true)]
async fn the_metadata_of_a_delivered_archive_is_written_when_the_setting_asks() {
    let host = Host::new();
    *host.transfers.metadata.lock().unwrap() = true;
    let mut model = archive_dialog(&host).await;
    let answer = host.transfers.requests.expect();
    model.archive_chosen(0);
    answer
        .send(Ok(Some("https://archive.example/zip".to_owned())))
        .unwrap();
    let opened = platform(&pumped(&mut model).await);
    assert!(host.transfers.written.lock().unwrap().is_empty());
    let write = host.transfers.writes.expect();
    model.answered(opened[0].1, Answer::Done);
    write.send(Ok(())).unwrap();
    pumped(&mut model).await;
    assert_eq!(model.view().notice, Some(Notice::ArchiveStarted));
    let written = host.transfers.written.lock().unwrap().clone();
    assert_eq!(written.len(), 1);
    assert_eq!(written[0].0, 5);
    assert_eq!(written[0].1, fetched().tag_groups);
}

#[tokio::test(start_paused = true)]
async fn metadata_that_cannot_be_written_says_why_and_the_setting_can_switch_it_off() {
    let host = Host::new();
    *host.transfers.metadata.lock().unwrap() = true;
    let mut model = archive_dialog(&host).await;
    let answer = host.transfers.requests.expect();
    model.archive_chosen(0);
    answer
        .send(Ok(Some("https://archive.example/zip".to_owned())))
        .unwrap();
    let opened = platform(&pumped(&mut model).await);
    let write = host.transfers.writes.expect();
    model.dismiss_notice();
    model.answered(opened[0].1, Answer::Done);
    write.send(Err(Failure::new("disk full"))).unwrap();
    pumped(&mut model).await;
    assert_eq!(
        model.view().notice,
        Some(Notice::TransferFailed(Failure::new("disk full")))
    );

    let host = Host::new();
    let mut model = archive_dialog(&host).await;
    let answer = host.transfers.requests.expect();
    model.archive_chosen(0);
    answer
        .send(Ok(Some("https://archive.example/zip".to_owned())))
        .unwrap();
    let opened = platform(&pumped(&mut model).await);
    model.answered(opened[0].1, Answer::Done);
    settle().await;
    assert!(host.transfers.written.lock().unwrap().is_empty());
}

#[tokio::test(start_paused = true)]
async fn an_archive_without_an_address_writes_no_metadata() {
    let host = Host::new();
    *host.transfers.metadata.lock().unwrap() = true;
    let mut model = archive_dialog(&host).await;
    let answer = host.transfers.requests.expect();
    model.archive_chosen(0);
    answer.send(Ok(None)).unwrap();
    pumped(&mut model).await;
    settle().await;
    assert!(host.transfers.written.lock().unwrap().is_empty());
}

#[tokio::test(start_paused = true)]
async fn an_archive_without_an_address_just_starts_and_a_failure_says_why() {
    let host = Host::new();
    let mut model = archive_dialog(&host).await;
    let answer = host.transfers.requests.expect();
    model.archive_chosen(0);
    answer.send(Ok(None)).unwrap();
    assert_eq!(platform(&pumped(&mut model).await), [] as [_; 0]);
    assert_eq!(model.view().notice, Some(Notice::ArchiveStarted));

    model.dismiss_notice();
    model.archives_tapped();
    let failed = host.transfers.requests.expect();
    model.archive_chosen(0);
    failed.send(Err(Failure::new("no H@H"))).unwrap();
    pumped(&mut model).await;
    assert_eq!(
        model.view().notice,
        Some(Notice::TransferFailed(Failure::new("no H@H")))
    );
}

#[tokio::test(start_paused = true)]
async fn a_second_archive_choice_does_not_drop_the_first() {
    let host = Host::new();
    let mut model = archive_dialog(&host).await;
    let first = host.transfers.requests.expect();
    model.archive_chosen(0);
    model.archives_tapped();
    let second = host.transfers.requests.expect();
    model.archive_chosen(0);
    first
        .send(Ok(Some("https://archive.example/one".to_owned())))
        .unwrap();
    second
        .send(Ok(Some("https://archive.example/two".to_owned())))
        .unwrap();
    let opened: Vec<String> = platform(&pumped(&mut model).await)
        .into_iter()
        .filter_map(|(request, _)| match request {
            Platform::OpenWith { url, .. } => Some(url),
            _ => None,
        })
        .collect();
    assert_eq!(
        opened,
        ["https://archive.example/one", "https://archive.example/two"]
    );
}

#[tokio::test(start_paused = true)]
async fn a_failed_list_read_answers_every_later_tap_of_the_page() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    let answer = host.transfers.torrents.expect();
    model.torrents_tapped();
    answer.send(Err(Failure::new("offline"))).unwrap();
    pumped(&mut model).await;
    assert_eq!(
        model.view().notice,
        Some(Notice::TransferFailed(Failure::new("offline")))
    );

    model.dismiss_notice();
    model.torrents_tapped();
    assert!(!model.view().busy);
    assert_eq!(
        model.view().notice,
        Some(Notice::TransferFailed(Failure::new("offline")))
    );
    assert_eq!(*host.transfers.reads.lock().unwrap(), 1);

    model.dismiss_notice();
    let failed_archives = host.transfers.archives.expect();
    model.archives_tapped();
    failed_archives
        .send(Err(Failure::new("no archives")))
        .unwrap();
    pumped(&mut model).await;
    model.dismiss_notice();
    model.archives_tapped();
    assert_eq!(
        model.view().notice,
        Some(Notice::TransferFailed(Failure::new("no archives")))
    );
}
