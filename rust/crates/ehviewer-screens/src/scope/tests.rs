use std::time::Duration;

use tokio::runtime::Handle;
use tokio::sync::oneshot;
use tokio::time::timeout;

use super::{Scope, Slot, wakes};

fn scope() -> Scope<u32> {
    Scope::new(Handle::current())
}

/// The next message that is not superseded, awaited as a host awaits it.
async fn next(scope: &mut Scope<u32>) -> u32 {
    let mut wakes = wakes();
    loop {
        if let Some(message) = scope.try_next() {
            return message;
        }
        wakes.changed().await.unwrap();
    }
}

#[tokio::test(start_paused = true)]
async fn a_result_arrives_as_a_message() {
    let mut scope = scope();
    let slot = Slot::default();
    scope.spawn(&slot, async { 7 });
    assert_eq!(next(&mut scope).await, 7);
    assert_eq!(scope.try_next(), None);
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
    assert_eq!(next(&mut scope).await, 2);
    let late = timeout(Duration::from_secs(1), next(&mut scope)).await;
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
async fn an_announced_wake_is_kept_for_every_waiter() {
    let (mut first, mut second) = (super::wakes(), super::wakes());
    super::wake();
    first.changed().await.unwrap();
    second.changed().await.unwrap();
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

#[tokio::test]
async fn committed_work_outlives_its_scope() {
    let (release, held) = tokio::sync::oneshot::channel::<()>();
    let (done, completed) = tokio::sync::oneshot::channel();
    let mut scope = Scope::new(tokio::runtime::Handle::current());
    scope.commit(async move {
        held.await.expect("released");
        done.send(()).expect("awaited");
    });
    drop(scope);
    release.send(()).expect("the work still waits");
    completed.await.expect("the work ran to its end");
}
