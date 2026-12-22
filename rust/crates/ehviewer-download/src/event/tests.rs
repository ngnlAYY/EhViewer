use ehviewer_spider::Fatal;

use super::{Event, Events};
use ehviewer_locks::Locked;

#[test]
fn every_subscriber_gets_the_events_after_it_subscribed() {
    let events = Events::default();
    let mut early = events.subscribe();
    events.emit(&Event::Fatal(Fatal::QuotaExceeded));
    let mut late = events.subscribe();
    events.emit(&Event::Fatal(Fatal::InsufficientGp));
    assert_eq!(
        early.try_recv().unwrap(),
        Event::Fatal(Fatal::QuotaExceeded)
    );
    assert_eq!(
        early.try_recv().unwrap(),
        Event::Fatal(Fatal::InsufficientGp)
    );
    assert_eq!(
        late.try_recv().unwrap(),
        Event::Fatal(Fatal::InsufficientGp)
    );
    assert!(late.try_recv().is_err());
}

#[test]
fn a_dropped_subscriber_is_forgotten() {
    let events = Events::default();
    let gone = events.subscribe();
    drop(gone);
    let mut kept = events.subscribe();
    events.emit(&Event::Fatal(Fatal::QuotaExceeded));
    assert_eq!(events.listeners.locked().len(), 1);
    assert!(kept.try_recv().is_ok());
}
