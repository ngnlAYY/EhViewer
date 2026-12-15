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

fn request() -> Command {
    Command::Platform {
        request: Request::Authenticate {
            title: "Unlock".to_owned(),
        },
        tag: 0,
    }
}

#[tokio::test(start_paused = true)]
async fn the_lock_starts_closed_when_the_setting_is_on_and_asks_when_focused() {
    let host = Host::new();
    host.configuration.put_flag(catalog::SECURITY, true);
    let mut lock = Lock::new(&context(&host), "Unlock".to_owned(), 0);
    assert!(lock.locked());
    lock.window_focused();
    lock.window_focused();
    assert_eq!(lock.pump(), [request()]);
    lock.answered(0, authenticated(true));
    assert!(!lock.locked());
    assert!(!lock.take_failure());
    assert_eq!(lock.saved(), Saved::Blank);
}

#[tokio::test(start_paused = true)]
async fn a_failed_authentication_is_reported_once_and_asks_again() {
    let host = Host::new();
    host.configuration.put_flag(catalog::SECURITY, true);
    let mut lock = Lock::new(&context(&host), "Unlock".to_owned(), 0);
    lock.window_focused();
    lock.pump();
    lock.answered(0, authenticated(false));
    assert!(lock.locked());
    assert!(lock.take_failure());
    assert!(!lock.take_failure());

    lock.window_focused();
    assert_eq!(
        lock.pump(),
        [Command::Platform {
            request: Request::Authenticate {
                title: "Unlock".to_owned()
            },
            tag: 1
        }]
    );
    lock.answered(1, Answer::Done);
    assert!(lock.take_failure());
}

#[tokio::test(start_paused = true)]
async fn the_lock_closes_after_the_delay_away_and_not_before() {
    let host = Host::new();
    let mut lock = Lock::new(&context(&host), "Unlock".to_owned(), 0);
    assert!(!lock.locked());
    host.configuration.put_flag(catalog::SECURITY, true);
    host.configuration.put_number(catalog::SECURITY_DELAY, 2);
    lock.paused(10 * MINUTE);
    lock.resumed(12 * MINUTE);
    assert!(!lock.locked());
    lock.resumed(12 * MINUTE + 1);
    assert!(lock.locked());
}
