use super::{DetailAction, DetailEffect, DetailPlan, DetailRequest, build_envelope};
use crate::contracts::RustError;
use std::fmt::Write as _;

use DetailAction::{
    AddTagPicked, BrowserPicked, ClearCachePicked, ClearConfirmed, ContentShown, DetailFetched,
    DetailShown, DocumentPicked, ExportFinished, ExportPicked, LoadAsked, ReadFromAnswered,
    RefreshPicked, RetryTapped, SharePicked, TagsChosen, TagsVoted,
};
use DetailEffect::{
    AskDocument, AskTags, CacheDetail, ClearCache, ClearError, ConfirmClear, DeleteDocument,
    ExportArchive, FetchDetail, ForgetCached, OfferReadFrom, OpenBrowser, OpenReader,
    PreloadPreviews, RecordHistory, RecordListed, RememberLink, SayCleared, SayDownloadFirst,
    SayExportFailed, SayExported, SaySignInFirst, SayVoteFailed, SayVoted, ShareLink, ShowDetail,
    ShowError, ShowListed, VoteTags,
};

const fn request(action: DetailAction) -> DetailRequest {
    DetailRequest {
        version: 1,
        action,
        shown: false,
        cached: false,
        failed: false,
        listed: false,
        preload: false,
        loaded: false,
        guest: false,
        empty: false,
        finished: false,
        chosen: false,
        dirname: false,
        linked: false,
        read: false,
    }
}

const fn load(shown: bool, failed: bool, cached: bool) -> DetailRequest {
    DetailRequest {
        shown,
        cached,
        failed,
        ..request(LoadAsked)
    }
}

const fn fetched(failed: bool, listed: bool) -> DetailRequest {
    DetailRequest {
        failed,
        listed,
        ..request(DetailFetched)
    }
}

const fn failed(action: DetailAction) -> DetailRequest {
    DetailRequest {
        failed: true,
        ..request(action)
    }
}

const fn add_tag(loaded: bool, guest: bool) -> DetailRequest {
    DetailRequest {
        loaded,
        guest,
        ..request(AddTagPicked)
    }
}

const fn picked(chosen: bool, dirname: bool) -> DetailRequest {
    DetailRequest {
        chosen,
        dirname,
        ..request(DocumentPicked)
    }
}

fn effects(request: &DetailRequest) -> Vec<DetailEffect> {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "galleryDetailScreen")
    );
    let DetailPlan { effects } = envelope.payload.expect("a plan");
    effects
}

fn rejected(request: &DetailRequest) -> bool {
    let envelope = build_envelope(request);
    envelope.payload.is_none()
        && envelope.error
            == Some(RustError::Error(
                "Invalid gallery detail request".to_owned(),
            ))
}

#[test]
fn the_page_loads_only_while_nothing_shows() {
    assert_eq!(effects(&load(false, false, false)), vec![FetchDetail]);
    assert_eq!(
        effects(&load(false, false, true)),
        vec![RecordHistory, ShowDetail]
    );
    for shows in [
        load(true, false, false),
        load(true, false, true),
        load(false, true, false),
        load(false, true, true),
        load(true, true, true),
    ] {
        assert_eq!(effects(&shows), Vec::new(), "{shows:?}");
    }
}

#[test]
fn a_fetched_page_is_cached_recorded_and_shown() {
    assert_eq!(
        effects(&fetched(false, false)),
        vec![CacheDetail, RecordHistory, ShowDetail]
    );
}

#[test]
fn a_failed_load_records_the_listed_gallery_and_shows_the_error() {
    assert_eq!(effects(&fetched(true, true)), vec![RecordListed, ShowError]);
    assert_eq!(effects(&fetched(true, false)), vec![ShowError]);
    assert_eq!(effects(&request(RetryTapped)), vec![ClearError]);
}

#[test]
fn a_shown_detail_preloads_its_previews_when_asked() {
    assert_eq!(
        effects(&DetailRequest {
            preload: true,
            ..request(DetailShown)
        }),
        vec![PreloadPreviews]
    );
    assert_eq!(effects(&request(DetailShown)), Vec::new());
}

#[test]
fn share_and_the_browser_need_no_page() {
    assert_eq!(
        effects(&request(SharePicked)),
        vec![ShareLink, RememberLink]
    );
    assert_eq!(effects(&request(BrowserPicked)), vec![OpenBrowser]);
}

#[test]
fn adding_tags_asks_a_guest_to_sign_in_and_votes_the_rest() {
    assert_eq!(effects(&add_tag(false, false)), Vec::new());
    assert_eq!(effects(&add_tag(true, true)), vec![SaySignInFirst]);
    assert_eq!(effects(&add_tag(true, false)), vec![AskTags]);
    assert_eq!(effects(&request(TagsChosen)), vec![VoteTags]);
    assert_eq!(
        effects(&DetailRequest {
            empty: true,
            ..request(TagsChosen)
        }),
        Vec::new()
    );
    assert_eq!(
        effects(&request(TagsVoted)),
        vec![CacheDetail, ShowDetail, SayVoted]
    );
    assert_eq!(effects(&failed(TagsVoted)), vec![SayVoteFailed]);
}

#[test]
fn refresh_forgets_the_cached_page() {
    assert_eq!(
        effects(&request(RefreshPicked)),
        vec![ForgetCached, ShowListed, ClearError]
    );
}

#[test]
fn clearing_the_cache_needs_the_page_and_a_confirmation() {
    assert_eq!(effects(&request(ClearCachePicked)), Vec::new());
    assert_eq!(
        effects(&DetailRequest {
            loaded: true,
            ..request(ClearCachePicked)
        }),
        vec![ConfirmClear]
    );
    assert_eq!(
        effects(&request(ClearConfirmed)),
        vec![ClearCache, SayCleared]
    );
}

#[test]
fn an_export_needs_a_finished_download_and_a_document() {
    assert_eq!(effects(&request(ExportPicked)), vec![SayDownloadFirst]);
    assert_eq!(
        effects(&DetailRequest {
            finished: true,
            ..request(ExportPicked)
        }),
        vec![AskDocument]
    );
    assert_eq!(effects(&picked(true, true)), vec![ExportArchive]);
    for skipped in [
        picked(true, false),
        picked(false, true),
        picked(false, false),
    ] {
        assert_eq!(effects(&skipped), Vec::new(), "{skipped:?}");
    }
    assert_eq!(effects(&request(ExportFinished)), vec![SayExported]);
    assert_eq!(
        effects(&failed(ExportFinished)),
        vec![DeleteDocument, SayExportFailed]
    );
}

#[test]
fn a_linked_page_offers_to_read_from_it() {
    assert_eq!(
        effects(&DetailRequest {
            linked: true,
            ..request(ContentShown)
        }),
        vec![OfferReadFrom]
    );
    assert_eq!(effects(&request(ContentShown)), Vec::new());
    assert_eq!(
        effects(&DetailRequest {
            read: true,
            ..request(ReadFromAnswered)
        }),
        vec![OpenReader]
    );
    assert_eq!(effects(&request(ReadFromAnswered)), Vec::new());
}

#[test]
fn a_request_carries_only_the_facts_its_step_reads() {
    assert!(rejected(&DetailRequest {
        version: 2,
        ..request(SharePicked)
    }));
    for fact in [
        DetailRequest {
            shown: true,
            ..request(DetailFetched)
        },
        DetailRequest {
            cached: true,
            ..request(RefreshPicked)
        },
        failed(SharePicked),
        failed(TagsChosen),
        fetched(false, true),
        DetailRequest {
            listed: true,
            ..request(LoadAsked)
        },
        DetailRequest {
            preload: true,
            ..request(ContentShown)
        },
        DetailRequest {
            loaded: true,
            ..request(ExportPicked)
        },
        add_tag(false, true),
        DetailRequest {
            guest: true,
            loaded: true,
            ..request(ClearCachePicked)
        },
        DetailRequest {
            empty: true,
            ..request(TagsVoted)
        },
        DetailRequest {
            finished: true,
            ..request(ExportFinished)
        },
        DetailRequest {
            chosen: true,
            ..request(ExportPicked)
        },
        DetailRequest {
            dirname: true,
            ..request(ExportFinished)
        },
        DetailRequest {
            linked: true,
            ..request(DetailShown)
        },
        DetailRequest {
            read: true,
            ..request(ContentShown)
        },
    ] {
        assert!(rejected(&fact), "{fact:?}");
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The requests the Kotlin controller and bridge tests send.
fn wire_cases() -> Vec<(&'static str, DetailRequest)> {
    vec![
        ("loadFetch", load(false, false, false)),
        ("loadCached", load(false, false, true)),
        ("loadShown", load(true, false, true)),
        ("loadFailed", load(false, true, false)),
        ("fetched", fetched(false, false)),
        ("fetchFailedListed", fetched(true, true)),
        ("fetchFailedLinked", fetched(true, false)),
        (
            "shownPreload",
            DetailRequest {
                preload: true,
                ..request(DetailShown)
            },
        ),
        ("shown", request(DetailShown)),
        ("retry", request(RetryTapped)),
        ("share", request(SharePicked)),
        ("addTagUnloaded", add_tag(false, false)),
        ("addTagGuest", add_tag(true, true)),
        ("addTag", add_tag(true, false)),
        ("tagsChosen", request(TagsChosen)),
        (
            "tagsEmpty",
            DetailRequest {
                empty: true,
                ..request(TagsChosen)
            },
        ),
        ("voted", request(TagsVoted)),
        ("voteFailed", failed(TagsVoted)),
        ("refresh", request(RefreshPicked)),
        ("clearUnloaded", request(ClearCachePicked)),
        (
            "clear",
            DetailRequest {
                loaded: true,
                ..request(ClearCachePicked)
            },
        ),
        ("clearConfirmed", request(ClearConfirmed)),
        ("browser", request(BrowserPicked)),
        ("exportUnfinished", request(ExportPicked)),
        (
            "export",
            DetailRequest {
                finished: true,
                ..request(ExportPicked)
            },
        ),
        ("documentPicked", picked(true, true)),
        ("documentDismissed", picked(false, true)),
        ("documentNoDirname", picked(true, false)),
        ("exported", request(ExportFinished)),
        ("exportFailed", failed(ExportFinished)),
        (
            "contentLinked",
            DetailRequest {
                linked: true,
                ..request(ContentShown)
            },
        ),
        ("content", request(ContentShown)),
        (
            "readFrom",
            DetailRequest {
                read: true,
                ..request(ReadFromAnswered)
            },
        ),
        ("readFromDismissed", request(ReadFromAnswered)),
        (
            "badVersion",
            DetailRequest {
                version: 2,
                ..request(SharePicked)
            },
        ),
        ("badFact", failed(SharePicked)),
        ("badGuest", add_tag(false, true)),
    ]
}

#[test]
fn the_wire_table_is_the_rust_answer_to_each_kotlin_request() {
    let mut table = String::new();
    for (name, request) in wire_cases() {
        let request_cbor = serde_cbor::to_vec(&request).expect("encodes");
        assert_eq!(
            serde_cbor::from_slice::<DetailRequest>(&request_cbor).expect("decodes"),
            request
        );
        let response = serde_cbor::to_vec(&build_envelope(&request)).expect("encodes");
        let _ = writeln!(table, "{name}\t{}\t{}", hex(&request_cbor), hex(&response));
    }
    let committed = include_str!("../../../test_data/gallery_detail_screen_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
