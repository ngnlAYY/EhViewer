use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use rcgen::{
    BasicConstraints, CertificateParams, CertifiedIssuer, DistinguishedName as Subject, DnType,
    IsCa, Issuer, KeyPair,
};
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::sign::{CertifiedKey, SingleCertAndKey};
use rustls::{
    ClientConnection, NamedGroup, ServerConfig, ServerConnection, SupportedProtocolVersion,
};

use super::*;

const HOST: &str = "host.test";

type Root = CertifiedIssuer<'static, KeyPair>;

fn authority(name: &str) -> CertificateParams {
    let mut params = CertificateParams::new(Vec::new()).unwrap();
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.distinguished_name = Subject::new();
    params.distinguished_name.push(DnType::CommonName, name);
    params
}

fn root(name: &str) -> Root {
    CertifiedIssuer::self_signed(authority(name), KeyPair::generate().unwrap()).unwrap()
}

fn der(root: &Root) -> Vec<u8> {
    root.as_ref().der().to_vec()
}

/// A certificate for [`HOST`] and its key.
fn leaf(issuer: &Issuer<'_, KeyPair>) -> (CertificateDer<'static>, KeyPair) {
    let key = KeyPair::generate().unwrap();
    let params = CertificateParams::new(vec![HOST.to_owned()]).unwrap();
    let certificate = params.signed_by(&key, issuer).unwrap();
    (certificate.der().clone(), key)
}

/// A store whose first `failures` reads fail.
#[derive(Debug, Default)]
struct Store {
    entries: Vec<(&'static str, Vec<u8>)>,
    failures: usize,
    reads: AtomicUsize,
}

impl Store {
    fn of(entries: impl IntoIterator<Item = (&'static str, Vec<u8>)>) -> Arc<Self> {
        Arc::new(Self {
            entries: entries.into_iter().collect(),
            ..Self::default()
        })
    }

    fn reads(&self) -> usize {
        self.reads.load(Ordering::Relaxed)
    }
}

impl TrustStore for Store {
    fn certificates(&self, wanted: fn(&str) -> bool) -> Result<Vec<Vec<u8>>, String> {
        if self.reads.fetch_add(1, Ordering::Relaxed) < self.failures {
            return Err("java.security.KeyStoreException".to_owned());
        }
        Ok(self
            .entries
            .iter()
            .filter(|(alias, _)| wanted(alias))
            .map(|(_, der)| der.clone())
            .collect())
    }
}

/// A platform verifier that accepts every chain unless it `refuses`.
#[derive(Debug, Default)]
struct Platform {
    refuses: bool,
    hints: Vec<DistinguishedName>,
}

impl ServerCertVerifier for Platform {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if self.refuses {
            return Err(rustls::Error::InvalidCertificate(CertificateError::Revoked));
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        unreachable!("signatures are checked in the handshake tests")
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        unreachable!("signatures are checked in the handshake tests")
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![SignatureScheme::ED448]
    }

    fn requires_raw_public_keys(&self) -> bool {
        true
    }

    fn root_hint_subjects(&self) -> Option<&[DistinguishedName]> {
        Some(&self.hints)
    }
}

fn provider() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::aws_lc_rs::default_provider())
}

fn over(platform: Platform, store: &Arc<Store>) -> SystemRootsOnly<Platform> {
    SystemRootsOnly {
        platform,
        store: Arc::clone(store) as Arc<dyn TrustStore>,
        provider: provider(),
        system: Mutex::new(None),
    }
}

fn judge(
    verifier: &impl ServerCertVerifier,
    end_entity: &CertificateDer<'_>,
    intermediates: &[&[u8]],
    host: &str,
) -> Result<(), rustls::Error> {
    let intermediates: Vec<CertificateDer<'_>> = intermediates
        .iter()
        .map(|der| CertificateDer::from(*der))
        .collect();
    let now = UnixTime::since_unix_epoch(Duration::from_hours(500_000));
    let name = ServerName::try_from(host).unwrap();
    verifier
        .verify_server_cert(end_entity, &intermediates, &name, &[], now)
        .map(|_| ())
}

const UNKNOWN_ISSUER: rustls::Error =
    rustls::Error::InvalidCertificate(CertificateError::UnknownIssuer);

fn unavailable() -> rustls::Error {
    rustls::Error::General("system roots unavailable".to_owned())
}

#[test]
fn a_chain_to_a_system_root_is_accepted() {
    let system = root("system");
    let (certificate, _) = leaf(&system);
    let verifier = over(
        Platform::default(),
        &Store::of([("system:a.0", der(&system))]),
    );
    assert_eq!(judge(&verifier, &certificate, &[], HOST), Ok(()));
    assert_eq!(judge(&verifier, &certificate, &[], "host.test."), Ok(()));
}

#[test]
fn a_chain_to_a_user_root_is_refused() {
    let system = root("system");
    let user = root("user");
    let (certificate, _) = leaf(&user);
    let store = Store::of([("system:a.0", der(&system)), ("user:b.0", der(&user))]);
    let verifier = over(Platform::default(), &store);
    assert_eq!(
        judge(&verifier, &certificate, &[], HOST),
        Err(UNKNOWN_ISSUER)
    );
    assert_eq!(
        judge(&verifier, &certificate, &[&der(&user)], HOST),
        Err(UNKNOWN_ISSUER)
    );
}

#[test]
fn a_chain_for_another_host_is_refused() {
    let system = root("system");
    let (certificate, _) = leaf(&system);
    let verifier = over(
        Platform::default(),
        &Store::of([("system:a.0", der(&system))]),
    );
    let refused = judge(&verifier, &certificate, &[], "other.test");
    assert!(
        matches!(
            &refused,
            Err(rustls::Error::InvalidCertificate(
                CertificateError::NotValidForNameContext { .. }
            ))
        ),
        "{refused:?}"
    );
}

#[test]
fn a_root_the_user_also_installed_is_still_a_system_root() {
    let both = root("both");
    let (certificate, _) = leaf(&both);
    let store = Store::of([("user:a.0", der(&both)), ("system:a.0", der(&both))]);
    let verifier = over(Platform::default(), &store);
    assert_eq!(judge(&verifier, &certificate, &[], HOST), Ok(()));
}

#[test]
fn a_cross_signed_intermediate_counts_by_its_system_signature() {
    let system = root("system");
    let user = root("user");
    let params = authority("middle");
    let key = KeyPair::generate().unwrap();
    let by_system = params.signed_by(&key, &system).unwrap();
    let by_user = params.signed_by(&key, &user).unwrap();
    let (certificate, _) = leaf(&Issuer::from_params(&params, key));
    let store = Store::of([("system:a.0", der(&system)), ("user:b.0", der(&user))]);
    let verifier = over(Platform::default(), &store);
    assert_eq!(
        judge(
            &verifier,
            &certificate,
            &[by_user.der(), by_system.der()],
            HOST
        ),
        Ok(())
    );
    assert_eq!(
        judge(&verifier, &certificate, &[by_user.der()], HOST),
        Err(UNKNOWN_ISSUER)
    );
}

#[test]
fn a_store_without_system_roots_refuses_and_is_read_again() {
    let user = root("user");
    let (certificate, _) = leaf(&user);
    for store in [
        Store::of([]),
        Store::of([("user:a.0", der(&user))]),
        Store::of([("system:a.0", b"not a certificate".to_vec())]),
    ] {
        let verifier = over(Platform::default(), &store);
        for _ in 0..2 {
            assert_eq!(
                judge(&verifier, &certificate, &[], HOST),
                Err(unavailable())
            );
        }
        assert_eq!(store.reads(), 2);
    }
}

#[test]
fn a_failed_read_is_tried_again_and_the_roots_read_are_kept() {
    let system = root("system");
    let (certificate, _) = leaf(&system);
    let store = Arc::new(Store {
        entries: vec![
            ("system:0.0", b"not a certificate".to_vec()),
            ("system:a.0", der(&system)),
        ],
        failures: 1,
        reads: AtomicUsize::new(0),
    });
    let verifier = over(Platform::default(), &store);
    assert_eq!(
        judge(&verifier, &certificate, &[], HOST),
        Err(unavailable())
    );
    assert_eq!(judge(&verifier, &certificate, &[], HOST), Ok(()));
    assert_eq!(judge(&verifier, &certificate, &[], HOST), Ok(()));
    assert_eq!(store.reads(), 2);
}

#[test]
fn what_the_platform_refuses_stays_refused_without_a_read() {
    let system = root("system");
    let (certificate, _) = leaf(&system);
    let store = Store::of([("system:a.0", der(&system))]);
    let platform = Platform {
        refuses: true,
        ..Platform::default()
    };
    assert_eq!(
        judge(&over(platform, &store), &certificate, &[], HOST),
        Err(rustls::Error::InvalidCertificate(CertificateError::Revoked))
    );
    assert_eq!(store.reads(), 0);
}

#[test]
fn the_rest_of_the_verifier_is_the_platforms() {
    let platform = Platform {
        hints: vec![DistinguishedName::from(b"hint".to_vec())],
        ..Platform::default()
    };
    let verifier = over(platform, &Store::of([]));
    assert_eq!(
        verifier.supported_verify_schemes(),
        [SignatureScheme::ED448]
    );
    assert!(verifier.requires_raw_public_keys());
    assert_eq!(verifier.root_hint_subjects().map(<[_]>::len), Some(1));
}

/// A server of `certificate` that signs its handshakes with `key`.
fn server(
    certificate: &CertificateDer<'static>,
    key: &KeyPair,
    version: &'static SupportedProtocolVersion,
) -> ServerConfig {
    let provider = provider();
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
    let key = provider.key_provider.load_private_key(key).unwrap();
    let certified = CertifiedKey::new(vec![certificate.clone()], key);
    let mut config = ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[version])
        .unwrap()
        .with_no_client_auth()
        .with_cert_resolver(Arc::new(SingleCertAndKey::from(certified)));
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    config
}

/// Runs a handshake in memory and returns the protocol the client agreed on.
fn handshake(client: ClientConfig, server: ServerConfig) -> Result<Option<Vec<u8>>, rustls::Error> {
    let name = ServerName::try_from(HOST).unwrap();
    let mut client = ClientConnection::new(Arc::new(client), name)?;
    let mut server = ServerConnection::new(Arc::new(server))?;
    let mut wire = Vec::new();
    while client.is_handshaking() {
        while client.wants_write() {
            client.write_tls(&mut wire).unwrap();
        }
        let mut sent = wire.as_slice();
        while !sent.is_empty() {
            server.read_tls(&mut sent).unwrap();
            server.process_new_packets()?;
        }
        wire.clear();
        while server.wants_write() {
            server.write_tls(&mut wire).unwrap();
        }
        let mut sent = wire.as_slice();
        while !sent.is_empty() {
            client.read_tls(&mut sent).unwrap();
            client.process_new_packets()?;
        }
        wire.clear();
    }
    Ok(client.alpn_protocol().map(<[u8]>::to_vec))
}

const VERSIONS: [&SupportedProtocolVersion; 2] = [&rustls::version::TLS12, &rustls::version::TLS13];

/// The configuration over the host's own platform verifier, which trusts
/// `trusted`, and a store whose one system root is `system`.
fn configured(trusted: &Root, store: &Arc<Store>) -> ClientConfig {
    client_config(&[der(trusted)], Arc::clone(store) as Arc<dyn TrustStore>).unwrap()
}

#[test]
fn the_configuration_offers_http2_and_checks_both() {
    let system = root("system");
    let (certificate, key) = leaf(&system);
    let store = Store::of([("system:a.0", der(&system))]);
    assert_eq!(
        configured(&system, &store).alpn_protocols,
        [b"h2".to_vec(), b"http/1.1".to_vec()]
    );
    let config = configured(&system, &store);
    let groups = config.crypto_provider().kx_groups.iter();
    assert_eq!(
        groups.map(|group| group.name()).collect::<Vec<_>>(),
        [
            NamedGroup::X25519MLKEM768,
            NamedGroup::X25519,
            NamedGroup::secp256r1,
            NamedGroup::secp384r1,
        ]
    );
    for version in VERSIONS {
        let agreed = handshake(
            configured(&system, &store),
            server(&certificate, &key, version),
        );
        assert_eq!(agreed, Ok(Some(b"h2".to_vec())), "{version:?}");
    }
}

#[test]
fn a_handshake_signed_with_another_key_is_refused() {
    let system = root("system");
    let (certificate, _) = leaf(&system);
    let other = KeyPair::generate().unwrap();
    let store = Store::of([("system:a.0", der(&system))]);
    for version in VERSIONS {
        let refused = handshake(
            configured(&system, &store),
            server(&certificate, &other, version),
        );
        assert_eq!(
            refused,
            Err(rustls::Error::InvalidCertificate(
                CertificateError::BadSignature
            )),
            "{version:?}"
        );
    }
}

#[test]
fn a_system_root_the_platform_verifier_does_not_trust_is_not_enough() {
    let system = root("system");
    let (certificate, key) = leaf(&system);
    let store = Store::of([("system:a.0", der(&system))]);
    let refused = handshake(
        configured(&root("other"), &store),
        server(&certificate, &key, &rustls::version::TLS13),
    );
    assert!(
        matches!(refused, Err(rustls::Error::InvalidCertificate(_))),
        "{refused:?}"
    );
    assert_eq!(store.reads(), 0);
}

#[test]
fn a_root_the_platform_verifier_cannot_take_fails_the_configuration() {
    let store = Store::of([]) as Arc<dyn TrustStore>;
    assert!(client_config(&[b"not a certificate".to_vec()], store).is_err());
}

#[test]
fn a_refusal_is_logged_by_its_kind() {
    assert_eq!(
        reason(&UNKNOWN_ISSUER),
        "no system root vouches for the chain"
    );
    assert_eq!(
        reason(&unavailable()),
        "the chain fails the check against the system roots"
    );
}
