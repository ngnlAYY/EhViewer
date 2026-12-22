//! One fetch per disk key and cancellation.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use ehviewer_testing::Reply;
use ehviewer_thumbnail::request::Request;
use tokio::sync::{Barrier, Notify};

use crate::rig::{Rig, fixture};

#[tokio::test]
async fn concurrent_requests_of_a_key_fetch_once_and_the_others_read_the_answer() {
    let gate = Arc::new(Notify::new());
    let server_gate = Arc::clone(&gate);
    let png = fixture("page.png");
    let rig = Arc::new(Rig::new(move |_| Reply::ok(&png).gated(Arc::clone(&server_gate))).await);
    let request = Request::gallery("ab/cd/page.png", false, None);
    let mut tasks = Vec::new();
    for _ in 0..5 {
        let (rig, request) = (Arc::clone(&rig), request.clone());
        tasks.push(tokio::spawn(async move {
            rig.thumbnails.load(&request).await.unwrap()
        }));
    }
    rig.server.wait_hits("/ab/cd/page.png", 1).await;
    tokio::task::yield_now().await;
    gate.notify_one();
    for task in tasks {
        assert!(task.await.unwrap().is_some());
    }
    assert_eq!(rig.server.hits("/ab/cd/page.png"), 1);
}

#[tokio::test]
async fn different_keys_load_in_parallel() {
    let barrier = Arc::new(Barrier::new(3));
    let png = fixture("page.png");
    let rig = Arc::new(Rig::new(move |_| Reply::ok(&png).with_barrier(Arc::clone(&barrier))).await);
    let mut tasks = Vec::new();
    for name in ["a", "b", "c"] {
        let rig = Arc::clone(&rig);
        tasks.push(tokio::spawn(async move {
            rig.thumbnails
                .load(&Request::gallery(&format!("{name}/page.png"), false, None))
                .await
                .unwrap()
        }));
    }
    for task in tasks {
        task.await.unwrap();
    }
}

#[tokio::test]
async fn a_cancelled_load_hands_its_turn_to_the_next() {
    let gate = Arc::new(Notify::new());
    let server_gate = Arc::clone(&gate);
    let hits = Arc::new(AtomicUsize::new(0));
    let png = fixture("page.png");
    let rig = Arc::new(
        Rig::new(move |_| {
            let reply = Reply::ok(&png);
            if hits.fetch_add(1, Ordering::SeqCst) == 0 {
                reply.gated(Arc::clone(&server_gate))
            } else {
                reply
            }
        })
        .await,
    );
    let request = Request::gallery("ab/cd/page.png", false, None);
    let cancelled = {
        let (rig, request) = (Arc::clone(&rig), request.clone());
        tokio::spawn(async move { rig.thumbnails.load(&request).await })
    };
    rig.server.wait_hits("/ab/cd/page.png", 1).await;
    cancelled.abort();
    assert!(cancelled.await.unwrap_err().is_cancelled());
    let loaded = rig.thumbnails.load(&request).await.unwrap();
    assert!(loaded.is_some());
    assert_eq!(rig.server.hits("/ab/cd/page.png"), 2);
}
