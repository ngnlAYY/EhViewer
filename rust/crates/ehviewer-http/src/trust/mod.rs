//! TLS trust that leaves out the roots the user installed.
//!
//! The platform verifier judges each chain first. A chain it accepts must then
//! also reach a root of the platform's own store, so the second check only
//! refuses. A failure of it never falls back to the first verdict.

use std::fmt;
use std::sync::{Arc, Mutex};

use ehviewer_locks::Locked;
use rustls::client::WebPkiServerVerifier;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::CryptoProvider;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{
    CertificateError, ClientConfig, DigitallySignedStruct, DistinguishedName, RootCertStore,
    SignatureScheme,
};

/// The first Android API level on which user-installed roots are refused; on
/// earlier levels the platform trusts them for every application.
const USER_ROOTS_REFUSED_SINCE: u32 = 24;

/// The store a client at API level `sdk` checks against: `store`, or none
/// where user-installed roots are trusted.
#[must_use]
pub fn store_at(sdk: u32, store: Arc<dyn TrustStore>) -> Option<Arc<dyn TrustStore>> {
    (sdk >= USER_ROOTS_REFUSED_SINCE).then_some(store)
}

/// The certificates of the platform's trust store.
pub trait TrustStore: fmt::Debug + Send + Sync {
    /// The DER certificates of the entries whose alias `wanted` accepts.
    ///
    /// # Errors
    /// What failed, without certificate contents.
    fn certificates(&self, wanted: fn(&str) -> bool) -> Result<Vec<Vec<u8>>, String>;
}

/// `AndroidCAStore` names a root of the system `system:…` and one the user
/// installed `user:…`.
fn is_system(alias: &str) -> bool {
    alias.starts_with("system:")
}

/// The configuration of a client that trusts what both the platform verifier
/// and the system roots of `store` accept.
pub(crate) fn client_config(
    extra_roots: &[Vec<u8>],
    store: Arc<dyn TrustStore>,
) -> Result<ClientConfig, rustls::Error> {
    let provider = CryptoProvider::get_default()
        .cloned()
        .unwrap_or_else(|| Arc::new(rustls::crypto::aws_lc_rs::default_provider()));
    let verifier = SystemRootsOnly {
        platform: platform(extra_roots, Arc::clone(&provider))?,
        store,
        provider: Arc::clone(&provider),
        system: Mutex::new(None),
    };
    let mut config = ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(rustls::ALL_VERSIONS)?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth();
    // reqwest sets no protocols on a configuration it did not build.
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Ok(config)
}

#[cfg(not(target_os = "android"))]
fn platform(
    extra_roots: &[Vec<u8>],
    provider: Arc<CryptoProvider>,
) -> Result<rustls_platform_verifier::Verifier, rustls::Error> {
    rustls_platform_verifier::Verifier::new_with_extra_roots(
        extra_roots.iter().cloned().map(CertificateDer::from),
        provider,
    )
}

#[cfg(target_os = "android")]
fn platform(
    extra_roots: &[Vec<u8>],
    provider: Arc<CryptoProvider>,
) -> Result<rustls_platform_verifier::Verifier, rustls::Error> {
    if !extra_roots.is_empty() {
        return Err(rustls::Error::General(
            "the Android verifier takes no extra roots".to_owned(),
        ));
    }
    rustls_platform_verifier::Verifier::new(provider)
}

/// A chain passes when `platform` accepts it and it reaches a system root of
/// `store`; everything else is `platform`'s.
#[derive(Debug)]
struct SystemRootsOnly<P> {
    platform: P,
    store: Arc<dyn TrustStore>,
    provider: Arc<CryptoProvider>,
    /// The verifier over the system roots, built at the first chain the
    /// platform accepts. A failed build is not kept.
    system: Mutex<Option<Arc<WebPkiServerVerifier>>>,
}

impl<P> SystemRootsOnly<P> {
    fn system(&self) -> Result<Arc<WebPkiServerVerifier>, String> {
        let mut built = self.system.locked();
        if let Some(verifier) = built.as_ref() {
            return Ok(Arc::clone(verifier));
        }
        let certificates = self.store.certificates(is_system)?;
        let mut roots = RootCertStore::empty();
        let (read, unreadable) =
            roots.add_parsable_certificates(certificates.into_iter().map(CertificateDer::from));
        log::info!("TLS: {read} system roots, {unreadable} unreadable");
        let provider = Arc::clone(&self.provider);
        let verifier = WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider)
            .build()
            .map_err(|error| error.to_string())?;
        *built = Some(Arc::clone(&verifier));
        Ok(verifier)
    }
}

/// Why a chain failed the system roots, naming nothing of the certificates.
fn reason(error: &rustls::Error) -> &'static str {
    match error {
        rustls::Error::InvalidCertificate(CertificateError::UnknownIssuer) => {
            "no system root vouches for the chain"
        }
        _ => "the chain fails the check against the system roots",
    }
}

impl<P: ServerCertVerifier> ServerCertVerifier for SystemRootsOnly<P> {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let verified = self.platform.verify_server_cert(
            end_entity,
            intermediates,
            server_name,
            ocsp_response,
            now,
        )?;
        let host = server_name.to_str();
        let system = self.system().map_err(|cause| {
            log::warn!("TLS: {host} refused: system roots unavailable: {cause}");
            rustls::Error::General("system roots unavailable".to_owned())
        })?;
        // The platform verifier has judged revocation, so no response is passed.
        system
            .verify_server_cert(end_entity, intermediates, server_name, &[], now)
            .inspect_err(|error| log::warn!("TLS: {host} refused: {}", reason(error)))?;
        Ok(verified)
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.platform.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.platform.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.platform.supported_verify_schemes()
    }

    fn requires_raw_public_keys(&self) -> bool {
        self.platform.requires_raw_public_keys()
    }

    fn root_hint_subjects(&self) -> Option<&[DistinguishedName]> {
        self.platform.root_hint_subjects()
    }
}

#[cfg(test)]
mod tests;
