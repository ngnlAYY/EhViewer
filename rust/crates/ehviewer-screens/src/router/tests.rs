use ehviewer_effects::event::{Event, Ticket, channel};

use super::{Routed, Router};
use crate::navigator::EntryId;

fn answered(number: u64) -> Event {
    Event::PermissionAnswered {
        ticket: Ticket::new(number),
        granted: true,
    }
}

#[test]
fn an_answer_goes_to_the_screen_that_asked() {
    let (sink, events) = channel();
    let mut router = Router::new(events);
    router.register(Ticket::new(1), EntryId::new(10), 5);
    router.register(Ticket::new(2), EntryId::new(11), 6);
    assert_eq!(router.waiting(), 2);
    sink.send(answered(2));
    sink.send(answered(1));
    assert_eq!(
        router.drain(),
        vec![
            Routed {
                owner: EntryId::new(11),
                tag: 6,
                event: answered(2)
            },
            Routed {
                owner: EntryId::new(10),
                tag: 5,
                event: answered(1)
            },
        ]
    );
    assert_eq!(router.waiting(), 0);
}

#[test]
fn answers_of_a_screen_that_left_or_nobody_asked_for_are_dropped() {
    let (sink, events) = channel();
    let mut router = Router::new(events);
    router.register(Ticket::new(1), EntryId::new(10), 5);
    router.register(Ticket::new(2), EntryId::new(11), 6);
    router.forget(EntryId::new(10));
    sink.send(answered(1));
    sink.send(answered(9));
    assert_eq!(router.drain(), [] as [_; 0]);
    sink.send(answered(2));
    assert_eq!(router.drain().len(), 1);
    sink.send(answered(2));
    assert_eq!(router.drain(), [] as [_; 0]);
}
