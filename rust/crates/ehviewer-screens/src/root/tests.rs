use ehviewer_domain::screen::shell::destination::Screen;
use ehviewer_effects::event::{Event, Ticket};
use ehviewer_effects::port::Error;
use ehviewer_effects::request::{Permission, Request};

use super::{NOTIFICATIONS_TAG, Notifications, Root, SignInGate, drawer_screen};
use crate::navigator::Answer;

#[test]
fn the_gate_is_closed_until_the_session_signs_in() {
    let mut root = Root::new(true);
    assert_eq!(root.gate(), SignInGate::Closed);
    assert!(root.signed_in());
    assert_eq!(root.gate(), SignInGate::Open);
    assert!(!root.signed_in());
    assert_eq!(Root::new(false).gate(), SignInGate::Open);
}

#[test]
fn the_lists_the_favourites_the_history_and_the_downloads_use_the_drawer() {
    for screen in [
        Screen::HomePage,
        Screen::Subscription,
        Screen::Whatshot,
        Screen::Toplist,
        Screen::GalleryList,
        Screen::Favourites,
        Screen::History,
        Screen::Downloads,
    ] {
        assert!(drawer_screen(screen), "{screen:?}");
    }
    for screen in [
        Screen::SignIn,
        Screen::Settings,
        Screen::GalleryDetail,
        Screen::Reader,
    ] {
        assert!(!drawer_screen(screen), "{screen:?}");
    }
}

#[test]
fn the_permission_is_asked_once_and_the_answer_is_kept() {
    let mut root = Root::new(false);
    assert_eq!(root.notifications(), Notifications::NotAsked);
    assert_eq!(
        root.ask_notifications(true),
        Some(Request::RequestPermission(Permission::Notifications))
    );
    assert_eq!(root.notifications(), Notifications::Asking);
    assert_eq!(root.ask_notifications(true), None);
    let granted = Answer::Event(Event::PermissionAnswered {
        ticket: Ticket::new(1),
        granted: true,
    });
    root.answered(NOTIFICATIONS_TAG, &granted);
    assert_eq!(root.notifications(), Notifications::Granted);
    assert_eq!(root.ask_notifications(true), None);
}

#[test]
fn a_refusal_can_be_asked_again_and_a_platform_without_the_question_grants() {
    let mut root = Root::new(false);
    root.ask_notifications(true);
    root.answered(NOTIFICATIONS_TAG, &Answer::Failed(Error::Failed));
    assert_eq!(root.notifications(), Notifications::Denied);
    assert!(root.ask_notifications(true).is_some());
    let refused = Answer::Event(Event::PermissionAnswered {
        ticket: Ticket::new(2),
        granted: false,
    });
    root.answered(NOTIFICATIONS_TAG, &refused);
    assert_eq!(root.notifications(), Notifications::Denied);
    root.answered(NOTIFICATIONS_TAG, &Answer::Done);
    assert_eq!(root.notifications(), Notifications::Denied);
    root.answered(7, &Answer::Done);
    assert_eq!(root.notifications(), Notifications::Denied);

    let mut old = Root::new(false);
    assert_eq!(old.ask_notifications(false), None);
    assert_eq!(old.notifications(), Notifications::Granted);
    let mut done = Root::new(false);
    done.ask_notifications(true);
    done.answered(NOTIFICATIONS_TAG, &Answer::Done);
    assert_eq!(done.notifications(), Notifications::Granted);
}

#[test]
fn the_url_prompt_holds_its_text_until_it_closes() {
    let mut root = Root::new(false);
    assert_eq!(root.url_prompt(), None);
    root.prompt("https://example.org/x".to_owned());
    assert_eq!(root.url_prompt(), Some("https://example.org/x"));
    root.close_prompt();
    assert_eq!(root.url_prompt(), None);
}
