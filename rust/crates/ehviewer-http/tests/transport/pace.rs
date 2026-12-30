use std::sync::Arc;
use std::time::Duration;

use ehviewer_http::Config;
use ehviewer_http::pace::{PacedBody, Stopped, Timing};
use ehviewer_testing::{Chunk, Reply, Server};
use tokio::sync::Notify;

use crate::support::{CHROME, get, with_config};

fn quick() -> Timing {
    Timing {
        connect: Duration::from_secs(5),
        speed_window: Duration::from_millis(100),
        speed_sample: Duration::from_millis(50),
    }
}

fn trickle() -> Reply {
    Reply::chunked(vec![
        Chunk::new([1; 64]),
        Chunk::new([2; 64]).after(Duration::from_millis(600)),
    ])
}

async fn drain(body: &mut PacedBody) -> Result<usize, Stopped> {
    let mut total = 0;
    while let Some(chunk) = body.chunk().await? {
        total += chunk.len();
    }
    Ok(total)
}

#[tokio::test]
async fn a_body_is_drained_and_counted() {
    let server = Server::start(|_| Reply::ok("0123456789")).await;
    let (transport, _) = with_config(Config::new(CHROME));
    let plan = get(&server.url("/file"), true);
    let mut body = PacedBody::open(&transport, &plan, None, &Timing::default(), 0)
        .await
        .unwrap();
    assert_eq!(body.url().path(), "/file");
    assert_eq!(body.content_length(), Some(10));
    assert_eq!(drain(&mut body).await.unwrap(), 10);
    assert_eq!(body.received(), 10);
}

#[tokio::test]
async fn a_slow_body_fails_only_under_a_minimum_speed() {
    let server = Server::start(|_| trickle()).await;
    let (transport, _) = with_config(Config::new(CHROME));
    let plan = get(&server.url("/"), true);
    let mut any = PacedBody::open(&transport, &plan, None, &quick(), 0)
        .await
        .unwrap();
    assert_eq!(drain(&mut any).await.unwrap(), 128);
    let mut fast = PacedBody::open(&transport, &plan, None, &quick(), 1_000_000)
        .await
        .unwrap();
    assert!(matches!(drain(&mut fast).await, Err(Stopped::LowSpeed)));
}

#[tokio::test]
async fn a_failing_status_and_a_missed_connect_clock_stop_the_transfer() {
    let server = Server::start(|_| Reply::status(404, "")).await;
    let (transport, _) = with_config(Config::new(CHROME));
    let plan = get(&server.url("/"), false);
    let failed = PacedBody::open(&transport, &plan, None, &Timing::default(), 0).await;
    assert!(matches!(failed, Err(Stopped::Status(404))));
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let silent = format!("http://{}/", listener.local_addr().unwrap());
    let mut timing = quick();
    timing.connect = Duration::from_millis(100);
    let plan = get(&silent, false);
    let failed = PacedBody::open(&transport, &plan, None, &timing, 0).await;
    assert!(matches!(failed, Err(Stopped::ConnectTimeout)));
}

#[tokio::test]
async fn a_body_that_never_starts_is_too_slow() {
    let gate = Arc::new(Notify::new());
    let server_gate = Arc::clone(&gate);
    let server = Server::start(move |_| {
        Reply::chunked(vec![Chunk::new("never").gated(Arc::clone(&server_gate))])
    })
    .await;
    let (transport, _) = with_config(Config::new(CHROME));
    let plan = get(&server.url("/"), true);
    let mut timing = quick();
    timing.connect = Duration::from_millis(300);
    let mut body = PacedBody::open(&transport, &plan, None, &timing, 1)
        .await
        .unwrap();
    let stopped = tokio::time::timeout(Duration::from_secs(20), body.chunk()).await;
    assert!(matches!(stopped, Ok(Err(Stopped::LowSpeed))), "{stopped:?}");
    gate.notify_one();
}

#[tokio::test]
async fn a_body_of_very_many_chunks_passes_with_and_without_a_minimum_speed() {
    let server = Server::start(|_| {
        Reply::chunked((0..70_000).map(|_| Chunk::new([1; 1])).collect::<Vec<_>>())
    })
    .await;
    let (transport, _) = with_config(Config::new(CHROME));
    let plan = get(&server.url("/"), true);
    let timing = Timing {
        speed_window: Duration::from_secs(3600),
        ..Timing::default()
    };
    for min_speed in [0, 1] {
        let mut body = PacedBody::open(&transport, &plan, None, &timing, min_speed)
            .await
            .unwrap();
        assert_eq!(drain(&mut body).await.unwrap(), 70_000, "{min_speed}");
    }
}
