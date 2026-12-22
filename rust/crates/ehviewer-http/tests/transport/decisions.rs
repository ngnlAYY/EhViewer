use ehviewer_http::Error;
use ehviewer_net::exchange::Exchange;
use ehviewer_net::gallery::GallerySite;
use ehviewer_testing::{Reply, Server};

use crate::support::{default_transport, get};

#[tokio::test]
async fn a_redirect_to_the_login_bounce_is_not_logged_in() {
    let server = Server::start(|request| match request.path() {
        "/bounce_login.php" => Reply::ok("log in"),
        _ => Reply::redirect("/bounce_login.php?r=1"),
    })
    .await;
    let (transport, _) = default_transport();
    let plan = get(&server.url("/home.php"), true);
    let error = transport.fetch(&plan, None).await;
    assert!(matches!(error, Err(Error::NotLoggedIn)), "{error:?}");
    assert_eq!(server.paths(), ["/home.php", "/bounce_login.php"]);
    let raw = transport.send(&plan, None).await.unwrap();
    assert_eq!(raw.text(), "log in");
}

#[tokio::test]
async fn only_the_first_path_segment_is_the_bounce() {
    let server = Server::start(|request| match request.path() {
        "/g/bounce_login.php" => Reply::ok("page"),
        _ => Reply::redirect("/g/bounce_login.php"),
    })
    .await;
    let (transport, _) = default_transport();
    let response = transport
        .fetch(&get(&server.url("/home.php"), true), None)
        .await
        .unwrap();
    assert_eq!(response.text(), "page");
}

fn original(server: &Server) -> ehviewer_net::exchange::Plan {
    Exchange::OriginalImage {
        url: server.url("/fullimg/1"),
        referer: Some("https://referer.test/s/x".to_owned()),
    }
    .plan(GallerySite::Public)
}

#[tokio::test]
async fn the_original_image_location_is_returned_without_following_it() {
    let server = Server::start(|request| {
        let host = request.header("host").unwrap().to_owned();
        Reply::redirect(&format!("http://{host}/image.jpg"))
    })
    .await;
    let (transport, _) = default_transport();
    let location = transport
        .original_image_location(&original(&server))
        .await
        .unwrap();
    assert_eq!(location, server.url("/image.jpg"));
    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0].header("Referer"),
        Some("https://referer.test/s/x")
    );
}

#[tokio::test]
async fn a_relative_location_is_returned_as_sent() {
    let server = Server::start(|_| Reply::redirect("/image.jpg")).await;
    let (transport, _) = default_transport();
    let location = transport
        .original_image_location(&original(&server))
        .await
        .unwrap();
    assert_eq!(location, "/image.jpg");
}

#[tokio::test]
async fn a_bounce_location_means_insufficient_gp() {
    for location in [
        "/bounce_login.php",
        "https://forums.e-hentai.org/bounce_login.php?x=1",
    ] {
        let server = Server::start(move |_| Reply::redirect(location)).await;
        let (transport, _) = default_transport();
        let error = transport.original_image_location(&original(&server)).await;
        assert!(
            matches!(error, Err(Error::InsufficientGp)),
            "{location}: {error:?}"
        );
    }
}

#[tokio::test]
async fn a_missing_location_returns_the_response_for_classification() {
    let server = Server::start(|_| {
        Reply::status(403, "You have exceeded your image viewing limits.")
            .with("cf-mitigated", "challenge")
    })
    .await;
    let (transport, _) = default_transport();
    let Err(Error::MissingLocation(response)) =
        transport.original_image_location(&original(&server)).await
    else {
        panic!("expected a missing location");
    };
    assert_eq!(response.status, 403);
    assert_eq!(
        response.headers.get("cf-mitigated").as_deref(),
        Some("challenge")
    );
    assert_eq!(
        response.text(),
        "You have exceeded your image viewing limits."
    );
}
