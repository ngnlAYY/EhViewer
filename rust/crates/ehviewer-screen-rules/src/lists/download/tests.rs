use super::{Action, Effect, update};

use Action::{
    AppDirectoryUsed, DefaultDirectoryCleared, LocationTapped, NewLocationChosen,
    PermissionAnswered, PickerMissing, TreePicked, TreeUsed, WarningCancelled,
};
use Effect::{
    ClearDefaultDirectory, PickDirectory, ReleasePermissions, RequestStoragePermission,
    ShowCannotGetLocation, UseAppDirectory, UseDefaultDirectory, UseTree, WarnNotEmpty,
};

const fn cleared(kept: bool, at_default: bool) -> Action {
    DefaultDirectoryCleared { kept, at_default }
}

#[test]
fn a_tap_removes_an_empty_default_directory_first() {
    assert_eq!(update(LocationTapped), vec![ClearDefaultDirectory]);
}

#[test]
fn a_kept_default_directory_warns_and_offers_a_reset_only_away_from_it() {
    assert_eq!(
        update(cleared(true, false)),
        vec![WarnNotEmpty { reset: true }]
    );
    assert_eq!(
        update(cleared(true, true)),
        vec![WarnNotEmpty { reset: false }]
    );
}

#[test]
fn otherwise_the_picker_opens() {
    assert_eq!(update(cleared(false, false)), vec![PickDirectory]);
    assert_eq!(update(cleared(false, true)), vec![PickDirectory]);
    assert_eq!(update(NewLocationChosen), vec![PickDirectory]);
}

#[test]
fn the_warnings_other_button_resets_only_away_from_the_default() {
    assert_eq!(
        update(WarningCancelled { at_default: false }),
        vec![ReleasePermissions, UseDefaultDirectory]
    );
    assert_eq!(update(WarningCancelled { at_default: true }), [] as [_; 0]);
}

#[test]
fn without_a_picker_only_an_older_platform_uses_the_app_directory() {
    assert_eq!(
        update(PickerMissing {
            old_platform: false
        }),
        vec![ShowCannotGetLocation]
    );
    assert_eq!(
        update(PickerMissing { old_platform: true }),
        vec![RequestStoragePermission]
    );
    assert_eq!(
        update(PermissionAnswered { granted: true }),
        vec![UseAppDirectory]
    );
    assert_eq!(
        update(PermissionAnswered { granted: false }),
        vec![ShowCannotGetLocation]
    );
    assert_eq!(update(AppDirectoryUsed { succeeded: true }), [] as [_; 0]);
    assert_eq!(
        update(AppDirectoryUsed { succeeded: false }),
        vec![ShowCannotGetLocation]
    );
}

#[test]
fn a_picked_tree_becomes_the_location_or_says_it_is_unavailable() {
    assert_eq!(update(TreePicked { picked: true }), vec![UseTree]);
    assert_eq!(update(TreePicked { picked: false }), [] as [_; 0]);
    assert_eq!(update(TreeUsed { succeeded: true }), [] as [_; 0]);
    assert_eq!(
        update(TreeUsed { succeeded: false }),
        vec![ShowCannotGetLocation]
    );
}
