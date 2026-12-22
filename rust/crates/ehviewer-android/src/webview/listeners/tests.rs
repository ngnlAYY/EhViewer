use std::sync::Mutex;

use super::*;

fn collecting() -> (Sink, Arc<Mutex<Vec<Event>>>) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink: Sink = {
        let events = Arc::clone(&events);
        Arc::new(move |event| events.lock().unwrap().push(event))
    };
    (sink, events)
}

#[test]
fn an_event_reaches_the_sink_of_its_token() {
    let listeners = Listeners::default();
    let (first, first_events) = collecting();
    let (second, second_events) = collecting();
    let first_token = listeners.add(first);
    let second_token = listeners.add(second);
    assert_ne!(first_token, second_token);
    assert!(listeners.report(second_token, Event::History { can_go_back: true }));
    assert!(first_events.lock().unwrap().is_empty());
    assert_eq!(
        *second_events.lock().unwrap(),
        [Event::History { can_go_back: true }]
    );
}

#[test]
fn a_removed_token_drops_its_events() {
    let listeners = Listeners::new();
    let (sink, events) = collecting();
    let token = listeners.add(sink);
    listeners.remove(token);
    assert!(!listeners.report(token, Event::History { can_go_back: true }));
    assert!(!listeners.report(99, Event::History { can_go_back: true }));
    assert!(events.lock().unwrap().is_empty());
}

#[test]
fn a_sink_may_remove_itself_while_it_receives() {
    let listeners = Arc::new(Listeners::new());
    let token = Arc::new(Mutex::new(0));
    let sink: Sink = {
        let listeners = Arc::clone(&listeners);
        let token = Arc::clone(&token);
        Arc::new(move |_| listeners.remove(*token.lock().unwrap()))
    };
    *token.lock().unwrap() = listeners.add(sink);
    let token = *token.lock().unwrap();
    assert!(listeners.report(token, Event::History { can_go_back: false }));
    assert!(!listeners.report(token, Event::History { can_go_back: false }));
}
