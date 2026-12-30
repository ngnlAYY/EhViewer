use ehviewer_http::{ApiKey, ApiRequest, Error};
use ehviewer_testing::{Reply, Server};
use serde_json::json;

use crate::support::default_transport;

fn request(url: String, signed: bool) -> ApiRequest {
    ApiRequest {
        url,
        referer: Some("https://referer.test/g/1/t".to_owned()),
        origin: Some("https://origin.test".to_owned()),
        members: vec![("method", json!("votetag")), ("gid", json!(1))],
        signed,
    }
}

#[tokio::test]
async fn a_signed_request_posts_json_with_the_key_after_the_method() {
    let server = Server::start(|_| Reply::ok("{}")).await;
    let (transport, _) = default_transport();
    let key = ApiKey::new(42, "secret");
    let response = transport
        .fetch_api(&request(server.url("/api.php"), true), Some(&key))
        .await
        .unwrap();
    assert_eq!(response.text(), "{}");
    let sent = &server.requests()[0];
    assert_eq!(sent.method, "POST");
    assert_eq!(sent.header("Content-Type"), Some("application/json"));
    assert_eq!(sent.header("Referer"), Some("https://referer.test/g/1/t"));
    assert_eq!(sent.header("Origin"), Some("https://origin.test"));
    assert_eq!(
        String::from_utf8(sent.body.clone()).unwrap(),
        r#"{"method":"votetag","apiuid":42,"apikey":"secret","gid":1}"#
    );
}

#[tokio::test]
async fn a_signed_request_without_a_key_sends_nothing() {
    let server = Server::start(|_| Reply::ok("{}")).await;
    let (transport, _) = default_transport();
    let result = transport
        .fetch_api(&request(server.url("/api.php"), true), None)
        .await;
    assert!(
        matches!(result, Err(Error::MissingCredentials)),
        "{result:?}"
    );
    assert_eq!(server.requests(), [] as [_; 0]);
}

#[tokio::test]
async fn a_redirect_of_an_api_post_is_returned_unfollowed() {
    let server = Server::start(|_| Reply::redirect("/next.php")).await;
    let (transport, _) = default_transport();
    let response = transport
        .fetch_api(&request(server.url("/api.php"), false), None)
        .await
        .unwrap();
    assert_eq!(response.status, 302);
    assert_eq!(
        response.headers.get("Location").as_deref(),
        Some("/next.php")
    );
    assert_eq!(server.paths(), ["/api.php"]);
}

#[tokio::test]
async fn a_post_redirected_to_the_login_bounce_is_not_logged_in() {
    for location in ["/bounce_login.php", "/bounce_login.php?r=\u{e9}"] {
        let server = Server::start(move |_| Reply::redirect(location)).await;
        let (transport, _) = default_transport();
        let result = transport
            .fetch_api(&request(server.url("/api.php"), false), None)
            .await;
        assert!(matches!(result, Err(Error::NotLoggedIn)), "{result:?}");
        assert_eq!(server.paths(), ["/api.php"]);
    }
}
