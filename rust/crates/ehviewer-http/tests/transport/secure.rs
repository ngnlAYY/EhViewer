use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use ehviewer_http::{Config, Error, TrustStore};
use http_body_util::Full;
use hyper::body::Bytes;
use hyper::service::service_fn;
use hyper::{Response, Version};
use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::server::conn::auto::Builder;
use rcgen::{CertificateParams, KeyPair, SanType};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::rustls::crypto::aws_lc_rs::default_provider;
use tokio_rustls::rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};

use crate::support::{CHROME, get, with_config};

pub struct TlsServer {
    pub address: SocketAddr,
    pub root: Vec<u8>,
    versions: Arc<Mutex<Vec<Version>>>,
}

/// An HTTPS server on 127.0.0.1 whose certificate is its own root; it answers
/// `/redirect` with a redirect to plain HTTP and everything else with 200.
pub async fn tls_server() -> TlsServer {
    let key = KeyPair::generate().unwrap();
    let mut params = CertificateParams::new(Vec::new()).unwrap();
    params.subject_alt_names = vec![SanType::IpAddress("127.0.0.1".parse().unwrap())];
    let certificate = params.self_signed(&key).unwrap();
    let root = certificate.der().to_vec();
    let private = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
    let mut config = ServerConfig::builder_with_provider(Arc::new(default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![certificate.der().clone()], private)
        .unwrap();
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let versions = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&versions);
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let acceptor = acceptor.clone();
            let seen = Arc::clone(&seen);
            tokio::spawn(async move {
                let Ok(stream) = acceptor.accept(stream).await else {
                    return;
                };
                let service = service_fn(move |request: hyper::Request<hyper::body::Incoming>| {
                    let seen = Arc::clone(&seen);
                    async move {
                        seen.lock().unwrap().push(request.version());
                        let reply = if request.uri().path() == "/redirect" {
                            Response::builder()
                                .status(302)
                                .header("location", "http://127.0.0.1:9/plain")
                                .body(Full::new(Bytes::new()))
                        } else {
                            Response::builder().body(Full::new(Bytes::from_static(b"secure")))
                        };
                        Ok::<_, std::convert::Infallible>(reply.unwrap())
                    }
                });
                let _ = Builder::new(TokioExecutor::new())
                    .serve_connection(TokioIo::new(stream), service)
                    .await;
            });
        }
    });
    TlsServer {
        address,
        root,
        versions,
    }
}

impl TlsServer {
    pub fn url(&self, path: &str) -> String {
        format!("https://{}{path}", self.address)
    }
}

#[tokio::test]
async fn a_configured_root_is_trusted_and_http2_is_negotiated() {
    let server = tls_server().await;
    let mut config = Config::new(CHROME);
    config.extra_roots.push(server.root.clone());
    let (transport, _) = with_config(config);
    let response = transport
        .fetch(&get(&server.url("/page"), true), None)
        .await
        .unwrap();
    assert_eq!(response.text(), "secure");
    assert_eq!(*server.versions.lock().unwrap(), [Version::HTTP_2]);
}

#[tokio::test]
async fn an_unknown_root_is_a_certificate_error() {
    let server = tls_server().await;
    let (transport, _) = with_config(Config::new(CHROME));
    let error = transport.send(&get(&server.url("/page"), true), None).await;
    assert!(matches!(error, Err(Error::Certificate)), "{error:?}");
}

/// A trust store of the given aliases and certificates.
#[derive(Debug)]
struct Aliases(Vec<(&'static str, Vec<u8>)>);

impl TrustStore for Aliases {
    fn certificates(&self, wanted: fn(&str) -> bool) -> Result<Vec<Vec<u8>>, String> {
        Ok(self
            .0
            .iter()
            .filter(|(alias, _)| wanted(alias))
            .map(|(_, der)| der.clone())
            .collect())
    }
}

#[tokio::test]
async fn with_a_trust_store_only_its_system_roots_count() {
    let system = tls_server().await;
    let user = tls_server().await;
    let mut config = Config::new(CHROME);
    config.extra_roots = vec![system.root.clone(), user.root.clone()];
    config.trust_store = Some(Arc::new(Aliases(vec![
        ("system:a.0", system.root.clone()),
        ("user:b.0", user.root.clone()),
    ])));
    let (transport, _) = with_config(config);
    let response = transport
        .fetch(&get(&system.url("/page"), true), None)
        .await
        .unwrap();
    assert_eq!(response.text(), "secure");
    assert_eq!(*system.versions.lock().unwrap(), [Version::HTTP_2]);
    let error = transport.send(&get(&user.url("/page"), true), None).await;
    assert!(matches!(error, Err(Error::Certificate)), "{error:?}");
    assert_eq!(*user.versions.lock().unwrap(), []);
}

#[tokio::test]
async fn a_redirect_from_https_to_http_is_returned_unfollowed() {
    let server = tls_server().await;
    let mut config = Config::new(CHROME);
    config.extra_roots.push(server.root.clone());
    let (transport, _) = with_config(config);
    let response = transport
        .send(&get(&server.url("/redirect"), true), None)
        .await
        .unwrap();
    assert_eq!(response.status, 302);
    assert_eq!(
        response.headers.get("location").as_deref(),
        Some("http://127.0.0.1:9/plain")
    );
}
