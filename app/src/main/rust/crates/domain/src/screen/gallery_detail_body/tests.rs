use super::{BodyAction, BodyEffect, BodyPlan, BodyRequest, build_envelope};
use crate::contracts::RustError;
use crate::gallery_rules::{CATEGORY_DOUJINSHI, CATEGORY_PRIVATE, CATEGORY_UNKNOWN};
use std::fmt::Write as _;

use BodyAction::{
    BlockUploaderTapped, CategoryTapped, DownloadTapped, FilterConfirmed, InfoTapped, RateFinished,
    RateTapped, RatingChosen, ReadTapped, UploaderTapped,
};
use BodyEffect::{
    AskRating, ConfirmFilterUploader, ConfirmRemoveDownload, KeepRating, ListCategory,
    ListUploader, OpenReader, RateGallery, RememberFilter, SayFilterAdded, SayRateFailed, SayRated,
    SaySignInFirst, ShowInfo, ShowRating, StartDownload,
};

const fn request(action: BodyAction) -> BodyRequest {
    BodyRequest {
        version: 1,
        action,
        loaded: false,
        downloaded: false,
        category: None,
        uploader: None,
        guest: false,
        failed: false,
    }
}

fn tapped(action: BodyAction, loaded: bool, downloaded: bool) -> BodyRequest {
    BodyRequest {
        loaded,
        downloaded,
        ..request(action)
    }
}

fn category(category: i32) -> BodyRequest {
    BodyRequest {
        category: Some(category),
        ..request(CategoryTapped)
    }
}

fn uploader(action: BodyAction, uploader: Option<&str>) -> BodyRequest {
    BodyRequest {
        uploader: uploader.map(str::to_owned),
        ..request(action)
    }
}

fn guest(guest: bool) -> BodyRequest {
    BodyRequest {
        guest,
        ..request(RateTapped)
    }
}

fn finished(failed: bool) -> BodyRequest {
    BodyRequest {
        failed,
        ..request(RateFinished)
    }
}

fn effects(request: &BodyRequest) -> Vec<BodyEffect> {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "galleryDetailBody")
    );
    let BodyPlan { effects } = envelope.payload.expect("a plan");
    effects
}

fn rejected(request: &BodyRequest) -> bool {
    let envelope = build_envelope(request);
    envelope.payload.is_none()
        && envelope.error
            == Some(RustError::Error(
                "Invalid gallery detail body request".to_owned(),
            ))
}

#[test]
fn read_needs_the_page_or_a_download() {
    assert_eq!(effects(&tapped(ReadTapped, true, false)), vec![OpenReader]);
    assert_eq!(effects(&tapped(ReadTapped, false, true)), vec![OpenReader]);
    assert_eq!(effects(&tapped(ReadTapped, true, true)), vec![OpenReader]);
    assert!(effects(&tapped(ReadTapped, false, false)).is_empty());
}

#[test]
fn download_starts_or_removes_once_the_page_is_loaded() {
    assert_eq!(
        effects(&tapped(DownloadTapped, true, false)),
        vec![StartDownload]
    );
    assert_eq!(
        effects(&tapped(DownloadTapped, true, true)),
        vec![ConfirmRemoveDownload]
    );
    assert!(effects(&tapped(DownloadTapped, false, false)).is_empty());
    assert!(rejected(&tapped(DownloadTapped, false, true)));
}

#[test]
fn the_category_chip_lists_only_a_listed_category() {
    assert_eq!(effects(&category(CATEGORY_DOUJINSHI)), vec![ListCategory]);
    for unlisted in [-1, CATEGORY_PRIVATE, CATEGORY_UNKNOWN] {
        assert!(effects(&category(unlisted)).is_empty(), "{unlisted}");
    }
    assert!(rejected(&request(CategoryTapped)));
}

#[test]
fn the_uploader_chip_and_filter_need_a_named_uploader() {
    assert_eq!(
        effects(&uploader(UploaderTapped, Some("alice"))),
        vec![ListUploader]
    );
    assert_eq!(
        effects(&uploader(BlockUploaderTapped, Some("alice"))),
        vec![ConfirmFilterUploader]
    );
    for action in [UploaderTapped, BlockUploaderTapped] {
        for unnamed in [None, Some(""), Some("(Disowned)")] {
            assert!(
                effects(&uploader(action, unnamed)).is_empty(),
                "{unnamed:?}"
            );
        }
    }
    assert_eq!(
        effects(&request(FilterConfirmed)),
        vec![RememberFilter, SayFilterAdded]
    );
}

#[test]
fn the_information_sheet_needs_the_page() {
    assert_eq!(effects(&tapped(InfoTapped, true, false)), vec![ShowInfo]);
    assert!(effects(&tapped(InfoTapped, false, false)).is_empty());
}

#[test]
fn rating_asks_a_guest_to_sign_in_and_keeps_the_sites_answer() {
    assert_eq!(effects(&guest(true)), vec![SaySignInFirst]);
    assert_eq!(effects(&guest(false)), vec![AskRating]);
    assert_eq!(effects(&request(RatingChosen)), vec![RateGallery]);
    assert_eq!(
        effects(&finished(false)),
        vec![KeepRating, ShowRating, SayRated]
    );
    assert_eq!(effects(&finished(true)), vec![SayRateFailed]);
}

#[test]
fn a_request_carries_only_the_facts_its_action_reads() {
    let all = [
        ReadTapped,
        DownloadTapped,
        CategoryTapped,
        UploaderTapped,
        BlockUploaderTapped,
        FilterConfirmed,
        InfoTapped,
        RateTapped,
        RatingChosen,
        RateFinished,
    ];
    for action in all {
        let loaded = BodyRequest {
            loaded: true,
            ..base(action)
        };
        assert_eq!(
            rejected(&loaded),
            !matches!(action, ReadTapped | DownloadTapped | InfoTapped),
            "{action:?} loaded"
        );
        let downloaded = BodyRequest {
            loaded: action == DownloadTapped,
            downloaded: true,
            ..base(action)
        };
        assert_eq!(
            rejected(&downloaded),
            !matches!(action, ReadTapped | DownloadTapped),
            "{action:?} downloaded"
        );
        let with_uploader = BodyRequest {
            uploader: Some("alice".to_owned()),
            ..base(action)
        };
        assert_eq!(
            rejected(&with_uploader),
            !matches!(action, UploaderTapped | BlockUploaderTapped),
            "{action:?} uploader"
        );
        let as_guest = BodyRequest {
            guest: true,
            ..base(action)
        };
        assert_eq!(
            rejected(&as_guest),
            action != RateTapped,
            "{action:?} guest"
        );
        let failed = BodyRequest {
            failed: true,
            ..base(action)
        };
        assert_eq!(
            rejected(&failed),
            action != RateFinished,
            "{action:?} failed"
        );
        let with_category = BodyRequest {
            category: Some(CATEGORY_DOUJINSHI),
            ..request(action)
        };
        assert_eq!(
            rejected(&with_category),
            action != CategoryTapped,
            "{action:?} category"
        );
    }
}

/// The request `action` sends with nothing set, and the category the
/// category chip always carries.
fn base(action: BodyAction) -> BodyRequest {
    if action == CategoryTapped {
        category(CATEGORY_DOUJINSHI)
    } else {
        request(action)
    }
}

#[test]
fn another_version_is_rejected() {
    let request = BodyRequest {
        version: 2,
        ..request(FilterConfirmed)
    };
    assert!(rejected(&request));
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The requests whose encoded answers the wire table records.
fn wire_cases() -> Vec<(&'static str, BodyRequest)> {
    vec![
        ("read", tapped(ReadTapped, true, false)),
        ("readDownloaded", tapped(ReadTapped, false, true)),
        ("readLoadedDownloaded", tapped(ReadTapped, true, true)),
        ("readWaiting", tapped(ReadTapped, false, false)),
        ("download", tapped(DownloadTapped, true, false)),
        ("downloadKept", tapped(DownloadTapped, true, true)),
        ("downloadWaiting", tapped(DownloadTapped, false, false)),
        ("category", category(CATEGORY_DOUJINSHI)),
        ("categoryPrivate", category(CATEGORY_PRIVATE)),
        ("categoryNone", category(-1)),
        ("uploader", uploader(UploaderTapped, Some("alice"))),
        (
            "uploaderDisowned",
            uploader(UploaderTapped, Some("(Disowned)")),
        ),
        ("uploaderMissing", uploader(UploaderTapped, None)),
        ("block", uploader(BlockUploaderTapped, Some("alice"))),
        (
            "blockDisowned",
            uploader(BlockUploaderTapped, Some("(Disowned)")),
        ),
        ("blockEmpty", uploader(BlockUploaderTapped, Some(""))),
        ("filterConfirmed", request(FilterConfirmed)),
        ("info", tapped(InfoTapped, true, false)),
        ("infoWaiting", tapped(InfoTapped, false, false)),
        ("rate", guest(false)),
        ("rateGuest", guest(true)),
        ("ratingChosen", request(RatingChosen)),
        ("rated", finished(false)),
        ("rateFailed", finished(true)),
        (
            "badVersion",
            BodyRequest {
                version: 2,
                ..request(FilterConfirmed)
            },
        ),
        ("badFact", finished(true).with_action(RatingChosen)),
        ("badDownloaded", tapped(DownloadTapped, false, true)),
        ("badCategory", request(CategoryTapped)),
    ]
}

impl BodyRequest {
    fn with_action(self, action: BodyAction) -> Self {
        Self { action, ..self }
    }
}

#[test]
fn the_wire_table_is_the_rust_answer_to_each_kotlin_request() {
    let mut table = String::new();
    for (name, request) in wire_cases() {
        let request_cbor = serde_cbor::to_vec(&request).expect("encodes");
        assert_eq!(
            serde_cbor::from_slice::<BodyRequest>(&request_cbor).expect("decodes"),
            request
        );
        let response = serde_cbor::to_vec(&build_envelope(&request)).expect("encodes");
        let _ = writeln!(table, "{name}\t{}\t{}", hex(&request_cbor), hex(&response));
    }
    let committed = include_str!("../../../test_data/gallery_detail_body_screen_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
