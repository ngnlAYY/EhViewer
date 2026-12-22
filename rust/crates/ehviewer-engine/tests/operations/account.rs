use ehviewer_domain::session::Failure;
use ehviewer_engine::Error;
use ehviewer_http::Credentials;
use ehviewer_net::{auth, home, news, user_config};
use ehviewer_testing::Reply;

use crate::support::{EX, PUBLIC, answering, failure, fixture, serving, shared_fixture};

const FUNDS: &str = "<p>Available: 1,234 Credits</p><p>Available: 56 kGP</p>";

#[tokio::test]
async fn sign_in_posts_the_encoded_credentials_and_returns_the_identity() {
    let (engine, server) = serving(fixture("auth/sign_in_success.html")).await;
    let identity = engine
        .sign_in(&Credentials::new("a b", "p&w"))
        .await
        .unwrap();
    assert_eq!(identity.username, "Reader");
    let request = &server.requests()[0];
    assert_eq!(request.method, "POST");
    assert_eq!(request.target, "/index.php?act=Login&CODE=01");
    assert_eq!(
        request.body_text(),
        "referer=https%3A%2F%2Fforums.e-hentai.org%2Findex.php%3Fact%3DLogin%26CODE%3D00&b=&bt=&UserName=a+b&PassWord=p%26w&CookieDate=1"
    );
    assert_eq!(
        request.header("Origin"),
        Some("https://forums.e-hentai.org")
    );
}

#[tokio::test]
async fn sign_in_reports_the_message_the_site_shows() {
    for (page, message) in [
        ("auth/sign_in_error.html", "Wrong password"),
        (
            "auth/sign_in_error_secondary.html",
            "Account temporarily locked",
        ),
    ] {
        let (engine, _server) = serving(fixture(page)).await;
        let result = engine.sign_in(&Credentials::new("u", "p")).await;
        assert_eq!(failure(result), Failure::Other(message.to_owned()));
    }
}

#[tokio::test]
async fn the_profile_follows_the_forums_link() {
    let (engine, server) = answering(|request| match request.path() {
        "/" => Reply::ok(shared_fixture("profile_url.html")),
        _ => Reply::ok(fixture("auth/profile.html")),
    })
    .await;
    let profile = engine.profile().await.unwrap();
    assert_eq!(
        profile,
        auth::profile::parse(&fixture("auth/profile.html")).unwrap()
    );
    let requests = server.requests();
    assert_eq!(requests[1].target, "/index.php?showuser=6");
    assert_eq!(
        requests[1].header("Referer"),
        Some("https://forums.e-hentai.org/")
    );
}

#[tokio::test]
async fn a_signed_out_forums_index_needs_a_login() {
    let (engine, server) = serving("<html><body>guest</body></html>").await;
    assert_eq!(failure(engine.profile().await), Failure::NeedLogin);
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn a_profile_page_without_fields_is_the_parsers_failure() {
    let (engine, _server) = answering(|request| match request.path() {
        "/" => Reply::ok(shared_fixture("profile_url.html")),
        _ => Reply::ok("<html><body></body></html>"),
    })
    .await;
    assert!(matches!(failure(engine.profile().await), Failure::Other(_)));
}

#[tokio::test]
async fn the_settings_page_yields_the_favorite_categories() {
    let (engine, server) = serving(fixture("user_config.html")).await;
    let categories = engine.user_config(PUBLIC).await.unwrap();
    assert_eq!(categories, user_config::parse(&fixture("user_config.html")));
    assert_eq!(categories.names.len(), 10);
    assert_eq!(server.paths(), ["/uconfig.php"]);
}

#[tokio::test]
async fn exhentai_settings_are_read_twice_at_most() {
    let page = fixture("user_config.html");
    let (engine, server) = serving("").await;
    let result = engine.user_config(EX).await;
    assert!(matches!(
        result,
        Err(Error::EmptyResponse(
            ehviewer_domain::session::GallerySite::ExHentai
        ))
    ));
    assert_eq!(server.paths(), ["/uconfig.php", "/uconfig.php"]);

    let count = std::sync::atomic::AtomicUsize::new(0);
    let (engine, server) = answering(move |_| {
        if count.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
            Reply::ok("")
        } else {
            Reply::ok(&page)
        }
    })
    .await;
    let categories = engine.user_config(EX).await.unwrap();
    assert_eq!(categories.names.len(), 10);
    assert_eq!(server.paths().len(), 2);
}

#[tokio::test]
async fn public_settings_are_read_once() {
    let (engine, server) = serving("").await;
    assert!(matches!(
        engine.user_config(PUBLIC).await,
        Err(Error::EmptyResponse(
            ehviewer_domain::session::GallerySite::Public
        ))
    ));
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn the_image_limits_and_funds_are_read_together() {
    let (engine, server) = answering(|request| match request.path() {
        "/home.php" => Reply::ok(fixture("image_limits.html")),
        _ => Reply::ok(FUNDS),
    })
    .await;
    let usage = engine.image_limits().await.unwrap();
    assert_eq!(
        usage.limits,
        home::parse(&fixture("image_limits.html")).unwrap()
    );
    assert_eq!(usage.funds, home::parse_funds(FUNDS).unwrap());
    let mut paths = server.paths();
    paths.sort();
    assert_eq!(paths, ["/exchange.php", "/home.php"]);
    assert!(
        server
            .requests()
            .iter()
            .any(|r| r.target == "/exchange.php?t=gp")
    );
}

#[tokio::test]
async fn a_funds_page_without_funds_is_a_parse_failure() {
    let (engine, _server) = answering(|request| match request.path() {
        "/home.php" => Reply::ok(fixture("image_limits.html")),
        _ => Reply::ok("<html><body>no funds</body></html>"),
    })
    .await;
    assert!(matches!(
        engine.image_limits().await,
        Err(Error::ParseFailure)
    ));
}

#[tokio::test]
async fn a_home_page_without_limits_is_the_parsers_failure() {
    let (engine, _server) = answering(|request| match request.path() {
        "/home.php" => Reply::ok("<html><body>none</body></html>"),
        _ => Reply::ok(FUNDS),
    })
    .await;
    assert!(matches!(
        failure(engine.image_limits().await),
        Failure::Other(_)
    ));
}

#[tokio::test]
async fn the_quota_reset_posts_its_form() {
    let (engine, server) = serving("<html>done</html>").await;
    engine.reset_image_limits().await.unwrap();
    let request = &server.requests()[0];
    assert_eq!(
        (request.method.as_str(), request.path()),
        ("POST", "/home.php")
    );
    assert_eq!(request.body_text(), "reset_imagelimit=Reset+Quota");
}

#[tokio::test]
async fn a_quota_reset_without_funds_fails() {
    let (engine, _server) = serving("<html>Insufficient funds.</html>").await;
    assert_eq!(
        failure(engine.reset_image_limits().await),
        Failure::InsufficientFunds
    );
}

#[tokio::test]
async fn the_news_event_pane_is_returned_when_asked_for() {
    let (engine, server) = serving(fixture("news.html")).await;
    let event = engine.news(true).await.unwrap();
    assert_eq!(
        event,
        news::parse(&fixture("news.html")).unwrap().event_html
    );
    assert!(event.is_some());
    assert_eq!(engine.news(false).await.unwrap(), None);
    assert_eq!(
        server.requests()[0].header("Referer"),
        Some("https://e-hentai.org")
    );
}

#[tokio::test]
async fn unread_news_ignores_the_body_but_not_the_login_bounce() {
    let (engine, _server) = serving("").await;
    assert_eq!(engine.news(false).await.unwrap(), None);
    let (engine, _server) = answering(|request| match request.path() {
        "/bounce_login.php" => Reply::ok("log in"),
        _ => Reply::redirect("/bounce_login.php"),
    })
    .await;
    assert_eq!(failure(engine.news(false).await), Failure::NeedLogin);
}

#[tokio::test]
async fn news_that_is_not_html_is_an_ip_ban() {
    let (engine, _server) = serving("banned").await;
    assert_eq!(
        failure(engine.news(true).await),
        Failure::IpBanned("news response is not HTML".to_owned())
    );
}

#[tokio::test]
async fn a_quota_reset_the_site_does_not_take_fails() {
    let (engine, _server) = answering(|_| Reply::status(503, "<html>unavailable</html>")).await;
    let result = engine.reset_image_limits().await;
    assert!(matches!(result, Err(Error::HttpStatus(503))), "{result:?}");
    let (engine, _server) = serving("Your IP address has been temporarily banned").await;
    assert!(matches!(
        failure(engine.reset_image_limits().await),
        Failure::IpBanned(_)
    ));
}
