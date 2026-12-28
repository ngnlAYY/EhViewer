//! Which failures to connect are a refused certificate.

use std::net::SocketAddr;
use std::sync::Arc;

use ehviewer_http::{Config, Error, ProxySource, TrustStore};
use ehviewer_testing::{Reply, Server};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use url::Url;

use crate::secure::tls_server;
use crate::support::{CHROME, get, timeouts, with_config};

/// Proxies every connection through one URL.
#[derive(Debug)]
struct Fixed(String);

impl ProxySource for Fixed {
    fn proxy_for(&self, _: &Url) -> Option<Url> {
        Some(self.0.parse().unwrap())
    }
}

/// Connects directly, so the environment's proxy is not used.
#[derive(Debug)]
struct Direct;

impl ProxySource for Direct {
    fn proxy_for(&self, _: &Url) -> Option<Url> {
        None
    }
}

/// A trust store without a certificate.
#[derive(Debug)]
struct NoRoots;

impl TrustStore for NoRoots {
    fn certificates(&self, _: fn(&str) -> bool) -> Result<Vec<Vec<u8>>, String> {
        Ok(Vec::new())
    }
}

/// The `https` URL of a listener that reads the client's hello, then answers
/// with `answer` and closes, or, without one, stays silent.
async fn raw(answer: Option<&'static [u8]>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        // The whole record: closing with unread bytes would reset the
        // connection before the client reads the answer.
        let mut header = [0; 5];
        stream.read_exact(&mut header).await.unwrap();
        let mut hello = vec![0; usize::from(u16::from_be_bytes([header[3], header[4]]))];
        stream.read_exact(&mut hello).await.unwrap();
        let Some(answer) = answer else {
            std::future::pending::<()>().await;
            return;
        };
        stream.write_all(answer).await.unwrap();
        stream.shutdown().await.unwrap();
        // Until the client is done with the connection.
        let _ = stream.read_to_end(&mut Vec::new()).await;
    });
    format!("https://{address}/")
}

/// The URL of an `http` proxy that tunnels one `CONNECT` to `server`.
async fn tunnel(server: SocketAddr) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut client, _) = listener.accept().await.unwrap();
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n") {
            request.push(client.read_u8().await.unwrap());
        }
        assert!(request.starts_with(b"CONNECT "));
        let mut upstream = TcpStream::connect(server).await.unwrap();
        client.write_all(b"HTTP/1.1 200 OK\r\n\r\n").await.unwrap();
        // The refusing client ends the tunnel.
        let _ = tokio::io::copy_bidirectional(&mut client, &mut upstream).await;
    });
    format!("http://{address}")
}

async fn failure(config: Config, url: &str) -> Error {
    let (transport, _) = with_config(config);
    transport.send(&get(url, true), None).await.unwrap_err()
}

#[tokio::test]
async fn a_tls_failure_that_is_not_about_the_certificate_stays_a_connect_error() {
    let answers: [&[u8]; 5] = [
        // The connection closes during the handshake.
        b"",
        // The server does not speak TLS.
        b"HTTP/1.1 400 Bad Request\r\n\r\n",
        // The alerts protocol_version and bad_certificate: the latter is the
        // server's verdict, not one on its certificate.
        &[0x15, 3, 3, 0, 2, 2, 70],
        &[0x15, 3, 3, 0, 2, 2, 42],
        // A record over the size limit.
        &[0x16, 3, 3, 0xff, 0xff, 1, 2, 3],
    ];
    for answer in answers {
        let error = failure(Config::new(CHROME), &raw(Some(answer)).await).await;
        assert!(matches!(error, Error::Connect(_)), "{answer:?}: {error:?}");
    }

    // A label too long to resolve anywhere.
    let url = format!("https://{}.invalid/", "a".repeat(64));
    let mut config = Config::new(CHROME);
    config.proxy = Some(Arc::new(Direct));
    let error = failure(config, &url).await;
    assert!(matches!(error, Error::Connect(_)), "{error:?}");

    let server = tls_server().await;
    let mut config = Config::new(CHROME);
    config.extra_roots.push(server.root.clone());
    config.trust_store = Some(Arc::new(NoRoots));
    let error = failure(config, &server.url("/")).await;
    assert!(matches!(error, Error::Connect(_)), "{error:?}");
}

#[tokio::test]
async fn a_handshake_that_runs_out_of_time_is_a_timeout() {
    let mut config = Config::new(CHROME);
    config.timeouts = timeouts(None, Some(100), None);
    let error = failure(config, &raw(None).await).await;
    assert!(matches!(error, Error::Timeout), "{error:?}");
}

#[tokio::test]
async fn through_a_proxy_only_the_certificate_is_a_certificate_error() {
    let server = tls_server().await;
    let mut config = Config::new(CHROME);
    config.proxy = Some(Arc::new(Fixed(tunnel(server.address).await)));
    let error = failure(config, &server.url("/")).await;
    assert!(matches!(error, Error::Certificate), "{error:?}");

    let refusing = Server::start(|_| Reply::status(407, "")).await;
    let mut config = Config::new(CHROME);
    config.proxy = Some(Arc::new(Fixed(refusing.origin())));
    let error = failure(config, &server.url("/")).await;
    assert!(matches!(error, Error::Connect(_)), "{error:?}");
    assert_eq!(refusing.requests().len(), 1);
}
