use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ehviewer_http::{Config, Credentials, Error};
use ehviewer_net::exchange::Exchange;
use ehviewer_net::gallery::GallerySite;
use ehviewer_net::http_defaults::{ACCEPT, ACCEPT_LANGUAGE, user_agent};
use flate2::{Compression, write::GzEncoder};

use crate::loopback::{Reply, Server};
use crate::support::{CHROME, default_transport, get, with_config};

const LISTED: [&str; 6] = [
    "Referer",
    "Origin",
    "Accept",
    "Accept-Language",
    "User-Agent",
    "Cookie",
];

#[tokio::test]
async fn headers_follow_the_plan_then_the_defaults_then_the_cookie() {
    let server = Server::start(|_| Reply::ok("")).await;
    let (transport, jar) = default_transport();
    let url = server.url("/page");
    ehviewer_http::CookieJar::store(&*jar, &url.parse().unwrap(), "k=v");
    let mut plan = get(&url, true);
    plan.origin = Some("https://origin.test".to_owned());
    transport.send(&plan, None).await.unwrap();
    let request = &server.requests()[0];
    assert_eq!(request.names_among(&LISTED), LISTED);
    assert_eq!(request.header("Referer"), Some("https://referer.test/page"));
    assert_eq!(request.header("Origin"), Some("https://origin.test"));
    assert_eq!(request.header("Accept"), Some(ACCEPT));
    assert_eq!(request.header("Accept-Language"), Some(ACCEPT_LANGUAGE));
    assert_eq!(
        request.header("User-Agent"),
        Some(user_agent(CHROME, false).as_str())
    );
    assert_eq!(request.header("Cookie"), Some("k=v"));
}

#[tokio::test]
async fn a_request_without_cookies_or_referer_sends_neither() {
    let server = Server::start(|_| Reply::ok("")).await;
    let (transport, _) = default_transport();
    let mut plan = get(&server.url("/"), true);
    plan.referer = None;
    transport.send(&plan, None).await.unwrap();
    assert_eq!(
        server.requests()[0].names_among(&LISTED),
        ["Accept", "Accept-Language", "User-Agent"]
    );
}

#[tokio::test]
async fn a_followed_desktop_setting_applies_to_each_request_as_stored_then() {
    let server = Server::start(|_| Reply::ok("")).await;
    let (transport, _) = default_transport();
    let stored = Arc::new(AtomicBool::new(false));
    let source = Arc::clone(&stored);
    transport.follow_desktop_site(Arc::new(move || source.load(Ordering::Relaxed)));
    for desktop in [false, true, false] {
        stored.store(desktop, Ordering::Relaxed);
        transport
            .send(&get(&server.url("/"), true), None)
            .await
            .unwrap();
    }
    let agents: Vec<_> = server
        .requests()
        .iter()
        .map(|request| request.header("User-Agent").unwrap().to_owned())
        .collect();
    assert_eq!(
        agents,
        [false, true, false].map(|desktop| user_agent(CHROME, desktop))
    );
}

#[tokio::test]
async fn the_desktop_setting_changes_the_user_agent_of_later_requests() {
    let server = Server::start(|_| Reply::ok("")).await;
    let (transport, _) = default_transport();
    transport
        .send(&get(&server.url("/"), true), None)
        .await
        .unwrap();
    transport.follow_desktop_site(std::sync::Arc::new(|| true));
    transport
        .send(&get(&server.url("/"), true), None)
        .await
        .unwrap();
    let agents: Vec<_> = server
        .requests()
        .iter()
        .map(|request| request.header("User-Agent").unwrap().to_owned())
        .collect();
    assert_eq!(
        agents,
        [user_agent(CHROME, false), user_agent(CHROME, true)]
    );

    let mut config = Config::new(CHROME);
    config.desktop_site = true;
    let (desktop, _) = with_config(config);
    desktop
        .send(&get(&server.url("/"), true), None)
        .await
        .unwrap();
    assert_eq!(
        server.requests()[2].header("User-Agent"),
        Some(user_agent(CHROME, true).as_str())
    );
}

#[tokio::test]
async fn the_encodings_the_engine_decodes_are_advertised_and_decoded() {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(b"compressed page").unwrap();
    let packed = encoder.finish().unwrap();
    let server = Server::start(move |_| Reply::Http {
        status: 200,
        headers: vec![("Content-Encoding".to_owned(), "gzip".to_owned())],
        body: packed.clone(),
    })
    .await;
    let (transport, _) = default_transport();
    let response = transport
        .send(&get(&server.url("/"), true), None)
        .await
        .unwrap();
    assert_eq!(response.text(), "compressed page");
    let advertised = server.requests()[0]
        .header("Accept-Encoding")
        .unwrap()
        .to_owned();
    for coding in ["gzip", "deflate", "br"] {
        assert!(advertised.contains(coding), "{advertised}");
    }
}

#[tokio::test]
async fn the_sign_in_form_carries_the_credentials() {
    let server = Server::start(|_| Reply::ok("signed in")).await;
    let (transport, _) = default_transport();
    let mut plan = Exchange::SignIn.plan(GallerySite::Public);
    plan.url = server.url("/index.php?act=Login&CODE=01");
    let credentials = Credentials::new("a b", "p&w");
    let response = transport.send(&plan, Some(&credentials)).await.unwrap();
    assert_eq!(response.text(), "signed in");
    let request = &server.requests()[0];
    assert_eq!(request.method, "POST");
    assert_eq!(
        request.header("Content-Type"),
        Some("application/x-www-form-urlencoded; charset=UTF-8")
    );
    assert_eq!(
        request.names_among(&[&LISTED[..5], &["Content-Type"]].concat()),
        [
            "Referer",
            "Origin",
            "Accept",
            "Accept-Language",
            "User-Agent",
            "Content-Type"
        ]
    );
    let body = String::from_utf8(request.body.clone()).unwrap();
    assert!(
        body.ends_with("&b=&bt=&UserName=a+b&PassWord=p%26w&CookieDate=1"),
        "{body}"
    );
    assert_eq!(
        request.header("Content-Length"),
        Some(body.len().to_string().as_str())
    );
}

#[tokio::test]
async fn a_form_that_needs_credentials_sends_nothing_without_them() {
    let server = Server::start(|_| Reply::ok("")).await;
    let (transport, _) = default_transport();
    let mut plan = Exchange::SignIn.plan(GallerySite::Public);
    plan.url = server.url("/");
    let error = transport.send(&plan, None).await;
    assert!(matches!(error, Err(Error::MissingCredentials)));
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn urls_must_be_absolute_http() {
    let (transport, _) = default_transport();
    for url in ["page.html", "ftp://h/x", ""] {
        let error = transport.send(&get(url, true), None).await;
        assert!(matches!(error, Err(Error::InvalidUrl)), "{url}");
    }
}

#[tokio::test]
async fn a_header_that_cannot_be_sent_is_an_error() {
    let (transport, _) = default_transport();
    let mut plan = get("http://127.0.0.1:1/", true);
    plan.referer = Some("line\nbreak".to_owned());
    assert!(matches!(
        transport.send(&plan, None).await,
        Err(Error::InvalidHeader)
    ));
}

#[tokio::test]
async fn the_body_limit_is_inclusive() {
    let server = Server::start(|_| Reply::ok("0123456789")).await;
    let mut config = Config::new(CHROME);
    config.body_limit = 10;
    let (transport, _) = with_config(config);
    let plan = get(&server.url("/"), true);
    assert_eq!(transport.send(&plan, None).await.unwrap().body.len(), 10);

    let mut config = Config::new(CHROME);
    config.body_limit = 9;
    let (transport, _) = with_config(config);
    assert!(matches!(
        transport.send(&plan, None).await,
        Err(Error::BodyTooLarge { limit: 9 })
    ));
}

#[tokio::test]
async fn the_head_is_returned_without_reading_a_body_over_the_limit() {
    let server = Server::start(|_| Reply::status(500, "0123456789").with("X-Kind", "page")).await;
    let mut config = Config::new(CHROME);
    config.body_limit = 4;
    let (transport, _) = with_config(config);
    let plan = get(&server.url("/"), true);
    assert!(matches!(
        transport.send(&plan, None).await,
        Err(Error::BodyTooLarge { limit: 4 })
    ));
    let head = transport.send_head(&plan, None).await.unwrap();
    assert_eq!(head.status, 500);
    assert_eq!(head.url.as_str(), plan.url);
    assert_eq!(head.headers.get("x-kind"), Some("page"));
}

#[tokio::test]
async fn a_head_that_cannot_be_sent_is_an_error() {
    let (transport, _) = default_transport();
    let error = transport.send_head(&get("page.html", true), None).await;
    assert!(matches!(error, Err(Error::InvalidUrl)), "{error:?}");
}

#[tokio::test]
async fn the_status_is_the_callers_to_judge() {
    let server = Server::start(|_| Reply::status(503, "busy")).await;
    let (transport, _) = default_transport();
    let response = transport
        .fetch(&get(&server.url("/"), true), None)
        .await
        .unwrap();
    assert_eq!((response.status, response.is_success()), (503, false));
    assert_eq!(response.text(), "busy");
}

#[tokio::test]
async fn an_accept_header_of_the_plan_replaces_the_default() {
    let server = Server::start(|_| Reply::ok("")).await;
    let (transport, _) = default_transport();
    let mut plan = get(&server.url("/"), true);
    plan.accept = Some("application/octet-stream".to_owned());
    transport.send(&plan, None).await.unwrap();
    let request = &server.requests()[0];
    assert_eq!(request.header("Accept"), Some("application/octet-stream"));
    assert_eq!(request.names_among(&["Accept"]), ["Accept"]);
}

#[tokio::test]
async fn a_bearer_token_is_sent_as_the_authorization_header() {
    let server = Server::start(|_| Reply::ok("")).await;
    let (transport, _) = default_transport();
    let token = Credentials::bearer("t0ken");
    transport
        .send(&get(&server.url("/"), true), Some(&token))
        .await
        .unwrap();
    transport
        .send(&get(&server.url("/"), true), None)
        .await
        .unwrap();
    let requests = server.requests();
    assert_eq!(requests[0].header("Authorization"), Some("Bearer t0ken"));
    assert_eq!(requests[1].header("Authorization"), None);
}
