use ehviewer_http::{CookieJar, Error};

use crate::loopback::{Reply, Server};
use crate::support::{default_transport, get};

fn stored(jar: &impl CookieJar, url: &str) -> Option<String> {
    jar.stored(&url.parse().unwrap())
}

#[tokio::test]
async fn cookies_flow_across_the_redirects_of_one_exchange() {
    let server = Server::start(|request| match request.path() {
        "/a" => Reply::redirect(302, "/b").with("Set-Cookie", "first=1; Path=/"),
        "/b" => Reply::redirect(302, "/c").with("Set-Cookie", "second=2"),
        _ => Reply::ok("end").with("Set-Cookie", "third=3"),
    })
    .await;
    let (transport, jar) = default_transport();
    transport
        .send(&get(&server.url("/a"), true), None)
        .await
        .unwrap();
    let cookies: Vec<_> = server
        .requests()
        .iter()
        .map(|request| request.header("Cookie").map(str::to_owned))
        .collect();
    assert_eq!(
        cookies,
        [
            None,
            Some("first=1".to_owned()),
            Some("first=1; second=2".to_owned())
        ]
    );
    assert_eq!(
        stored(&*jar, &server.url("/")).as_deref(),
        Some("first=1; second=2; third=3")
    );
}

#[tokio::test]
async fn the_response_that_is_not_followed_stores_its_cookies() {
    let server = Server::start(|_| Reply::redirect(302, "/b").with("Set-Cookie", "k=v")).await;
    let (transport, jar) = default_transport();
    transport
        .send(&get(&server.url("/a"), false), None)
        .await
        .unwrap();
    assert_eq!(stored(&*jar, &server.url("/")).as_deref(), Some("k=v"));
    transport
        .send(&get(&server.url("/a"), false), None)
        .await
        .unwrap();
    assert_eq!(server.requests()[1].header("Cookie"), Some("k=v"));
}

#[tokio::test]
async fn folded_and_repeated_set_cookie_headers_are_all_stored() {
    let server = Server::start(|_| {
        Reply::ok("")
            .with(
                "Set-Cookie",
                "a=1; Expires=Wed, 21 Oct 2037 07:28:00 GMT, b=2",
            )
            .with("Set-Cookie", "c=3; Max-Age=60")
            .with("Set-Cookie", "__utmp=skipped")
    })
    .await;
    let (transport, jar) = default_transport();
    transport
        .send(&get(&server.url("/"), true), None)
        .await
        .unwrap();
    assert_eq!(
        stored(&*jar, &server.url("/")).as_deref(),
        Some("a=1; b=2; c=3")
    );
}

#[tokio::test]
async fn max_age_zero_clears_a_cookie() {
    let server = Server::start(|request| {
        if request.path() == "/clear" {
            Reply::ok("").with("Set-Cookie", "k=; Max-Age=0")
        } else {
            Reply::ok("").with("Set-Cookie", "k=v")
        }
    })
    .await;
    let (transport, jar) = default_transport();
    transport
        .send(&get(&server.url("/set"), true), None)
        .await
        .unwrap();
    assert!(stored(&*jar, &server.url("/")).is_some());
    transport
        .send(&get(&server.url("/clear"), true), None)
        .await
        .unwrap();
    assert_eq!(stored(&*jar, &server.url("/")), None);
}

#[tokio::test]
async fn a_set_cookie_that_does_not_parse_is_a_cookie_error_and_stores_nothing() {
    let server = Server::start(|_| {
        Reply::ok("")
            .with("Set-Cookie", "good=1")
            .with("Set-Cookie", "bad=1; Max-Age=soon")
    })
    .await;
    let (transport, jar) = default_transport();
    let error = transport.send(&get(&server.url("/"), true), None).await;
    assert!(matches!(error, Err(Error::Cookie(_))), "{error:?}");
    assert_eq!(stored(&*jar, &server.url("/")), None);
}
