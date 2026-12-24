use std::sync::Arc;

use super::{Outcome, Progress, Update, VersionCheck};
use crate::env::{CheckScope, CheckStep, Failure};
use crate::navigator::{Context, EntryId};
use crate::testing::{Host, VersionCall, settle};
use crate::view::Changes;

fn check(host: &Arc<Host>) -> VersionCheck {
    VersionCheck::new(&Context {
        id: EntryId::new(1),
        env: host.clone(),
        changes: Changes::new(),
    })
}

fn step(done: usize, total: usize, refused: usize, newer: usize) -> CheckStep {
    CheckStep {
        done,
        total,
        refused,
        newer,
    }
}

async fn pumped(check: &mut VersionCheck) -> Option<Outcome> {
    settle().await;
    match check.pump()? {
        Update::Step => None,
        Update::Over(outcome) => Some(outcome),
    }
}

#[tokio::test(start_paused = true)]
async fn the_steps_move_the_progress_and_the_end_counts_the_described_galleries() {
    let host = Host::new();
    let steps = host.versions.expect_check();
    let mut check = check(&host);
    assert!(check.pump().is_none());

    check.start(CheckScope::History);
    assert_eq!(check.progress(), None);
    settle().await;
    assert!(check.pump().is_none());

    steps.send(Ok(step(0, 30, 0, 0))).unwrap();
    assert_eq!(pumped(&mut check).await, None);
    assert_eq!(check.progress(), Some(Progress { done: 0, total: 30 }));
    steps.send(Ok(step(25, 30, 2, 3))).unwrap();
    assert_eq!(pumped(&mut check).await, None);
    assert_eq!(
        check.progress(),
        Some(Progress {
            done: 25,
            total: 30
        })
    );
    steps.send(Ok(step(30, 30, 4, 5))).unwrap();
    assert_eq!(pumped(&mut check).await, None);
    drop(steps);
    assert_eq!(
        pumped(&mut check).await,
        Some(Outcome::Found {
            newer: 5,
            checked: 26
        })
    );
    assert_eq!(check.progress(), None);
    assert!(check.pump().is_none());
    assert_eq!(
        host.versions.calls(),
        [VersionCall::Check(CheckScope::History)]
    );
}

#[tokio::test(start_paused = true)]
async fn a_check_of_nothing_ends_with_nothing_checked() {
    let host = Host::new();
    drop(host.versions.expect_check());
    let mut check = check(&host);
    check.start(CheckScope::Galleries(Vec::new()));
    assert_eq!(
        pumped(&mut check).await,
        Some(Outcome::Found {
            newer: 0,
            checked: 0
        })
    );
}

#[tokio::test(start_paused = true)]
async fn a_failure_ends_the_check_and_another_can_start() {
    let host = Host::new();
    let first = host.versions.expect_check();
    let second = host.versions.expect_check();
    let mut check = check(&host);
    check.start(CheckScope::History);
    first.send(Ok(step(1, 2, 0, 1))).unwrap();
    pumped(&mut check).await;
    first.send(Err(Failure::new("offline"))).unwrap();
    assert_eq!(
        pumped(&mut check).await,
        Some(Outcome::Failed(Failure::new("offline")))
    );
    assert_eq!(check.progress(), None);
    settle().await;
    assert!(first.is_closed());

    check.start(CheckScope::LocalFavorites);
    drop(second);
    assert_eq!(
        pumped(&mut check).await,
        Some(Outcome::Found {
            newer: 0,
            checked: 0
        })
    );
}

#[tokio::test(start_paused = true)]
async fn a_second_start_while_a_check_runs_is_ignored() {
    let host = Host::new();
    let steps = host.versions.expect_check();
    let mut check = check(&host);
    check.start(CheckScope::History);
    check.start(CheckScope::LocalFavorites);
    steps.send(Ok(step(1, 2, 0, 0))).unwrap();
    pumped(&mut check).await;
    check.start(CheckScope::LocalFavorites);
    assert_eq!(check.progress(), Some(Progress { done: 1, total: 2 }));
    assert_eq!(
        host.versions.calls(),
        [VersionCall::Check(CheckScope::History)]
    );
}

#[tokio::test(start_paused = true)]
async fn a_cancelled_check_is_aborted_and_nothing_of_it_arrives() {
    let host = Host::new();
    let waiting = host.versions.expect_check();
    let answered = host.versions.expect_check();
    let next = host.versions.expect_check();
    let mut check = check(&host);

    // While a step is being waited for.
    check.start(CheckScope::History);
    settle().await;
    assert!(!waiting.is_closed());
    check.cancel();
    settle().await;
    assert!(waiting.is_closed());
    assert!(check.pump().is_none());

    // With a step that arrived and was not taken.
    check.start(CheckScope::History);
    answered.send(Ok(step(1, 2, 0, 1))).unwrap();
    settle().await;
    check.cancel();
    assert!(check.pump().is_none());
    assert_eq!(check.progress(), None);

    check.start(CheckScope::LocalFavorites);
    assert!(check.pump().is_none());
    assert_eq!(check.progress(), None);
    settle().await;
    assert!(answered.is_closed());
    assert!(!next.is_closed());
}

#[tokio::test(start_paused = true)]
async fn dropping_the_check_of_a_left_screen_aborts_it() {
    let host = Host::new();
    let steps = host.versions.expect_check();
    let mut check = check(&host);
    check.start(CheckScope::History);
    settle().await;
    drop(check);
    settle().await;
    assert!(steps.is_closed());
}
