use ehviewer_http::{Config, CookieJar, Error, Route};
use ehviewer_testing::{Reply, Server};

use crate::support::{CHROME, get, with_config};

fn routed(server: &Server, host: &str) -> Config {
    let mut config = Config::new(CHROME);
    config.routes.push(Route {
        host: host.to_owned(),
        origin: server.url(""),
    });
    config
}

#[tokio::test]
async fn a_routed_host_is_served_by_the_origin_with_its_path_and_query() {
    let server = Server::start(|_| Reply::ok("routed")).await;
    let (transport, jar) = with_config(routed(&server, "Site.test"));
    jar.store(&"https://site.test/".parse().unwrap(), "k=v");
    let response = transport
        .send(&get("https://site.test/a/b?x=1&y=2", true), None)
        .await
        .unwrap();
    assert_eq!(response.text(), "routed");
    assert_eq!(response.url.as_str(), "https://site.test/a/b?x=1&y=2");
    let request = &server.requests()[0];
    assert_eq!(request.target, "/a/b?x=1&y=2");
    assert_eq!(request.header("Cookie"), Some("k=v"));
    assert_eq!(request.header("Referer"), Some("https://referer.test/page"));
}

#[tokio::test]
async fn redirects_between_routed_hosts_stay_on_the_routes() {
    let server = Server::start(|request| match request.path() {
        "/start" => Reply::redirect("https://site.test/end"),
        _ => Reply::ok("end"),
    })
    .await;
    let (transport, _) = with_config(routed(&server, "site.test"));
    let response = transport
        .send(&get("https://site.test/start", true), None)
        .await
        .unwrap();
    assert_eq!(response.text(), "end");
    assert_eq!(response.url.as_str(), "https://site.test/end");
    assert_eq!(server.paths(), ["/start", "/end"]);
}

#[tokio::test]
async fn a_host_without_a_route_is_not_rerouted() {
    let server = Server::start(|_| Reply::ok("")).await;
    let (transport, _) = with_config(routed(&server, "site.test"));
    let result = transport
        .send(&get("http://127.0.0.1:9/unrouted", true), None)
        .await;
    assert!(matches!(result, Err(Error::Connect(_))), "{result:?}");
    assert_eq!(server.requests(), [] as [_; 0]);
}

#[tokio::test]
async fn a_route_to_something_that_is_not_an_origin_fails_the_build() {
    let mut config = Config::new(CHROME);
    config.routes.push(Route {
        host: "site.test".to_owned(),
        origin: "not a url".to_owned(),
    });
    let jar = std::sync::Arc::new(ehviewer_http::MemoryJar::new());
    assert!(matches!(
        ehviewer_http::Transport::new(config, jar),
        Err(Error::InvalidUrl)
    ));
}
