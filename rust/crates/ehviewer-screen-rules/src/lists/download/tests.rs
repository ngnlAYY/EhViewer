use super::{Action, Effect, plan};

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
    assert_eq!(plan(LocationTapped), vec![ClearDefaultDirectory]);
}

#[test]
fn a_kept_default_directory_warns_and_offers_a_reset_only_away_from_it() {
    assert_eq!(
        plan(cleared(true, false)),
        vec![WarnNotEmpty { reset: true }]
    );
    assert_eq!(
        plan(cleared(true, true)),
        vec![WarnNotEmpty { reset: false }]
    );
}

#[test]
fn otherwise_the_picker_opens() {
    assert_eq!(plan(cleared(false, false)), vec![PickDirectory]);
    assert_eq!(plan(cleared(false, true)), vec![PickDirectory]);
    assert_eq!(plan(NewLocationChosen), vec![PickDirectory]);
}

#[test]
fn the_warnings_other_button_resets_only_away_from_the_default() {
    assert_eq!(
        plan(WarningCancelled { at_default: false }),
        vec![ReleasePermissions, UseDefaultDirectory]
    );
    assert_eq!(plan(WarningCancelled { at_default: true }), [] as [_; 0]);
}

#[test]
fn without_a_picker_only_an_older_platform_uses_the_app_directory() {
    assert_eq!(
        plan(PickerMissing {
            old_platform: false
        }),
        vec![ShowCannotGetLocation]
    );
    assert_eq!(
        plan(PickerMissing { old_platform: true }),
        vec![RequestStoragePermission]
    );
    assert_eq!(
        plan(PermissionAnswered { granted: true }),
        vec![UseAppDirectory]
    );
    assert_eq!(
        plan(PermissionAnswered { granted: false }),
        vec![ShowCannotGetLocation]
    );
    assert_eq!(plan(AppDirectoryUsed { succeeded: true }), [] as [_; 0]);
    assert_eq!(
        plan(AppDirectoryUsed { succeeded: false }),
        vec![ShowCannotGetLocation]
    );
}

#[test]
fn a_picked_tree_becomes_the_location_or_says_it_is_unavailable() {
    assert_eq!(plan(TreePicked { picked: true }), vec![UseTree]);
    assert_eq!(plan(TreePicked { picked: false }), [] as [_; 0]);
    assert_eq!(plan(TreeUsed { succeeded: true }), [] as [_; 0]);
    assert_eq!(
        plan(TreeUsed { succeeded: false }),
        vec![ShowCannotGetLocation]
    );
}
