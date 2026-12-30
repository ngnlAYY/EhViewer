use ehviewer_http::Error;
use ehviewer_testing::{Reply, Server};

use crate::support::{default_transport, get};

#[tokio::test]
async fn the_following_client_returns_the_final_response() {
    let server = Server::start(|request| match request.path() {
        "/a" => Reply::redirect("/b?x=1"),
        _ => Reply::ok("final"),
    })
    .await;
    let (transport, _) = default_transport();
    let response = transport
        .send(&get(&server.url("/a"), true), None)
        .await
        .unwrap();
    assert_eq!(response.status, 200);
    assert_eq!(response.url.as_str(), server.url("/b?x=1"));
    assert_eq!(response.text(), "final");
    assert_eq!(server.paths(), ["/a", "/b"]);
}

#[tokio::test]
async fn the_other_client_returns_the_redirect() {
    let server = Server::start(|_| Reply::redirect("/b")).await;
    let (transport, _) = default_transport();
    let response = transport
        .send(&get(&server.url("/a"), false), None)
        .await
        .unwrap();
    assert_eq!(response.status, 302);
    assert_eq!(response.headers.get("location").as_deref(), Some("/b"));
    assert_eq!(server.paths(), ["/a"]);
}

#[tokio::test]
async fn every_redirect_status_is_followed_and_others_are_not() {
    for (status, followed) in [
        (301, true),
        (302, true),
        (303, true),
        (307, true),
        (308, true),
        (300, false),
        (304, false),
    ] {
        let server = Server::start(move |request| match request.path() {
            "/a" => Reply::status(status, "").with("Location", "/b"),
            _ => Reply::ok("b"),
        })
        .await;
        let (transport, _) = default_transport();
        let response = transport
            .send(&get(&server.url("/a"), true), None)
            .await
            .unwrap();
        assert_eq!(response.status == 200, followed, "{status}");
    }
}

#[tokio::test]
async fn an_absolute_location_and_the_request_headers_carry_over() {
    let server = Server::start(|request| match request.path() {
        "/a" => Reply::redirect(&format!("http://{}/b", request.header("host").unwrap())),
        _ => Reply::ok("b"),
    })
    .await;
    let (transport, _) = default_transport();
    transport
        .send(&get(&server.url("/a"), true), None)
        .await
        .unwrap();
    let requests = server.requests();
    assert_eq!(
        requests[1].header("referer"),
        Some("https://referer.test/page")
    );
    assert_eq!(requests[0].headers.len(), requests[1].headers.len());
}

#[tokio::test]
async fn a_post_redirect_is_not_followed() {
    let server = Server::start(|_| Reply::status(303, "").with("Location", "/b")).await;
    let (transport, _) = default_transport();
    let mut plan = get(&server.url("/a"), true);
    plan.method = ehviewer_net::exchange::Method::Post;
    let response = transport.send(&plan, None).await.unwrap();
    assert_eq!(response.status, 303);
    assert_eq!(server.paths(), ["/a"]);
}

#[tokio::test]
async fn twenty_redirects_are_followed_and_a_twenty_first_is_an_error() {
    let server = Server::start(|request| {
        let hop: u32 = request.path()[2..].parse().unwrap();
        if hop < 20 {
            Reply::redirect(&format!("/r{}", hop + 1))
        } else {
            Reply::ok("end")
        }
    })
    .await;
    let (transport, _) = default_transport();
    let response = transport
        .send(&get(&server.url("/r0"), true), None)
        .await
        .unwrap();
    assert_eq!(response.text(), "end");
    assert_eq!(server.requests().len(), 21);

    let looping = Server::start(|_| Reply::redirect("/loop")).await;
    let error = transport
        .send(&get(&looping.url("/loop"), true), None)
        .await;
    assert!(matches!(error, Err(Error::TooManyRedirects)));
    assert_eq!(looping.requests().len(), 21);
}

#[tokio::test]
async fn a_redirect_without_location_repeats_the_request_up_to_the_limit() {
    let server = Server::start(|_| Reply::status(302, "")).await;
    let (transport, _) = default_transport();
    let error = transport.send(&get(&server.url("/same"), true), None).await;
    assert!(matches!(error, Err(Error::TooManyRedirects)));
    assert_eq!(server.paths(), vec!["/same"; 21]);
}

#[tokio::test]
async fn a_redirect_to_another_scheme_is_an_error() {
    let server = Server::start(|_| Reply::redirect("ftp://example.test/x")).await;
    let (transport, _) = default_transport();
    let error = transport.send(&get(&server.url("/a"), true), None).await;
    assert!(matches!(error, Err(Error::InvalidUrl)));
}

#[tokio::test]
async fn a_redirect_never_leaves_https_for_http() {
    let server = Server::start(|request| match request.path() {
        "/a" => Reply::redirect("https://other.test/b"),
        "/b" => Reply::redirect("http://other.test/c"),
        _ => Reply::ok(""),
    })
    .await;
    let mut config = ehviewer_http::Config::new(crate::support::CHROME);
    config.routes.push(ehviewer_http::Route {
        host: "other.test".to_owned(),
        origin: server.url(""),
    });
    let (transport, _) = crate::support::with_config(config);
    let response = transport
        .send(&get("http://other.test/a", true), None)
        .await
        .unwrap();
    assert_eq!(response.status, 302);
    assert_eq!(response.url.as_str(), "https://other.test/b");
    assert_eq!(server.paths(), ["/a", "/b"]);
}

#[tokio::test]
async fn the_authorization_header_follows_a_redirect_only_within_its_origin() {
    let server = Server::start(|request| match request.path() {
        "/a" => Reply::redirect("/b"),
        "/c" => Reply::redirect("http://other.test/d"),
        _ => Reply::ok(""),
    })
    .await;
    let mut config = ehviewer_http::Config::new(crate::support::CHROME);
    config.routes.push(ehviewer_http::Route {
        host: "other.test".to_owned(),
        origin: server.url(""),
    });
    let (transport, _) = crate::support::with_config(config);
    let token = ehviewer_http::Credentials::bearer("t0ken");
    for path in ["/a", "/c"] {
        transport
            .send(&get(&server.url(path), true), Some(&token))
            .await
            .unwrap();
    }
    let sent: Vec<_> = server
        .requests()
        .iter()
        .map(|request| {
            (
                request.path().to_owned(),
                request.header("Authorization").is_some(),
            )
        })
        .collect();
    assert_eq!(
        sent,
        [
            ("/a".to_owned(), true),
            ("/b".to_owned(), true),
            ("/c".to_owned(), true),
            ("/d".to_owned(), false),
        ]
    );
}
