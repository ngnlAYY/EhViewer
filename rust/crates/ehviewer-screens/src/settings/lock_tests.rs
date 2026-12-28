use std::sync::Arc;

use ehviewer_domain::settings::catalog;
use ehviewer_effects::event::{Event, Ticket};
use ehviewer_effects::request::Request;

use super::Lock;
use super::support::context;
use crate::navigator::{Answer, Command, Model, Saved};
use crate::testing::Host;

const MINUTE: i64 = 60_000_000_000;

fn authenticated(succeeded: bool) -> Answer {
    Answer::Event(Event::Authenticated {
        ticket: Ticket::new(0),
        succeeded,
    })
}

/// A host whose device can authenticate.
fn secured() -> Arc<Host> {
    let host = Host::new();
    host.effects.set_authentication_supported(true);
    host
}

fn request(tag: u64) -> Command {
    Command::Platform {
        request: Request::Authenticate {
            title: "Unlock".to_owned(),
        },
        tag,
    }
}

fn to_back(tag: u64) -> Command {
    Command::Platform {
        request: Request::MoveTaskToBack,
        tag,
    }
}

#[tokio::test(start_paused = true)]
async fn the_lock_starts_closed_when_the_setting_is_on_and_asks_when_focused() {
    let host = secured();
    host.configuration.put_flag(catalog::SECURITY, true);
    let mut lock = Lock::new(&context(&host), 0);
    assert!(lock.locked());
    lock.window_focused("Unlock".to_owned());
    lock.window_focused("Unlock".to_owned());
    assert_eq!(lock.pump(), [request(0)]);
    lock.answered(0, authenticated(true));
    assert!(!lock.locked());
    assert_eq!(lock.pump(), [] as [_; 0]);
    assert_eq!(lock.saved(), Saved::Blank);
}

#[tokio::test(start_paused = true)]
async fn a_failed_authentication_sends_the_application_back_once_and_asks_again() {
    let host = secured();
    host.configuration.put_flag(catalog::SECURITY, true);
    let mut lock = Lock::new(&context(&host), 0);
    lock.window_focused("Unlock".to_owned());
    lock.pump();
    lock.answered(0, authenticated(false));
    assert!(lock.locked());
    assert_eq!(lock.pump(), [to_back(1)]);
    lock.answered(1, Answer::Done);
    assert_eq!(lock.pump(), [] as [_; 0]);
    assert!(lock.locked());

    lock.window_focused("Unlock".to_owned());
    assert_eq!(lock.pump(), [request(2)]);
    lock.answered(2, Answer::Done);
    assert_eq!(lock.pump(), [to_back(3)]);
}

#[tokio::test(start_paused = true)]
async fn only_the_answer_to_the_prompt_opens_the_lock() {
    let host = secured();
    host.configuration.put_flag(catalog::SECURITY, true);
    let mut lock = Lock::new(&context(&host), 0);
    lock.window_focused("Unlock".to_owned());
    lock.pump();
    lock.answered(5, authenticated(true));
    assert!(lock.locked());
    lock.answered(0, authenticated(true));
    assert!(!lock.locked());
    lock.answered(0, authenticated(false));
    assert!(!lock.locked());
    assert_eq!(lock.pump(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn the_lock_closes_after_the_delay_away_and_not_before() {
    let host = secured();
    let mut lock = Lock::new(&context(&host), 0);
    assert!(!lock.locked());
    host.configuration.put_flag(catalog::SECURITY, true);
    host.configuration.put_number(catalog::SECURITY_DELAY, 2);
    lock.paused(10 * MINUTE);
    lock.resumed(12 * MINUTE);
    assert!(!lock.locked());
    lock.resumed(12 * MINUTE + 1);
    assert!(lock.locked());
}

#[tokio::test(start_paused = true)]
async fn the_lock_asks_at_each_resume_whether_the_device_can_authenticate() {
    let host = Host::new();
    host.configuration.put_flag(catalog::SECURITY, true);
    let mut lock = Lock::new(&context(&host), 0);
    assert!(!lock.locked());
    host.effects.set_authentication_supported(true);
    lock.resumed(MINUTE);
    assert!(lock.locked());
    lock.window_focused("Unlock".to_owned());
    lock.pump();

    host.effects.set_authentication_supported(false);
    lock.resumed(2 * MINUTE);
    assert!(!lock.locked());
    lock.answered(0, authenticated(false));
    assert_eq!(lock.pump(), [] as [_; 0]);

    // The prompt that was out does not keep the next one from starting.
    host.effects.set_authentication_supported(true);
    lock.resumed(3 * MINUTE);
    lock.window_focused("Unlock".to_owned());
    assert_eq!(lock.pump(), [request(1)]);
}

#[tokio::test(start_paused = true)]
async fn a_query_without_an_answer_keeps_the_lock_as_it_is() {
    let host = Host::new();
    host.configuration.put_flag(catalog::SECURITY, true);
    host.effects.set_authentication_supported(None);
    let mut lock = Lock::new(&context(&host), 0);
    assert!(lock.locked());
    lock.window_focused("Unlock".to_owned());
    lock.pump();

    // The closed lock stays closed, and the prompt that is out still opens it.
    lock.resumed(MINUTE);
    assert!(lock.locked());
    lock.answered(0, authenticated(true));
    assert!(!lock.locked());

    // An open lock closes after the delay as it does otherwise.
    lock.paused(MINUTE);
    lock.resumed(MINUTE);
    assert!(!lock.locked());
    lock.resumed(MINUTE + 1);
    assert!(lock.locked());
}
