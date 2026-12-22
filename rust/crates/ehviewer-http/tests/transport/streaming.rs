use std::time::Duration;

use ehviewer_http::{Config, CookieJar, Error};
use ehviewer_testing::{Chunk, Reply, Server};

use crate::support::{CHROME, get, timeouts, with_config};

fn slow_chunks() -> Reply {
    let chunks =
        ["one", "two", "three"].map(|text| Chunk::new(text).after(Duration::from_millis(120)));
    Reply::chunked(chunks.to_vec()).with("Set-Cookie", "k=v")
}

#[tokio::test]
async fn a_stream_has_no_timeout_while_a_page_read_does() {
    let server = Server::start(|_| slow_chunks()).await;
    let mut config = Config::new(CHROME);
    config.timeouts = timeouts(Some(150), None, None);
    let (transport, _) = with_config(config);
    let plan = get(&server.url("/"), true);
    assert!(matches!(
        transport.send(&plan, None).await,
        Err(Error::Timeout)
    ));

    let mut download = transport.stream(&plan, None).await.unwrap();
    assert_eq!(download.status, 200);
    assert_eq!(download.content_length(), None);
    let mut chunks = Vec::new();
    while let Some(chunk) = download.chunk().await.unwrap() {
        chunks.push(String::from_utf8(chunk.to_vec()).unwrap());
    }
    assert_eq!(chunks, ["one", "two", "three"]);
}

#[tokio::test]
async fn a_stream_follows_redirects_and_keeps_cookies() {
    let server = Server::start(|request| match request.path() {
        "/a" => Reply::redirect("/b").with("Set-Cookie", "k=v"),
        _ => Reply::ok("0123456789").with("X-Kind", "file"),
    })
    .await;
    let (transport, jar) = with_config(Config::new(CHROME));
    let mut download = transport
        .stream(&get(&server.url("/a"), true), None)
        .await
        .unwrap();
    assert_eq!(download.url.path(), "/b");
    assert_eq!(download.headers.get("x-kind").as_deref(), Some("file"));
    assert_eq!(download.content_length(), Some(10));
    assert_eq!(
        download.chunk().await.unwrap().unwrap().as_ref(),
        b"0123456789"
    );
    assert_eq!(download.chunk().await.unwrap(), None);
    assert_eq!(server.requests()[1].header("Cookie"), Some("k=v"));
    assert_eq!(
        jar.stored(&server.url("/").parse().unwrap()).as_deref(),
        Some("k=v")
    );
}

#[tokio::test]
async fn a_transfer_timeout_bounds_the_whole_stream() {
    let server = Server::start(|_| slow_chunks()).await;
    let mut config = Config::new(CHROME);
    config.transfer_timeout = Some(Duration::from_millis(200));
    let (transport, _) = with_config(config);
    let mut download = transport
        .stream(&get(&server.url("/"), true), None)
        .await
        .unwrap();
    let mut outcome = Ok(None);
    for _ in 0..4 {
        outcome = download.chunk().await;
        if outcome.is_err() {
            break;
        }
    }
    assert!(matches!(outcome, Err(Error::Timeout)), "{outcome:?}");
}

#[tokio::test]
async fn an_announced_length_that_cannot_be_allocated_is_too_large() {
    let announced = usize::MAX / 2;
    let server = Server::start(move |_| Reply::short("abc", announced, Duration::ZERO)).await;
    let (transport, _) = with_config(Config::new(CHROME));
    let mut download = transport
        .stream(&get(&server.url("/"), true), None)
        .await
        .unwrap();
    assert!(matches!(
        download.collect(usize::MAX).await,
        Err(Error::BodyTooLarge { limit: usize::MAX })
    ));
}
