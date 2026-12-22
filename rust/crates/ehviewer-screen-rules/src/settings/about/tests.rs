use super::{Action, Effect, update};

use Action::{CheckFinished, CheckTapped, Failed, UpdateConfirmed};
use Effect::{
    BackupDatabase, CheckForUpdate, ConfirmUpdate, DownloadUpdate, InstallUpdate, ShowFailed,
    ShowLatest,
};

#[test]
fn the_row_checks_whatever_the_interval() {
    assert_eq!(update(CheckTapped), vec![CheckForUpdate]);
}

#[test]
fn a_found_release_is_offered_and_otherwise_the_app_is_up_to_date() {
    assert_eq!(update(CheckFinished { found: true }), vec![ConfirmUpdate]);
    assert_eq!(update(CheckFinished { found: false }), vec![ShowLatest]);
}

#[test]
fn an_accepted_release_is_backed_up_only_when_asked_then_downloaded_and_installed() {
    assert_eq!(
        update(UpdateConfirmed { backup: true }),
        vec![BackupDatabase, DownloadUpdate, InstallUpdate]
    );
    assert_eq!(
        update(UpdateConfirmed { backup: false }),
        vec![DownloadUpdate, InstallUpdate]
    );
}

#[test]
fn a_failure_shows_the_failure() {
    assert_eq!(update(Failed), vec![ShowFailed]);
}
