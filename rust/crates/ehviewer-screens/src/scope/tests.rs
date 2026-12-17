use std::time::Duration;

use tokio::runtime::Handle;
use tokio::sync::oneshot;
use tokio::time::timeout;

use super::{Scope, Slot};

fn scope() -> Scope<u32> {
    Scope::new(Handle::current())
}

#[tokio::test(start_paused = true)]
async fn a_result_arrives_as_a_message() {
    let mut scope = scope();
    let slot = Slot::default();
    scope.spawn(&slot, async { 7 });
    assert_eq!(scope.next().await, 7);
    assert_eq!(scope.try_next(), None);
    assert_eq!(scope.running(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_superseded_request_never_arrives() {
    let mut scope = scope();
    let slot = Slot::default();
    let (open, gate) = oneshot::channel::<()>();
    let old = scope.spawn(&slot, async move {
        gate.await.unwrap();
        1
    });
    let new = scope.spawn(&slot, async { 2 });
    assert!(!slot.accepts(old));
    assert!(slot.accepts(new));
    open.send(()).unwrap();
    assert_eq!(scope.next().await, 2);
    let late = timeout(Duration::from_secs(1), scope.next()).await;
    assert!(late.is_err());
    assert_eq!(scope.try_next(), None);
}

#[tokio::test(start_paused = true)]
async fn invalidating_a_slot_drops_the_result_in_flight() {
    let mut scope = scope();
    let slot = Slot::default();
    scope.spawn(&slot, async { 1 });
    slot.invalidate();
    tokio::task::yield_now().await;
    assert_eq!(scope.try_next(), None);
}

#[tokio::test(start_paused = true)]
async fn cancelling_aborts_the_work_and_drops_unread_results() {
    let mut scope = scope();
    let slot = Slot::default();
    let (_keep, gate) = oneshot::channel::<()>();
    scope.spawn(&slot, async move {
        let _ = gate.await;
        1
    });
    let done = Slot::default();
    scope.spawn(&done, async { 2 });
    tokio::task::yield_now().await;
    scope.cancel();
    tokio::task::yield_now().await;
    assert_eq!(scope.try_next(), None);
    assert!(timeout(Duration::from_secs(1), scope.next()).await.is_err());
}

#[tokio::test(start_paused = true)]
async fn finishing_aborts_the_work_and_hands_over_every_unread_result() {
    let mut scope = scope();
    let slot = Slot::default();
    let (_keep, gate) = oneshot::channel::<()>();
    scope.spawn(&Slot::default(), async move {
        let _ = gate.await;
        1
    });
    scope.spawn(&slot, async { 2 });
    scope.spawn(&slot, async { 3 });
    tokio::task::yield_now().await;
    assert_eq!(scope.finish(), [2, 3]);
    assert_eq!(scope.finish(), Vec::<u32>::new());
    assert_eq!(scope.try_next(), None);
}

#[tokio::test(start_paused = true)]
async fn dropping_the_scope_drops_the_work() {
    let (keep, gate) = oneshot::channel::<()>();
    let mut scope = scope();
    scope.spawn(&Slot::default(), async move {
        let _ = gate.await;
        1
    });
    tokio::task::yield_now().await;
    drop(scope);
    tokio::task::yield_now().await;
    assert!(keep.is_closed());
}
