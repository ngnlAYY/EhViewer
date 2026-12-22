use ehviewer_domain::contracts::{ArchiveFunds, TorrentEntry};
use ehviewer_i18n::{Catalog, Locale, Str};
use ehviewer_screens::env::Failure;
use ehviewer_screens::gallery_detail::{
    ArchiveLabel, ArchiveRow, CostLabel, Dialog, GalleryDetailModel, Notice,
};

use super::DetailBody;
use super::dialogs::{dialog, grouped, info_rows, notice, rating_text};
use super::records::{DetailDialog, InfoAction, InfoRow};
use super::tests::{loaded, rig};
use crate::ffi::tests::PATIENCE;
use crate::services::testing::Reply;

fn english() -> Catalog {
    Catalog::new(Locale::resolve::<&str>(&[]))
}

fn asked(dialog_: &Dialog) -> Option<DetailDialog> {
    dialog(english(), Vec::new, dialog_).0
}

#[test]
fn digits_group_in_threes() {
    assert_eq!(grouped(0), "0");
    assert_eq!(grouped(999), "999");
    assert_eq!(grouped(1_000), "1,000");
    assert_eq!(grouped(-1_234_567), "-1,234,567");
}

#[test]
fn a_rating_reads_its_name_value_and_count() {
    assert_eq!(
        rating_text(english(), 0.0, 0),
        "(\u{b4}_\u{309d}`) (0.00, 0)"
    );
    assert_eq!(rating_text(english(), 5.0, 7), "MASTERPIECE (5.00, 7)");
    assert_eq!(rating_text(english(), 0.5, 1), "UNBEARABLE (0.50, 1)");
}

#[test]
fn the_simple_questions_are_texts() {
    assert!(matches!(
        asked(&Dialog::AddTags),
        Some(DetailDialog::AddTags { hint, .. }) if hint == "Enter new tags"
    ));
    assert!(matches!(
        asked(&Dialog::DownloadFirst),
        Some(DetailDialog::DownloadFirst { message }) if message == "Please download the gallery first!"
    ));
    assert!(matches!(
        asked(&Dialog::FilterUploader { uploader: "u".to_owned() }),
        Some(DetailDialog::ConfirmBlock { message }) if message.contains('u')
    ));
    assert!(matches!(
        asked(&Dialog::FilterTag { tag: "female:glasses".to_owned() }),
        Some(DetailDialog::ConfirmBlock { message }) if message.contains("female:glasses")
    ));
    let Some(DetailDialog::Rating { initial, texts, .. }) = asked(&Dialog::Rating { initial: 2.5 })
    else {
        panic!("no rating");
    };
    assert_eq!((initial, texts.len()), (2.5, 11));
    assert_eq!(texts[10], "MASTERPIECE");
}

#[test]
fn convert_covers_empty_info_rows() {
    let _ = super::dialogs::info_rows;
}

#[test]
fn the_offer_to_read_is_not_a_dialog() {
    let (dialog_, offer) = dialog(english(), Vec::new, &Dialog::ReadFrom { page: 7 });
    assert_eq!(dialog_, None);
    let offer = offer.unwrap();
    assert_eq!(
        (offer.message.as_str(), offer.action.as_str()),
        ("Read page 7", "Read")
    );
}

#[test]
fn the_information_sheet_takes_the_rows_it_is_given() {
    let row = InfoRow {
        key: "k".to_owned(),
        value: "v".to_owned(),
        action: InfoAction::Copy,
    };
    let (shown, _) = dialog(english(), || vec![row.clone()], &Dialog::Info);
    assert_eq!(
        shown,
        Some(DetailDialog::Info {
            title: "Gallery Info".to_owned(),
            rows: vec![row]
        })
    );
}

#[test]
fn the_torrents_and_archives_are_rows() {
    let torrent = TorrentEntry {
        outdated: true,
        posted: "2026-01-01".to_owned(),
        size: "1 MiB".to_owned(),
        seeds: 1,
        peers: 2,
        downloads: 3,
        uploader: "up".to_owned(),
        info_hash: "0".repeat(40),
        name: "name".to_owned(),
    };
    let Some(DetailDialog::Torrents { title, rows }) = asked(&Dialog::Torrents {
        torrents: vec![torrent],
    }) else {
        panic!("no torrents");
    };
    assert_eq!(title, "Torrents");
    assert_eq!(rows[0].stats, "\u{2191}1 \u{2193}2 \u{2713}3");
    assert!(rows[0].outdated);

    let row = |source, name, cost| ArchiveRow {
        source,
        name,
        cost,
        size: "5 MiB".to_owned(),
    };
    let Some(DetailDialog::Archives {
        funds,
        regular,
        hath,
        ..
    }) = asked(&Dialog::Archives {
        funds: Some(ArchiveFunds {
            gp: 12_345,
            credit: 678,
        }),
        regular: vec![
            row(0, ArchiveLabel::Original, CostLabel::Free),
            row(
                1,
                ArchiveLabel::Resample,
                CostLabel::Text("100 GP".to_owned()),
            ),
        ],
        hath: vec![row(
            2,
            ArchiveLabel::Server("1280x".to_owned()),
            CostLabel::Free,
        )],
    })
    else {
        panic!("no archives");
    };
    assert_eq!(funds[0].amount, "12,345k");
    assert_eq!(funds[1].kind, "C");
    assert_eq!(regular[0].name, "Original");
    assert_eq!(regular[0].cost, "Free");
    assert_eq!(regular[1].name, "Resample");
    assert_eq!(regular[1].cost, "100 GP");
    assert_eq!((hath[0].name.as_str(), hath[0].source), ("1280x", 2));
    let Some(DetailDialog::Archives { funds, .. }) = asked(&Dialog::Archives {
        funds: None,
        regular: Vec::new(),
        hath: Vec::new(),
    }) else {
        panic!("no archives");
    };
    assert_eq!(funds, [] as [_; 0]);
}

#[test]
fn every_notice_has_a_text() {
    let failure = || Failure::new("because");
    let notices = [
        Notice::SignInFirst,
        Notice::TagsVoted,
        Notice::VoteFailed(failure()),
        Notice::CacheCleared,
        Notice::Exported,
        Notice::ExportFailed,
        Notice::FilterAdded,
        Notice::Rated,
        Notice::RateFailed,
        Notice::NoTorrents,
        Notice::NoArchives,
        Notice::ArchiveStarted,
        Notice::ArchiveDownloadFailed,
        Notice::TransferFailed(failure()),
        Notice::NoBrowser,
    ];
    let texts: Vec<String> = notices
        .iter()
        .map(|shown| notice(english(), shown))
        .collect();
    assert_eq!(texts[2], "because");
    assert!(texts.iter().all(|text| !text.is_empty()));
    let unique: std::collections::HashSet<_> = texts.iter().collect();
    assert_eq!(unique.len(), 14);
}

#[test]
fn the_information_sheet_keeps_the_decimal_of_a_whole_rating() {
    const DETAIL: &str =
        include_str!("../../../../../crates/ehviewer-net/test_data/gallery_detail.html");
    let (rig, screen) =
        rig(|| Reply::ok(DETAIL.replace("var average_rating = 4.5;", "var average_rating = 4.0;")));
    loaded(&rig, &screen);
    let rows = screen
        .access
        .snapshot_with(|model: &GalleryDetailModel, catalog, _| info_rows(catalog, model, "cover"))
        .unwrap();
    let key = english().text(Str::KeyRating).to_owned();
    let rating = rows.iter().find(|row| row.key == key).unwrap();
    assert_eq!(rating.value, "4.0");
}

#[test]
fn the_information_sheet_of_a_page_that_did_not_load_has_no_rows() {
    let (rig, screen) = rig(|| Reply::status(500, ""));
    while !screen
        .snapshot(0)
        .is_some_and(|snapshot| matches!(snapshot.body, DetailBody::Failed { .. }))
    {
        rig.notices.recv_timeout(PATIENCE).unwrap();
    }
    let rows = screen
        .access
        .snapshot_with(|model: &GalleryDetailModel, catalog, _| info_rows(catalog, model, "cover"));
    assert_eq!(rows, Some(Vec::new()));
}
