//! `java.net.ProxySelector.getDefault()` over JNI.

use ehviewer_http::ProxySource;
use jni::objects::{JObject, JString};
use jni::{Env, JValue, jni_sig, jni_str};
use url::Url;

use crate::runtime::{Error, Runtime};

/// The proxy of the system setting, read at every call.
///
/// A failed call is logged without the address and connects directly.
#[derive(Clone, Copy, Debug)]
pub struct SystemProxy {
    runtime: &'static Runtime,
}

impl SystemProxy {
    /// The selector of the installed runtime.
    #[must_use]
    pub const fn new(runtime: &'static Runtime) -> Self {
        Self { runtime }
    }
}

impl ProxySource for SystemProxy {
    fn proxy_for(&self, url: &Url) -> Option<Url> {
        let query = super::query(url);
        self.runtime
            .with_env(|env, _| select(env, &query))
            .inspect_err(|error: &Error| log::error!("system proxy: {}", error.cause()))
            .ok()
            .flatten()
    }
}

fn select(env: &mut Env<'_>, query: &str) -> Result<Option<Url>, Error> {
    let query = env.new_string(query)?;
    let uri = env
        .call_static_method(
            jni_str!("java/net/URI"),
            jni_str!("create"),
            jni_sig!((uri: JString) -> java.net.URI),
            &[JValue::Object(&query)],
        )?
        .l()?;
    let selector = env
        .call_static_method(
            jni_str!("java/net/ProxySelector"),
            jni_str!("getDefault"),
            jni_sig!(() -> java.net.ProxySelector),
            &[],
        )?
        .l()?;
    if selector.is_null() {
        return Ok(None);
    }
    let proxies = env
        .call_method(
            &selector,
            jni_str!("select"),
            jni_sig!((uri: java.net.URI) -> java.util.List),
            &[JValue::Object(&uri)],
        )?
        .l()?;
    if proxies.is_null()
        || env
            .call_method(&proxies, jni_str!("size"), jni_sig!(() -> jint), &[])?
            .i()?
            == 0
    {
        return Ok(None);
    }
    let first = env
        .call_method(
            &proxies,
            jni_str!("get"),
            jni_sig!((index: jint) -> JObject),
            &[JValue::Int(0)],
        )?
        .l()?;
    let kind = env
        .call_method(
            &first,
            jni_str!("type"),
            jni_sig!(() -> java.net.Proxy::Type),
            &[],
        )?
        .l()?;
    let kind = string_of(env, &kind, jni_str!("name"))?;
    if kind != "HTTP" {
        return Ok(None);
    }
    let address = env
        .call_method(
            &first,
            jni_str!("address"),
            jni_sig!(() -> java.net.SocketAddress),
            &[],
        )?
        .l()?;
    let host = string_of(env, &address, jni_str!("getHostString"))?;
    let port = env
        .call_method(&address, jni_str!("getPort"), jni_sig!(() -> jint), &[])?
        .i()?;
    Ok(super::http_proxy(&kind, &host, port))
}

/// The text a method without parameters returns.
fn string_of(
    env: &mut Env<'_>,
    object: &JObject<'_>,
    method: &jni::strings::JNIStr,
) -> Result<String, Error> {
    let text = env
        .call_method(object, method, jni_sig!(() -> JString), &[])?
        .l()?;
    let text = env.cast_local::<JString<'_>>(text)?;
    Ok(text.try_to_string(env)?)
}
