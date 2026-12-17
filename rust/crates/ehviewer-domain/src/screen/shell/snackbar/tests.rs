use super::{Duration, Message, Owner, Queue, Snackbar};

fn plain(text: &str) -> Snackbar {
    Snackbar::plain(Message::Tip(text.to_owned()))
}

#[test]
fn a_plain_snackbar_is_short_and_one_with_an_action_stays() {
    let plain = Snackbar::plain(Message::NoNetwork);
    assert!(!plain.action && !plain.dismiss_action);
    assert_eq!(plain.duration, Duration::Short);
    let action = Snackbar::with_action(Message::ClipboardGalleryUrl);
    assert!(action.action && action.dismiss_action);
    assert_eq!(action.duration, Duration::Indefinite);
}

#[test]
fn the_first_snackbar_shows_and_the_rest_wait_in_order() {
    let mut queue = Queue::default();
    assert_eq!(queue.showing(), None);
    assert_eq!(queue.push(Owner::Tip, plain("a")), Some(plain("a")));
    assert_eq!(queue.push(Owner::Startup, plain("b")), None);
    assert_eq!(queue.showing(), Some(&plain("a")));
    assert_eq!(queue.finish(), Some((Owner::Tip, Some(plain("b")))));
    assert_eq!(queue.finish(), Some((Owner::Startup, None)));
    assert_eq!(queue.finish(), None);
}

#[test]
fn removing_an_owner_reports_whether_the_showing_snackbar_went() {
    let mut queue = Queue::default();
    queue.push(Owner::Tip, plain("a"));
    queue.push(Owner::Metered, plain("b"));
    queue.push(Owner::Tip, plain("c"));
    let removal = queue.remove(Owner::Metered);
    assert!(!removal.showing_removed && removal.next.is_none());
    let removal = queue.remove(Owner::Tip);
    assert!(removal.showing_removed);
    assert_eq!(removal.next, None);
    assert_eq!(queue.showing(), None);
    queue.push(Owner::Startup, plain("d"));
    queue.push(Owner::Tip, plain("e"));
    let removal = queue.remove(Owner::Startup);
    assert_eq!(removal.next, Some(plain("e")));
}
