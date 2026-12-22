use ehviewer_http::Error;
use ehviewer_testing::{Reply, Server, closed_origin};

use crate::support::{default_transport, get};

#[tokio::test]
async fn a_refused_connection_is_a_connect_error() {
    let (transport, _) = default_transport();
    let error = transport.send(&get(&closed_origin(), true), None).await;
    assert!(matches!(error, Err(Error::Connect(_))), "{error:?}");
    let error = transport.stream(&get(&closed_origin(), true), None).await;
    assert!(matches!(error, Err(Error::Connect(_))), "{error:?}");
}

#[tokio::test]
async fn an_answer_that_is_not_http_is_a_transfer_error() {
    let server = Server::start(|_| Reply::raw("not http at all\r\n\r\n")).await;
    let (transport, _) = default_transport();
    let error = transport.send(&get(&server.url("/"), true), None).await;
    assert!(matches!(error, Err(Error::Transfer(_))), "{error:?}");
}

#[tokio::test]
async fn a_body_cut_short_is_a_transfer_error() {
    let server = Server::start(|_| Reply::short("abc", 10, std::time::Duration::ZERO)).await;
    let (transport, _) = default_transport();
    let error = transport.send(&get(&server.url("/"), true), None).await;
    assert!(matches!(error, Err(Error::Transfer(_))), "{error:?}");
}

#[tokio::test]
async fn error_texts_carry_no_url() {
    let url = closed_origin();
    let (transport, _) = default_transport();
    let error = transport.send(&get(&url, true), None).await.unwrap_err();
    assert!(
        !error.to_string().contains(url.trim_end_matches('/')),
        "{error}"
    );
}
