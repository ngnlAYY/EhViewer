use super::{Action, Effect, LabelStart, Moving, Placement, Removal, update};

use Action::{
    DeletePicked, DownloadPicked, DownloadRequested, EntriesSorted, FavouriteChanged,
    FavouritePicked, FavouriteRequested, LabelChecked, LabelChosen, LabelPicked, MenuOpened,
    MovePicked, MoveRequested, ReadPicked, RemovalConfirmed, RemoveRequested, UnfavouritePicked,
};
use Effect::{
    AddFavourite, ApplyChosen, ApplyPicked, AskLabel, AskNotifications, AskSlot, ChangeLabel,
    CheckLabel, ConfirmRemove, DeleteDownload, DeleteFiles, DeleteRange, FetchNote, ForgetLabel,
    MoveDownload, OfferDelete, OfferDownload, OfferFavourite, OfferMove, OfferRead,
    OfferUnfavourite, OpenReader, PickAction, PickLabel, RecordVisit, RememberLabel,
    RememberRemoveFiles, RemoveDownload, RemoveFavourite, ResumeExisting, SayAdded,
    SayFavouriteFailed, SayFavourited, SayUnfavouriteFailed, SayUnfavourited, SortEntries,
    StartDownload, StartUnlabelled, StartWithDefault, StartWithPicked,
};

const fn menu(downloaded: bool, favorited: bool) -> Action {
    MenuOpened {
        downloaded,
        favorited,
    }
}

const fn sorted(existing: bool, added: bool) -> Action {
    EntriesSorted { existing, added }
}

#[test]
fn the_menu_offers_what_suits_the_gallery() {
    assert_eq!(
        update(menu(false, false)),
        vec![OfferRead, OfferDownload, OfferFavourite, PickAction]
    );
    assert_eq!(
        update(menu(true, true)),
        vec![
            OfferRead,
            OfferDelete,
            OfferUnfavourite,
            OfferMove,
            PickAction
        ]
    );
    assert_eq!(
        update(menu(true, false)),
        vec![
            OfferRead,
            OfferDelete,
            OfferFavourite,
            OfferMove,
            PickAction
        ]
    );
    assert_eq!(
        update(menu(false, true)),
        vec![OfferRead, OfferDownload, OfferUnfavourite, PickAction]
    );
}

#[test]
fn each_pick_starts_its_step() {
    assert_eq!(update(ReadPicked), vec![RecordVisit, OpenReader]);
    assert_eq!(update(DownloadPicked), vec![StartDownload]);
    assert_eq!(update(DeletePicked), vec![RemoveDownload]);
    assert_eq!(update(FavouritePicked), vec![AddFavourite]);
    assert_eq!(update(UnfavouritePicked), vec![RemoveFavourite]);
    assert_eq!(update(MovePicked), vec![MoveDownload]);
}

#[test]
fn a_favourite_change_says_whether_it_worked() {
    let changed = |adding, failed| update(FavouriteChanged { adding, failed });
    assert_eq!(changed(true, false), vec![SayFavourited]);
    assert_eq!(changed(true, true), vec![SayFavouriteFailed]);
    assert_eq!(changed(false, false), vec![SayUnfavourited]);
    assert_eq!(changed(false, true), vec![SayUnfavouriteFailed]);
}

#[test]
fn a_download_asks_for_notifications_then_resumes_or_labels() {
    assert_eq!(
        update(DownloadRequested {
            notifications: true
        }),
        vec![AskNotifications, SortEntries]
    );
    assert_eq!(
        update(DownloadRequested {
            notifications: false
        }),
        vec![SortEntries]
    );
    assert_eq!(update(sorted(true, true)), vec![ResumeExisting, CheckLabel]);
    assert_eq!(update(sorted(true, false)), vec![ResumeExisting, SayAdded]);
    assert_eq!(update(sorted(false, true)), vec![CheckLabel]);
    assert_eq!(update(sorted(false, false)), vec![SayAdded]);
}

#[test]
fn new_galleries_start_in_the_label_decided_or_picked() {
    assert_eq!(
        update(LabelChecked(LabelStart::Default)),
        vec![StartWithDefault, SayAdded]
    );
    assert_eq!(
        update(LabelChecked(LabelStart::Unlabelled)),
        vec![StartUnlabelled, SayAdded]
    );
    assert_eq!(update(LabelChecked(LabelStart::Ask)), vec![AskLabel]);
    assert_eq!(
        update(LabelPicked { remember: true }),
        vec![StartWithPicked, RememberLabel, SayAdded]
    );
    assert_eq!(
        update(LabelPicked { remember: false }),
        vec![StartWithPicked, ForgetLabel, SayAdded]
    );
}

#[test]
fn a_favourite_asks_only_when_told_to() {
    let requested = |placement| update(FavouriteRequested(placement));
    assert_eq!(requested(Placement::Decided), vec![ApplyChosen]);
    assert_eq!(
        requested(Placement::Ask { fetch_note: false }),
        vec![AskSlot, ApplyPicked]
    );
    assert_eq!(
        requested(Placement::Ask { fetch_note: true }),
        vec![FetchNote, AskSlot, ApplyPicked]
    );
}

#[test]
fn a_removal_confirms_then_remembers_the_box() {
    assert_eq!(update(RemoveRequested), vec![ConfirmRemove]);
    assert_eq!(
        update(RemovalConfirmed(Removal::One)),
        vec![RememberRemoveFiles, DeleteDownload]
    );
    assert_eq!(
        update(RemovalConfirmed(Removal::Range {
            remove_files: false
        })),
        vec![RememberRemoveFiles, DeleteRange]
    );
    assert_eq!(
        update(RemovalConfirmed(Removal::Range { remove_files: true })),
        vec![RememberRemoveFiles, DeleteRange, DeleteFiles]
    );
}

#[test]
fn a_move_changes_only_listed_downloads() {
    assert_eq!(update(MoveRequested), vec![PickLabel]);
    assert_eq!(
        update(LabelChosen(Moving::One { found: true })),
        vec![ChangeLabel]
    );
    assert_eq!(
        update(LabelChosen(Moving::One { found: false })),
        Vec::new()
    );
    assert_eq!(update(LabelChosen(Moving::Range)), vec![ChangeLabel]);
}
