use ehviewer_screens::navigator::{SavedEntry, SavedStack, Target};

use super::{ProgressScreen, ProgressSnapshot};
use crate::ffi::probe::Rig;
use crate::ffi::tests::{ready, until};

/// A shell whose stack is the home list under a progress screen of the given link, and the handle of
/// its entry.
fn opened(gid: i64, token: &str, locales: &[&str]) -> (Rig, std::sync::Arc<ProgressScreen>) {
    let stack = SavedStack {
        version: 1,
        entries: [
            Target::HomePage,
            Target::Progress {
                gid,
                page_token: token.to_owned(),
                page_index: 3,
            },
        ]
        .into_iter()
        .map(|destination| SavedEntry {
            id: None,
            destination,
            saved: None,
        })
        .collect(),
    };
    let rig = Rig::restored(false, locales, Some(stack));
    let snapshot = until(&rig.shell, &rig.notices, ready);
    let screen = ProgressScreen::open(&rig.shell, snapshot.stack.last().unwrap().id);
    (rig, screen)
}

#[test]
fn a_broken_link_shows_the_error_in_the_locale_and_a_tap_checks_it_again() {
    let (_rig, screen) = opened(-1, "0123456789", &[]);
    assert_eq!(
        screen.snapshot(),
        Some(ProgressSnapshot {
            error: Some("Something wrong happened".to_owned())
        })
    );
    screen.retry();
    assert_eq!(
        screen.snapshot().unwrap().error.as_deref(),
        Some("Something wrong happened")
    );
}

#[test]
fn the_error_follows_the_shells_locale() {
    let (_rig, screen) = opened(2_000_000, "invalid", &["zh-CN"]);
    let error = screen.snapshot().unwrap().error.unwrap();
    assert_ne!(error, "Something wrong happened");
    assert_ne!(error, "");
}

#[test]
fn a_valid_link_fails_with_the_sites_error_when_the_site_is_unreachable() {
    let (rig, screen) = opened(2_000_000, "0123456789", &[]);
    rig.wait(|| screen.snapshot().unwrap().error.is_some());
    let error = screen.snapshot().unwrap().error.unwrap();
    assert_ne!(error.trim(), "");
    screen.retry();
    rig.wait(|| screen.snapshot().unwrap().error.is_some());
}
