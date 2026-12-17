//! One load per key, cancellation and memory pressure.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use ehviewer_thumbnail::loader::Origin;
use ehviewer_thumbnail::request::Request;
use tokio::sync::{Barrier, Notify};

use crate::rig::{Rig, fixture};
use crate::server::Reply;

fn immediate() -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    let png = fixture("page.png");
    move |_| Reply::ok(&png)
}

#[tokio::test]
async fn concurrent_requests_of_a_key_fetch_once_and_the_others_join_the_result() {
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
    let mut origins = Vec::new();
    for task in tasks {
        origins.push(task.await.unwrap().origin);
    }
    assert_eq!(rig.server.hits("/ab/cd/page.png"), 1);
    assert_eq!(
        origins
            .iter()
            .filter(|origin| **origin == Origin::Network)
            .count(),
        1
    );
    assert_eq!(
        origins
            .iter()
            .filter(|origin| **origin == Origin::Memory)
            .count(),
        4
    );
}

#[tokio::test]
async fn a_joined_result_still_crossfades() {
    let gate = Arc::new(Notify::new());
    let server_gate = Arc::clone(&gate);
    let png = fixture("page.png");
    let rig = Arc::new(Rig::new(move |_| Reply::ok(&png).gated(Arc::clone(&server_gate))).await);
    let request = Request::gallery("ab/cd/page.png", false, None);
    let leader = {
        let (rig, request) = (Arc::clone(&rig), request.clone());
        tokio::spawn(async move { rig.thumbnails.load(&request).await.unwrap() })
    };
    rig.server.wait_hits("/ab/cd/page.png", 1).await;
    let joined = {
        let (rig, request) = (Arc::clone(&rig), request.clone());
        tokio::spawn(async move { rig.thumbnails.load(&request).await.unwrap() })
    };
    tokio::task::yield_now().await;
    gate.notify_one();
    let joined = joined.await.unwrap();
    leader.await.unwrap();
    assert_eq!(joined.origin, Origin::Memory);
    assert_eq!(joined.crossfade_millis, Some(300));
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
    assert!(loaded.image.is_some());
    assert_eq!(rig.server.hits("/ab/cd/page.png"), 2);
}

#[tokio::test]
async fn requests_without_a_memory_key_do_not_wait_for_each_other() {
    let barrier = Arc::new(Barrier::new(3));
    let png = fixture("page.png");
    let rig = Arc::new(Rig::new(move |_| Reply::ok(&png).with_barrier(Arc::clone(&barrier))).await);
    let mut tasks = Vec::new();
    for _ in 0..3 {
        let rig = Arc::clone(&rig);
        tasks.push(tokio::spawn(async move {
            let mut request = Request::url("https://avatar.test/me.png");
            request.memory_policy = ehviewer_thumbnail::request::CachePolicy::DISABLED;
            request.disk_policy = ehviewer_thumbnail::request::CachePolicy::DISABLED;
            rig.thumbnails.load(&request).await.unwrap()
        }));
    }
    for task in tasks {
        task.await.unwrap();
    }
    assert_eq!(rig.server.hits("/me.png"), 3);
}

#[tokio::test]
async fn memory_pressure_trims_or_clears_the_memory_cache() {
    let rig = Rig::new(immediate()).await;
    for name in ["a", "b", "c", "d"] {
        rig.thumbnails
            .load(&Request::gallery(&format!("{name}/page.png"), false, None))
            .await
            .unwrap();
    }
    let size = rig.thumbnails.memory_size();
    assert_eq!(size, 4 * 32 * 48 * 4);
    for level in [5, 20, 39] {
        rig.thumbnails.trim_memory(level);
        assert_eq!(rig.thumbnails.memory_size(), size);
    }
    rig.thumbnails.trim_memory(15);
    assert_eq!(rig.thumbnails.memory_size(), size / 2);
    rig.thumbnails.trim_memory(40);
    assert_eq!(rig.thumbnails.memory_size(), 0);
}

#[tokio::test]
async fn running_low_in_the_foreground_halves_the_cache() {
    let rig = Rig::new(immediate()).await;
    for name in ["a", "b"] {
        rig.thumbnails
            .load(&Request::gallery(&format!("{name}/page.png"), false, None))
            .await
            .unwrap();
    }
    rig.thumbnails.trim_memory(10);
    assert_eq!(rig.thumbnails.memory_size(), 32 * 48 * 4);
}
