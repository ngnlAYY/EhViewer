use std::sync::Arc;
use std::time::Duration;

use ehviewer_http::{Config, Error};
use ehviewer_net::http_defaults::{CLIENT_TIMEOUTS, TRANSFER_TIMEOUTS};
use tokio::sync::Notify;

use crate::loopback::{Reply, Server};
use crate::support::{CHROME, get, timeouts, with_config};

const SHORT: Duration = Duration::from_millis(100);
const LONG: Duration = Duration::from_millis(700);

fn config(request: Option<u64>, connect: Option<u64>, read: Option<u64>) -> Config {
    let mut config = Config::new(CHROME);
    config.timeouts = timeouts(request, connect, read);
    config
}

#[test]
fn production_values_are_the_net_constants() {
    let config = Config::new(CHROME);
    assert_eq!(config.timeouts, CLIENT_TIMEOUTS);
    assert_eq!(config.timeouts.request_millis, Some(10_000));
    assert_eq!(config.timeouts.connect_millis, None);
    assert_eq!(config.timeouts.socket_millis, None);
    assert_eq!(config.transfer_timeouts, TRANSFER_TIMEOUTS);
}

#[tokio::test]
async fn a_slow_response_runs_into_the_request_timeout() {
    let gate = Arc::new(Notify::new());
    let server_gate = Arc::clone(&gate);
    let server = Server::start(move |_| Reply::ok("late").gated(Arc::clone(&server_gate))).await;
    let (transport, _) = with_config(config(Some(50), None, None));
    let error = transport.send(&get(&server.url("/"), true), None).await;
    assert!(matches!(error, Err(Error::Timeout)), "{error:?}");
    gate.notify_one();
}

#[tokio::test]
async fn the_request_timeout_covers_the_body() {
    let server = Server::start(|_| Reply::Chunked {
        headers: Vec::new(),
        chunks: vec![(Duration::ZERO, b"head".to_vec()), (LONG, b"tail".to_vec())],
    })
    .await;
    let (transport, _) = with_config(config(Some(100), None, None));
    let error = transport.fetch(&get(&server.url("/"), true), None).await;
    assert!(matches!(error, Err(Error::Timeout)), "{error:?}");
}

#[tokio::test]
async fn the_head_does_not_wait_for_a_slow_body() {
    let gate = Arc::new(Notify::new());
    let server_gate = Arc::clone(&gate);
    let server = Server::start(move |_| Reply::ChunkedGated {
        headers: Vec::new(),
        first: b"head".to_vec(),
        gate: Arc::clone(&server_gate),
        rest: b"tail".to_vec(),
    })
    .await;
    let (transport, _) = with_config(config(Some(1_000), None, None));
    let plan = get(&server.url("/"), true);
    let head = transport.send_head(&plan, None).await.unwrap();
    assert_eq!(head.status, 200);
    gate.notify_one();
}

#[tokio::test]
async fn the_request_timeout_covers_the_head() {
    let gate = Arc::new(Notify::new());
    let server_gate = Arc::clone(&gate);
    let server = Server::start(move |_| Reply::ok("late").gated(Arc::clone(&server_gate))).await;
    let (transport, _) = with_config(config(Some(50), None, None));
    let error = transport
        .send_head(&get(&server.url("/"), true), None)
        .await;
    assert!(matches!(error, Err(Error::Timeout)), "{error:?}");
    gate.notify_one();
}

#[tokio::test]
async fn the_request_timeout_covers_every_redirect() {
    let server = Server::start(|request| match request.path() {
        "/end" => Reply::ok("end"),
        path => Reply::redirect(302, &format!("{path}x")).after(Duration::from_millis(80)),
    })
    .await;
    let (transport, _) = with_config(config(Some(200), None, None));
    let error = transport.send(&get(&server.url("/a"), true), None).await;
    assert!(matches!(error, Err(Error::Timeout)), "{error:?}");
    assert!(server.requests().len() < 20);
}

#[tokio::test]
async fn a_stalled_read_is_a_timeout_when_the_read_timeout_is_set() {
    let server = Server::start(|_| Reply::Short {
        sent: b"abc".to_vec(),
        announced: 10,
        pause: LONG,
    })
    .await;
    let (transport, _) = with_config(config(None, Some(1_000), Some(100)));
    let error = transport.send(&get(&server.url("/"), true), None).await;
    assert!(matches!(error, Err(Error::Timeout)), "{error:?}");
}

#[tokio::test]
async fn no_timeout_waits_for_a_slow_response() {
    let server = Server::start(|_| Reply::ok("late").after(SHORT)).await;
    let (transport, _) = with_config(config(None, None, None));
    let response = transport
        .send(&get(&server.url("/"), true), None)
        .await
        .unwrap();
    assert_eq!(response.text(), "late");
}
