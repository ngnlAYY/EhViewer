//! The connections that go through the proxy a source names.

use std::sync::{Arc, Mutex};

use ehviewer_http::{Config, Error, ProxySource};
use ehviewer_testing::{Reply, Server};
use url::Url;

use crate::support::{CHROME, get, with_config};

/// Proxies every host except those of `excluded` through `proxy`, and records
/// what it is asked.
#[derive(Debug, Default)]
struct Proxies {
    proxy: Mutex<Option<String>>,
    excluded: Vec<String>,
    asked: Mutex<Vec<String>>,
}

impl ProxySource for Proxies {
    fn proxy_for(&self, url: &Url) -> Option<Url> {
        let host = url.host_str().unwrap_or_default().to_owned();
        self.asked.lock().unwrap().push(host.clone());
        if self.excluded.contains(&host) {
            return None;
        }
        let proxy = self.proxy.lock().unwrap().clone()?;
        Some(proxy.parse().unwrap())
    }
}

fn through(source: &Arc<Proxies>) -> ehviewer_http::Transport {
    let mut config = Config::new(CHROME);
    config.proxy = Some(Arc::clone(source) as Arc<dyn ProxySource>);
    with_config(config).0
}

#[tokio::test]
async fn the_proxy_named_when_a_connection_is_made_carries_it() {
    let first = Server::start(|_| Reply::ok("first")).await;
    let second = Server::start(|_| Reply::ok("second")).await;
    let source = Arc::new(Proxies::default());
    let transport = through(&source);
    for (proxy, host) in [(&first, "one.invalid"), (&second, "two.invalid")] {
        *source.proxy.lock().unwrap() = Some(proxy.origin());
        let url = format!("http://{host}/page");
        transport.send(&get(&url, false), None).await.unwrap();
        assert_eq!(proxy.requests()[0].target, url);
    }
    assert_eq!((first.requests().len(), second.requests().len()), (1, 1));
}

#[tokio::test]
async fn an_excluded_host_is_connected_to_directly() {
    let proxy = Server::start(|_| Reply::ok("proxy")).await;
    let site = Server::start(|_| Reply::ok("site")).await;
    let source = Arc::new(Proxies {
        proxy: Mutex::new(Some(proxy.origin())),
        excluded: vec!["127.0.0.1".to_owned()],
        ..Proxies::default()
    });
    let response = through(&source)
        .send(&get(&site.url("/"), false), None)
        .await
        .unwrap();
    assert_eq!(response.text(), "site");
    assert_eq!(proxy.requests().len(), 0);
    assert!(
        source
            .asked
            .lock()
            .unwrap()
            .contains(&"127.0.0.1".to_owned())
    );
}

#[tokio::test]
async fn a_tls_connection_asks_the_proxy_for_a_tunnel_without_credentials() {
    let proxy = Server::start(|_| Reply::status(407, "")).await;
    let source = Arc::new(Proxies {
        proxy: Mutex::new(Some(proxy.origin())),
        ..Proxies::default()
    });
    let error = through(&source)
        .send(&get("https://site.invalid/page", false), None)
        .await;
    assert!(matches!(error, Err(Error::Connect(_))), "{error:?}");
    let request = &proxy.requests()[0];
    assert_eq!(
        (request.method.as_str(), request.target.as_str()),
        ("CONNECT", "site.invalid:443")
    );
    assert_eq!(request.header("Proxy-Authorization"), None);
}
