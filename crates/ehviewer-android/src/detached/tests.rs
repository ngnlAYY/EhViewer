use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tokio::sync::oneshot;

use super::*;

#[tokio::test]
async fn the_caller_waits_for_the_work() {
    let done = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&done);
    run_to_completion(async move {
        tokio::task::yield_now().await;
        flag.store(true, Ordering::SeqCst);
    })
    .await;
    assert!(done.load(Ordering::SeqCst));
}

#[tokio::test]
async fn a_dropped_caller_does_not_stop_the_work() {
    let (release, released) = oneshot::channel::<()>();
    let (finished, finish) = oneshot::channel::<()>();
    let waiting = tokio::spawn(run_to_completion(async move {
        let _ = released.await;
        let _ = finished.send(());
    }));
    tokio::task::yield_now().await;
    waiting.abort();
    assert!(waiting.await.unwrap_err().is_cancelled());
    release.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), finish)
        .await
        .expect("the work finishes")
        .expect("the work reports");
}

#[tokio::test]
async fn a_panic_of_the_work_reaches_the_caller() {
    let caller = tokio::spawn(run_to_completion(async { panic!("work failed") }));
    let error = caller.await.unwrap_err();
    assert!(error.is_panic());
    let message = error.into_panic();
    assert_eq!(message.downcast_ref::<&str>(), Some(&"work failed"));
}
