use super::{Action, Effect, Error, Page, State};

use Action::{
    BackupFailed, BackupTapped, ExportPicked, Exported, FavoritesLoaded, ImportPicked, Imported,
    LogDumped, LogPicked,
};
use Effect::{
    DumpLog, ExportDatabase, ImportDatabase, LoadFavorites, LoadNextFavorites, ShowBackupFailed,
    ShowBackupNothing, ShowBackupProgress, ShowBackupSucceeded, ShowExportFailed, ShowExported,
    ShowImportFailed, ShowImported, ShowLogDumpFailed, ShowLogDumped, StoreFavorites,
    WaitDownloadDelay,
};

fn page(count: i32, counts: &[i32], has_next: bool) -> Action {
    FavoritesLoaded(Page {
        count,
        counts: counts.to_vec(),
        has_next,
    })
}

const fn progress(received: i32, total: i32) -> Effect {
    ShowBackupProgress { received, total }
}

fn run(state: &mut State, action: Action) -> Vec<Effect> {
    state.update(action).expect("an accepted action")
}

fn backing_up() -> State {
    let mut state = State::new();
    assert_eq!(run(&mut state, BackupTapped), vec![LoadFavorites]);
    state
}

#[test]
fn a_picked_document_runs_its_step_and_none_runs_nothing() {
    let mut state = State::new();
    assert_eq!(run(&mut state, LogPicked { picked: true }), vec![DumpLog]);
    assert_eq!(
        run(&mut state, ExportPicked { picked: true }),
        vec![ExportDatabase]
    );
    assert_eq!(
        run(&mut state, ImportPicked { picked: true }),
        vec![ImportDatabase]
    );
    for action in [
        LogPicked { picked: false },
        ExportPicked { picked: false },
        ImportPicked { picked: false },
    ] {
        assert_eq!(run(&mut state, action), [] as [_; 0]);
    }
    assert_eq!(state, State::new());
}

#[test]
fn each_step_says_whether_it_worked() {
    let mut state = State::new();
    for (action, expected) in [
        (LogDumped { succeeded: true }, ShowLogDumped),
        (LogDumped { succeeded: false }, ShowLogDumpFailed),
        (Exported { succeeded: true }, ShowExported),
        (Exported { succeeded: false }, ShowExportFailed),
        (Imported { succeeded: true }, ShowImported),
        (Imported { succeeded: false }, ShowImportFailed),
    ] {
        assert_eq!(run(&mut state, action), vec![expected]);
    }
}

#[test]
fn a_backup_stores_each_page_and_counts_against_the_first_total() {
    let mut state = backing_up();
    assert!(state.backup_running());
    assert_eq!(
        run(&mut state, page(2, &[3, 2], true)),
        vec![
            StoreFavorites,
            progress(2, 5),
            WaitDownloadDelay,
            LoadNextFavorites,
        ]
    );
    // A later page's counts do not change the total.
    assert_eq!(
        run(&mut state, page(3, &[9, 9], false)),
        vec![StoreFavorites, progress(5, 5), ShowBackupSucceeded]
    );
    assert!(!state.backup_running());
}

#[test]
fn a_total_of_zero_is_taken_again_and_sums_wrap() {
    let mut state = backing_up();
    assert_eq!(run(&mut state, page(1, &[0, 0], true))[1], progress(1, 0));
    assert_eq!(
        run(&mut state, page(1, &[i32::MAX, 2], true))[1],
        progress(2, i32::MIN + 1)
    );
}

#[test]
fn an_empty_page_has_nothing_to_back_up_and_still_succeeds() {
    let mut state = backing_up();
    assert_eq!(
        run(&mut state, page(0, &[], true)),
        vec![ShowBackupNothing, ShowBackupSucceeded]
    );
    assert!(!state.backup_running());
}

#[test]
fn a_failed_backup_step_ends_the_backup() {
    let mut state = backing_up();
    assert_eq!(run(&mut state, BackupFailed), vec![ShowBackupFailed]);
    assert_eq!(state, State::new());
}

#[test]
fn a_page_without_a_backup_or_with_a_negative_count_is_refused() {
    assert_eq!(
        State::new().update(page(1, &[], false)),
        Err(Error::NoBackup)
    );
    assert_eq!(
        backing_up().update(page(-1, &[], false)),
        Err(Error::NegativeCount)
    );
    assert_eq!(
        Error::NoBackup.to_string(),
        "no favourites backup is running"
    );
    assert_eq!(
        Error::NegativeCount.to_string(),
        "a favourites page has a negative gallery count"
    );
}
