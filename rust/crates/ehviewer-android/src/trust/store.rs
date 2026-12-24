//! The certificates of `AndroidCAStore`.

use ehviewer_http::TrustStore;
use jni::objects::{JByteArray, JObject, JString, JValue};
use jni::{Env, jni_sig, jni_str};

use crate::runtime::{Error, Runtime};

/// The platform's trust store: the system's roots and the user's, each entry
/// under its alias.
#[derive(Clone, Copy, Debug)]
pub struct SystemStore {
    runtime: &'static Runtime,
}

impl SystemStore {
    /// The store of the device.
    #[must_use]
    pub const fn new(runtime: &'static Runtime) -> Self {
        Self { runtime }
    }
}

impl TrustStore for SystemStore {
    fn certificates(&self, wanted: fn(&str) -> bool) -> Result<Vec<Vec<u8>>, String> {
        self.runtime
            .with_env(|env, _| read(env, wanted))
            .map_err(|error: Error| error.cause())
    }
}

/// The DER certificates of the wanted entries. Any failing call fails the
/// whole read.
fn read(env: &mut Env<'_>, wanted: fn(&str) -> bool) -> Result<Vec<Vec<u8>>, Error> {
    let kind = env.new_string("AndroidCAStore")?;
    let store = env
        .call_static_method(
            jni_str!("java/security/KeyStore"),
            jni_str!("getInstance"),
            jni_sig!((kind: JString) -> java.security.KeyStore),
            &[JValue::Object(&kind)],
        )?
        .l()?;
    env.call_method(
        &store,
        jni_str!("load"),
        jni_sig!((parameter: java.security.KeyStore::LoadStoreParameter) -> void),
        &[JValue::Object(&JObject::null())],
    )?;
    let aliases = env
        .call_method(
            &store,
            jni_str!("aliases"),
            jni_sig!(() -> java.util.Enumeration),
            &[],
        )?
        .l()?;
    let mut certificates = Vec::new();
    while env
        .call_method(
            &aliases,
            jni_str!("hasMoreElements"),
            jni_sig!(() -> boolean),
            &[],
        )?
        .z()?
    {
        env.with_local_frame(8, |env| -> Result<(), Error> {
            let alias = env
                .call_method(
                    &aliases,
                    jni_str!("nextElement"),
                    jni_sig!(() -> JObject),
                    &[],
                )?
                .l()?;
            let alias = env.cast_local::<JString<'_>>(alias)?;
            if !wanted(&alias.try_to_string(env)?) {
                return Ok(());
            }
            let certificate = env
                .call_method(
                    &store,
                    jni_str!("getCertificate"),
                    jni_sig!((alias: JString) -> java.security.cert.Certificate),
                    &[JValue::Object(&alias)],
                )?
                .l()?;
            if certificate.is_null() {
                return Ok(());
            }
            let encoded = env
                .call_method(
                    &certificate,
                    jni_str!("getEncoded"),
                    jni_sig!(() -> [jbyte]),
                    &[],
                )?
                .l()?;
            let encoded = env.cast_local::<JByteArray<'_>>(encoded)?;
            certificates.push(env.convert_byte_array(&encoded)?);
            Ok(())
        })?;
    }
    Ok(certificates)
}
