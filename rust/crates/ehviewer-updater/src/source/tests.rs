use ehviewer_testing::{Reply, Server as Loopback};

use super::*;
use crate::testing::engine;

fn endpoint(server: &Loopback) -> Endpoint {
    Endpoint::at(server.url("/repos/owner/name/"))
}

#[test]
fn the_github_endpoint_is_the_repository_api() {
    let endpoint = Endpoint::github("owner/name");
    assert_eq!(endpoint.api, "https://api.github.com/repos/owner/name");
    assert_eq!(Endpoint::at("http://x/y///").api, "http://x/y");
}

#[test]
fn the_token_is_never_printed() {
    let endpoint = Endpoint::at("http://x").with_token("s3cret");
    assert!(!format!("{endpoint:?}").contains("s3cret"));
    assert!(format!("{endpoint:?}").contains("<redacted>"));
    assert!(endpoint.credentials().is_some());
    assert!(Endpoint::at("http://x").credentials().is_none());
}

#[test]
fn urls_encode_the_values_the_server_chose() {
    let endpoint = Endpoint::at("http://x/r");
    assert_eq!(
        endpoint.workflow_url("main"),
        "http://x/r/actions/workflows/ci.yml/runs?branch=main&event=push&status=success&per_page=1"
    );
    assert!(
        endpoint
            .workflow_url("a/b&c d")
            .contains("branch=a%2Fb%26c%20d&event")
    );
    assert_eq!(
        endpoint.comparison_url("abc1234", "x/y"),
        "http://x/r/compare/abc1234...x%2Fy"
    );
}

#[tokio::test]
async fn each_response_is_read_from_its_path() {
    let loopback = Loopback::start(|request| Reply::ok(request.target.clone())).await;
    let engine = engine();
    let endpoint = endpoint(&loopback);
    let server = Server {
        engine: &engine,
        endpoint: &endpoint,
    };
    assert_eq!(server.repository().await.unwrap(), "/repos/owner/name");
    assert_eq!(
        server.release().await.unwrap(),
        "/repos/owner/name/releases/latest"
    );
    assert_eq!(
        server.workflow("main").await.unwrap(),
        "/repos/owner/name/actions/workflows/ci.yml/runs?branch=main&event=push&status=success&per_page=1"
    );
    assert_eq!(
        server.comparison("abc", "def").await.unwrap(),
        "/repos/owner/name/compare/abc...def"
    );
    assert_eq!(
        server.artifacts(&loopback.url("/run/7")).await.unwrap(),
        "/run/7"
    );
}

#[tokio::test]
async fn the_token_travels_as_a_bearer_header() {
    let loopback = Loopback::start(|_| Reply::ok("{}")).await;
    let engine = engine();
    let with = endpoint(&loopback).with_token("t0ken");
    let without = endpoint(&loopback);
    for endpoint in [&with, &without] {
        Server {
            engine: &engine,
            endpoint,
        }
        .repository()
        .await
        .unwrap();
    }
    let requests = loopback.requests();
    assert_eq!(requests[0].header("Authorization"), Some("Bearer t0ken"));
    assert_eq!(requests[1].header("Authorization"), None);
}

#[tokio::test]
async fn a_failing_status_and_an_oversized_body_are_errors() {
    let loopback = Loopback::start(|request| match request.target.as_str() {
        "/repos/owner/name" => Reply::status(404, "missing"),
        _ => Reply::ok(vec![b'x'; MAX_JSON + 1]),
    })
    .await;
    let engine = engine();
    let endpoint = endpoint(&loopback);
    let server = Server {
        engine: &engine,
        endpoint: &endpoint,
    };
    assert!(matches!(server.repository().await, Err(Error::Status(404))));
    assert!(matches!(server.release().await, Err(Error::TooLarge)));
}

#[tokio::test]
async fn a_body_of_the_limit_is_read_with_replacement_characters() {
    let loopback = Loopback::start(|request| {
        if request.target.ends_with("latest") {
            Reply::ok(vec![b'x'; MAX_JSON])
        } else {
            Reply::ok([b'a', 0xff, b'b'])
        }
    })
    .await;
    let engine = engine();
    let endpoint = endpoint(&loopback);
    let server = Server {
        engine: &engine,
        endpoint: &endpoint,
    };
    assert_eq!(server.release().await.unwrap().len(), MAX_JSON);
    assert_eq!(server.repository().await.unwrap(), "a\u{FFFD}b");
}

#[tokio::test(start_paused = true)]
async fn a_server_that_does_not_answer_times_out() {
    let loopback = Loopback::start(|_| Reply::ok("").after(Duration::from_mins(1))).await;
    let engine = engine();
    let endpoint = endpoint(&loopback);
    let server = Server {
        engine: &engine,
        endpoint: &endpoint,
    };
    assert!(matches!(
        server.repository().await,
        Err(Error::Http(ehviewer_http::Error::Timeout))
    ));
}

#[tokio::test]
async fn an_unreachable_server_is_a_transport_error() {
    let engine = engine();
    let endpoint = Endpoint::at("http://127.0.0.1:1/repos/o/r");
    let server = Server {
        engine: &engine,
        endpoint: &endpoint,
    };
    assert!(matches!(server.repository().await, Err(Error::Http(_))));
}
