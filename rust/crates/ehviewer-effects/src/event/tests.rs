use std::sync::atomic::{AtomicUsize, Ordering};

use super::{Event, Ticket, Tickets, channel};
use crate::request::Uri;

#[test]
fn tickets_are_distinct_and_numbered_in_order() {
    let tickets = Tickets::default();
    let first = tickets.next();
    let second = tickets.next();
    assert_ne!(first, second);
    assert_eq!(first.number(), 0);
    assert_eq!(second, Ticket::new(1));
}

#[test]
fn every_event_names_its_ticket() {
    let ticket = Ticket::new(7);
    for event in [
        Event::Picked { ticket, uri: None },
        Event::PermissionAnswered {
            ticket,
            granted: true,
        },
        Event::Authenticated {
            ticket,
            succeeded: false,
        },
        Event::Unavailable { ticket },
    ] {
        assert_eq!(event.ticket(), ticket);
    }
}

#[test]
fn events_arrive_in_order() {
    let (sink, mut events) = channel();
    assert_eq!(events.try_recv(), None);
    let first = Event::Picked {
        ticket: Ticket::new(1),
        uri: Some(Uri::new("content://tree")),
    };
    let second = Event::Unavailable {
        ticket: Ticket::new(2),
    };
    sink.send(first.clone());
    sink.clone().send(second.clone());
    assert_eq!(events.try_recv(), Some(first));
    assert_eq!(events.try_recv(), Some(second));
}

#[test]
fn a_registered_wake_is_called_for_every_later_event() {
    static WOKEN: AtomicUsize = AtomicUsize::new(0);
    let (sink, mut events) = channel();
    let event = Event::Unavailable {
        ticket: Ticket::new(1),
    };
    sink.send(event.clone());
    events.on_send(|| {
        WOKEN.fetch_add(1, Ordering::SeqCst);
    });
    sink.send(event.clone());
    sink.clone().send(event);
    assert_eq!(WOKEN.load(Ordering::SeqCst), 2);
    assert!(events.try_recv().is_some());
}

#[test]
fn a_dropped_receiver_ends_the_sending() {
    let (sink, events) = channel();
    assert!(!sink.is_closed());
    drop(events);
    assert!(sink.is_closed());
    sink.send(Event::Unavailable {
        ticket: Ticket::new(0),
    });
}

#[tokio::test(flavor = "current_thread")]
async fn receiving_waits_and_ends_with_the_sinks() {
    let (sink, mut events) = channel();
    let event = Event::PermissionAnswered {
        ticket: Ticket::new(3),
        granted: false,
    };
    sink.send(event.clone());
    drop(sink);
    assert_eq!(events.recv().await, Some(event));
    assert_eq!(events.recv().await, None);
}
