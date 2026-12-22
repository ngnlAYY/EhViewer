//! The server as a client on a plain socket sees it.

use std::sync::Arc;
use std::time::Duration;

use ehviewer_testing::{Chunk, Reply, Server, closed_origin};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::{Barrier, Notify};

async fn connect(server: &Server, request: &str) -> TcpStream {
    let origin = server.origin();
    let mut stream = TcpStream::connect(origin.trim_start_matches("http://"))
        .await
        .unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    stream
}

/// Everything the server sends for `request`.
async fn exchange(server: &Server, request: String) -> String {
    let mut answer = String::new();
    connect(server, &request)
        .await
        .read_to_string(&mut answer)
        .await
        .unwrap();
    answer
}

fn get(target: &str) -> String {
    format!("GET {target} HTTP/1.1\r\nHost: test\r\n\r\n")
}

#[tokio::test]
async fn a_request_is_recorded_as_it_arrived() {
    let server = Server::start(|_| Reply::ok("fine").with("X-One", "1")).await;
    let answer = exchange(
        &server,
        "POST /a/b?page=2&x=y HTTP/1.1\r\nHost: test\r\nx-Case: Kept\r\nContent-Length: 4\r\n\r\nbody"
            .to_owned(),
    )
    .await;
    assert_eq!(
        answer,
        "HTTP/1.1 200 Reply\r\nContent-Length: 4\r\nConnection: close\r\nX-One: 1\r\n\r\nfine"
    );
    let requests = server.requests();
    let [request] = requests.as_slice() else {
        panic!("one request, not {}", requests.len());
    };
    assert_eq!(request.method, "POST");
    assert_eq!(request.path(), "/a/b");
    assert_eq!((request.query("page"), request.query("none")), (2, 0));
    assert_eq!(request.header("X-CASE"), Some("Kept"));
    assert_eq!(request.names_among(&["X-Case", "Host"]), ["Host", "x-Case"]);
    assert_eq!(request.body_text(), "body");
    assert_eq!(server.targets(), ["/a/b?page=2&x=y"]);
    assert_eq!(server.paths(), ["/a/b"]);
    assert_eq!(server.paths_handle()(), ["/a/b"]);
    assert_eq!(server.url("/c"), format!("{}/c", server.origin()));
}

#[tokio::test]
async fn a_test_waits_for_what_arrives() {
    let server = Server::start(|request| match request.path() {
        "/moved" => Reply::redirect("/there"),
        _ => Reply::status(404, "").after(Duration::from_millis(1)),
    })
    .await;
    let ((), moved) = tokio::join!(
        server.wait_under("/mo", 1),
        exchange(&server, get("/moved"))
    );
    assert!(moved.contains("302 Reply") && moved.contains("Location: /there"));
    let ((), missing) = tokio::join!(server.wait_hits("/x", 1), exchange(&server, get("/x?a=1")));
    assert!(missing.starts_with("HTTP/1.1 404"));
    server.wait_target("/x?a=1");
    assert_eq!((server.hits("/x"), server.hits("/x?a=1")), (1, 0));
    assert_eq!(server.under("/m").len(), 1);
}

#[tokio::test]
async fn replies_wait_for_their_gate_and_barrier() {
    let gate = Arc::new(Notify::new());
    let barrier = Arc::new(Barrier::new(2));
    let server = {
        let (gate, barrier) = (Arc::clone(&gate), Arc::clone(&barrier));
        Server::start(move |request| match request.path() {
            "/gate" => Reply::ok("open").gated(Arc::clone(&gate)).counted(),
            _ => Reply::ok("met")
                .with_barrier(Arc::clone(&barrier))
                .counted(),
        })
        .await
    };
    let (gated, first, second, ()) = tokio::join!(
        exchange(&server, get("/gate")),
        exchange(&server, get("/one")),
        exchange(&server, get("/two")),
        async {
            server.wait_under("/", 3).await;
            gate.notify_one();
        },
    );
    assert!(gated.ends_with("open"));
    assert!(first.ends_with("met") && second.ends_with("met"));
    assert!(server.peak() >= 2);
}

#[tokio::test]
async fn a_body_arrives_in_chunks_or_breaks_off() {
    let gate = Arc::new(Notify::new());
    gate.notify_one();
    let server = Server::start(move |request| match request.path() {
        "/chunks" => Reply::chunked(vec![
            Chunk::new("one").after(Duration::from_millis(1)),
            Chunk::new("three").gated(Arc::clone(&gate)),
        ]),
        "/short" => Reply::short("ab", 5, Duration::ZERO),
        "/stall" => Reply::ok("abcd").stalling_after(2),
        _ => Reply::raw("not http"),
    })
    .await;
    let chunks = exchange(&server, get("/chunks")).await;
    assert!(chunks.contains("Transfer-Encoding: chunked"));
    assert!(chunks.ends_with("\r\n\r\n3\r\none\r\n5\r\nthree\r\n0\r\n\r\n"));
    let short = exchange(&server, get("/short")).await;
    assert!(short.contains("Content-Length: 5") && short.ends_with("\r\n\r\nab"));
    assert_eq!(exchange(&server, get("/raw")).await, "not http");

    let mut stalled = connect(&server, &get("/stall")).await;
    let mut answer = Vec::new();
    while !answer.ends_with(b"\r\n\r\nab") {
        assert_ne!(stalled.read_buf(&mut answer).await.unwrap(), 0);
    }
    assert!(answer.windows(17).any(|part| part == b"Content-Length: 4"));
}

#[tokio::test]
async fn a_connection_that_ends_early_is_not_a_request() {
    let server = Server::start(|_| Reply::ok("")).await;
    let mut stream = connect(&server, "GET / HTTP/1.1\r\n").await;
    stream.shutdown().await.unwrap();
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).await.unwrap();
    assert_eq!(answer, b"");
    let mut cut = connect(&server, "POST / HTTP/1.1\r\nContent-Length: 9\r\n\r\nab").await;
    cut.shutdown().await.unwrap();
    cut.read_to_end(&mut answer).await.unwrap();
    assert_eq!(server.requests()[0].body_text(), "ab");
}

#[tokio::test]
async fn nobody_answers_at_the_closed_origin() {
    let origin = closed_origin();
    assert_eq!(origin, closed_origin());
    assert!(
        TcpStream::connect(origin.trim_start_matches("http://"))
            .await
            .is_err()
    );
}
