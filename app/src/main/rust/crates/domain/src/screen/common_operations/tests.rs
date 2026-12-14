use super::{
    OperationsAction, OperationsEffect, OperationsPlan, OperationsRequest, build_envelope,
};
use crate::contracts::RustError;
use std::fmt::Write as _;

use OperationsAction::{
    DeletePicked, DownloadPicked, DownloadRequested, EntriesSorted, FavouriteChanged,
    FavouritePicked, FavouriteRequested, LabelChecked, LabelChosen, LabelPicked, MenuOpened,
    MovePicked, MoveRequested, ReadPicked, RemovalConfirmed, RemoveRequested, UnfavouritePicked,
};
use OperationsEffect::{
    AddFavourite, ApplyChosen, ApplyPicked, AskLabel, AskNotifications, AskSlot, ChangeLabel,
    CheckLabel, ConfirmRemove, DeleteDownload, DeleteFiles, DeleteRange, FetchNote, ForgetLabel,
    MoveDownload, OfferDelete, OfferDownload, OfferFavourite, OfferMove, OfferRead,
    OfferUnfavourite, OpenReader, PickAction, PickLabel, RecordVisit, RememberLabel,
    RememberRemoveFiles, RemoveDownload, RemoveFavourite, ResumeExisting, SayAdded,
    SayFavouriteFailed, SayFavourited, SayUnfavouriteFailed, SayUnfavourited, SortEntries,
    StartDownload, StartUnlabelled, StartWithDefault, StartWithPicked,
};

const fn request(action: OperationsAction) -> OperationsRequest {
    OperationsRequest {
        version: 1,
        action,
        downloaded: false,
        favorited: false,
        adding: false,
        failed: false,
        notifications: false,
        existing: false,
        added: false,
        direct: false,
        use_default: false,
        remember: false,
        chooser: false,
        fetch_note: false,
        range: false,
        remove_files: false,
        found: false,
    }
}

const fn menu(downloaded: bool, favorited: bool) -> OperationsRequest {
    OperationsRequest {
        downloaded,
        favorited,
        ..request(MenuOpened)
    }
}

const fn changed(adding: bool, failed: bool) -> OperationsRequest {
    OperationsRequest {
        adding,
        failed,
        ..request(FavouriteChanged)
    }
}

const fn sorted(existing: bool, added: bool) -> OperationsRequest {
    OperationsRequest {
        existing,
        added,
        ..request(EntriesSorted)
    }
}

const fn checked(direct: bool, use_default: bool) -> OperationsRequest {
    OperationsRequest {
        direct,
        use_default,
        ..request(LabelChecked)
    }
}

const fn favourite(chooser: bool, fetch_note: bool) -> OperationsRequest {
    OperationsRequest {
        chooser,
        fetch_note,
        ..request(FavouriteRequested)
    }
}

const fn confirmed(range: bool, remove_files: bool) -> OperationsRequest {
    OperationsRequest {
        range,
        remove_files,
        ..request(RemovalConfirmed)
    }
}

const fn chosen(range: bool, found: bool) -> OperationsRequest {
    OperationsRequest {
        range,
        found,
        ..request(LabelChosen)
    }
}

fn effects(request: &OperationsRequest) -> Vec<OperationsEffect> {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "commonOperations")
    );
    let OperationsPlan { effects } = envelope.payload.expect("a plan");
    effects
}

fn rejected(request: &OperationsRequest) -> bool {
    let envelope = build_envelope(request);
    envelope.payload.is_none()
        && envelope.error
            == Some(RustError::Error(
                "Invalid common operations request".to_owned(),
            ))
}

#[test]
fn the_menu_offers_what_suits_the_gallery() {
    assert_eq!(
        effects(&menu(false, false)),
        vec![OfferRead, OfferDownload, OfferFavourite, PickAction]
    );
    assert_eq!(
        effects(&menu(true, true)),
        vec![
            OfferRead,
            OfferDelete,
            OfferUnfavourite,
            OfferMove,
            PickAction
        ]
    );
    assert_eq!(
        effects(&menu(true, false)),
        vec![
            OfferRead,
            OfferDelete,
            OfferFavourite,
            OfferMove,
            PickAction
        ]
    );
    assert_eq!(
        effects(&menu(false, true)),
        vec![OfferRead, OfferDownload, OfferUnfavourite, PickAction]
    );
}

#[test]
fn each_pick_starts_its_step() {
    assert_eq!(effects(&request(ReadPicked)), vec![RecordVisit, OpenReader]);
    assert_eq!(effects(&request(DownloadPicked)), vec![StartDownload]);
    assert_eq!(effects(&request(DeletePicked)), vec![RemoveDownload]);
    assert_eq!(effects(&request(FavouritePicked)), vec![AddFavourite]);
    assert_eq!(effects(&request(UnfavouritePicked)), vec![RemoveFavourite]);
    assert_eq!(effects(&request(MovePicked)), vec![MoveDownload]);
}

#[test]
fn a_favourite_change_says_whether_it_worked() {
    assert_eq!(effects(&changed(true, false)), vec![SayFavourited]);
    assert_eq!(effects(&changed(true, true)), vec![SayFavouriteFailed]);
    assert_eq!(effects(&changed(false, false)), vec![SayUnfavourited]);
    assert_eq!(effects(&changed(false, true)), vec![SayUnfavouriteFailed]);
}

#[test]
fn a_download_asks_for_notifications_then_resumes_or_labels() {
    assert_eq!(
        effects(&OperationsRequest {
            notifications: true,
            ..request(DownloadRequested)
        }),
        vec![AskNotifications, SortEntries]
    );
    assert_eq!(effects(&request(DownloadRequested)), vec![SortEntries]);
    assert_eq!(
        effects(&sorted(true, true)),
        vec![ResumeExisting, CheckLabel]
    );
    assert_eq!(
        effects(&sorted(true, false)),
        vec![ResumeExisting, SayAdded]
    );
    assert_eq!(effects(&sorted(false, true)), vec![CheckLabel]);
    assert_eq!(effects(&sorted(false, false)), vec![SayAdded]);
}

#[test]
fn new_galleries_start_in_the_label_decided_or_picked() {
    assert_eq!(
        effects(&checked(true, true)),
        vec![StartWithDefault, SayAdded]
    );
    assert_eq!(
        effects(&checked(true, false)),
        vec![StartUnlabelled, SayAdded]
    );
    assert_eq!(effects(&checked(false, false)), vec![AskLabel]);
    assert_eq!(
        effects(&OperationsRequest {
            remember: true,
            ..request(LabelPicked)
        }),
        vec![StartWithPicked, RememberLabel, SayAdded]
    );
    assert_eq!(
        effects(&request(LabelPicked)),
        vec![StartWithPicked, ForgetLabel, SayAdded]
    );
}

#[test]
fn a_favourite_asks_only_when_told_to() {
    assert_eq!(effects(&favourite(false, false)), vec![ApplyChosen]);
    assert_eq!(effects(&favourite(true, false)), vec![AskSlot, ApplyPicked]);
    assert_eq!(
        effects(&favourite(true, true)),
        vec![FetchNote, AskSlot, ApplyPicked]
    );
}

#[test]
fn a_removal_confirms_then_remembers_the_box() {
    assert_eq!(effects(&request(RemoveRequested)), vec![ConfirmRemove]);
    assert_eq!(
        effects(&confirmed(false, false)),
        vec![RememberRemoveFiles, DeleteDownload]
    );
    assert_eq!(
        effects(&confirmed(true, false)),
        vec![RememberRemoveFiles, DeleteRange]
    );
    assert_eq!(
        effects(&confirmed(true, true)),
        vec![RememberRemoveFiles, DeleteRange, DeleteFiles]
    );
}

#[test]
fn a_move_changes_only_listed_downloads() {
    assert_eq!(effects(&request(MoveRequested)), vec![PickLabel]);
    assert_eq!(effects(&chosen(false, true)), vec![ChangeLabel]);
    assert_eq!(effects(&chosen(false, false)), Vec::new());
    assert_eq!(effects(&chosen(true, false)), vec![ChangeLabel]);
}

#[test]
fn a_request_carries_only_the_facts_its_step_reads() {
    assert!(rejected(&OperationsRequest {
        version: 2,
        ..request(ReadPicked)
    }));
    for fact in [
        OperationsRequest {
            downloaded: true,
            ..request(ReadPicked)
        },
        OperationsRequest {
            favorited: true,
            ..request(FavouritePicked)
        },
        OperationsRequest {
            adding: true,
            ..request(MenuOpened)
        },
        OperationsRequest {
            failed: true,
            ..request(LabelPicked)
        },
        OperationsRequest {
            notifications: true,
            ..request(EntriesSorted)
        },
        OperationsRequest {
            existing: true,
            ..request(DownloadRequested)
        },
        OperationsRequest {
            added: true,
            ..request(LabelChecked)
        },
        OperationsRequest {
            direct: true,
            ..request(LabelPicked)
        },
        checked(false, true),
        OperationsRequest {
            remember: true,
            ..request(LabelChecked)
        },
        OperationsRequest {
            chooser: true,
            ..request(FavouritePicked)
        },
        favourite(false, true),
        OperationsRequest {
            range: true,
            ..request(RemoveRequested)
        },
        confirmed(false, true),
        OperationsRequest {
            remove_files: true,
            ..chosen(true, false)
        },
        chosen(true, true),
        OperationsRequest {
            found: true,
            ..confirmed(false, false)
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
fn wire_cases() -> Vec<(&'static str, OperationsRequest)> {
    vec![
        ("menuPlain", menu(false, false)),
        ("menuKept", menu(true, true)),
        ("menuDownloaded", menu(true, false)),
        ("menuFavorited", menu(false, true)),
        ("readPicked", request(ReadPicked)),
        ("downloadPicked", request(DownloadPicked)),
        ("deletePicked", request(DeletePicked)),
        ("favouritePicked", request(FavouritePicked)),
        ("unfavouritePicked", request(UnfavouritePicked)),
        ("movePicked", request(MovePicked)),
        ("favourited", changed(true, false)),
        ("favouriteFailed", changed(true, true)),
        ("unfavourited", changed(false, false)),
        ("unfavouriteFailed", changed(false, true)),
        (
            "downloadAsking",
            OperationsRequest {
                notifications: true,
                ..request(DownloadRequested)
            },
        ),
        ("downloadRequested", request(DownloadRequested)),
        ("sortedBoth", sorted(true, true)),
        ("sortedExisting", sorted(true, false)),
        ("sortedAdded", sorted(false, true)),
        ("sortedNone", sorted(false, false)),
        ("checkedDefault", checked(true, true)),
        ("checkedDirect", checked(true, false)),
        ("checkedAsk", checked(false, false)),
        (
            "pickedRemembered",
            OperationsRequest {
                remember: true,
                ..request(LabelPicked)
            },
        ),
        ("pickedForgotten", request(LabelPicked)),
        ("favouriteChosen", favourite(false, false)),
        ("favouriteChooser", favourite(true, false)),
        ("favouriteNote", favourite(true, true)),
        ("removeRequested", request(RemoveRequested)),
        ("confirmedOne", confirmed(false, false)),
        ("confirmedRange", confirmed(true, false)),
        ("confirmedFiles", confirmed(true, true)),
        ("moveRequested", request(MoveRequested)),
        ("chosenOne", chosen(false, true)),
        ("chosenGone", chosen(false, false)),
        ("chosenRange", chosen(true, false)),
        (
            "badVersion",
            OperationsRequest {
                version: 2,
                ..request(ReadPicked)
            },
        ),
        (
            "badFact",
            OperationsRequest {
                downloaded: true,
                ..request(ReadPicked)
            },
        ),
        ("badFiles", confirmed(false, true)),
    ]
}

#[test]
fn the_wire_table_is_the_rust_answer_to_each_kotlin_request() {
    let mut table = String::new();
    for (name, request) in wire_cases() {
        let request_cbor = serde_cbor::to_vec(&request).expect("encodes");
        assert_eq!(
            serde_cbor::from_slice::<OperationsRequest>(&request_cbor).expect("decodes"),
            request
        );
        let response = serde_cbor::to_vec(&build_envelope(&request)).expect("encodes");
        let _ = writeln!(table, "{name}\t{}\t{}", hex(&request_cbor), hex(&response));
    }
    let committed = include_str!("../../../test_data/common_operations_screen_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
