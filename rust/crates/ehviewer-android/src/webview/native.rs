//! The native methods of the Java `WebPageClient` class: the page callbacks
//! of a `WebView`.

use ehviewer_signin::web_page::Event;
use jni::objects::JClass;
use jni::sys::jlong;
use jni::{Env, NativeMethod, jni_str, native_method};

use super::Listeners;
use crate::framework::register_natives;
use crate::runtime::{Error, Runtime};

const CLIENT: &jni::strings::JNIStr = jni_str!("moe.tarsin.ehviewer.rust.WebPageClient");

#[allow(deprecated, reason = "jni native_method! expands Atomic::fetch_update")]
const STARTED: NativeMethod<'static> = native_method! {
    java_type = "moe.tarsin.ehviewer.rust.WebPageClient",
    static fn started(token: jlong),
};

#[allow(deprecated, reason = "jni native_method! expands Atomic::fetch_update")]
const FINISHED: NativeMethod<'static> = native_method! {
    java_type = "moe.tarsin.ehviewer.rust.WebPageClient",
    static fn finished(token: jlong),
};

#[allow(deprecated, reason = "jni native_method! expands Atomic::fetch_update")]
const HISTORY: NativeMethod<'static> = native_method! {
    java_type = "moe.tarsin.ehviewer.rust.WebPageClient",
    static fn history(token: jlong, can_go_back: boolean),
};

#[allow(deprecated, reason = "jni native_method! expands Atomic::fetch_update")]
const GONE: NativeMethod<'static> = native_method! {
    java_type = "moe.tarsin.ehviewer.rust.WebPageClient",
    static fn gone(token: jlong),
};

static LISTENERS: Listeners = Listeners::new();

/// The sinks the native methods report to.
pub(super) fn listeners() -> &'static Listeners {
    &LISTENERS
}

/// Registers the native methods of the class. Registering twice replaces the
/// methods with themselves.
pub(super) fn register(env: &mut Env<'_>, runtime: &Runtime) -> Result<(), Error> {
    let client = runtime.load_class(env, CLIENT)?;
    register_natives(env, &client, &[STARTED, FINISHED, HISTORY, GONE])?;
    Ok(())
}

#[allow(clippy::unnecessary_wraps, reason = "native_method! requires a Result")]
fn started<'local>(
    _env: &mut Env<'local>,
    _class: JClass<'local>,
    token: jlong,
) -> Result<(), Error> {
    LISTENERS.report(token, Event::Started);
    Ok(())
}

#[allow(clippy::unnecessary_wraps, reason = "native_method! requires a Result")]
fn finished<'local>(
    _env: &mut Env<'local>,
    _class: JClass<'local>,
    token: jlong,
) -> Result<(), Error> {
    LISTENERS.report(token, Event::Finished);
    Ok(())
}

#[allow(clippy::unnecessary_wraps, reason = "native_method! requires a Result")]
fn history<'local>(
    _env: &mut Env<'local>,
    _class: JClass<'local>,
    token: jlong,
    can_go_back: bool,
) -> Result<(), Error> {
    LISTENERS.report(token, Event::History { can_go_back });
    Ok(())
}

#[allow(clippy::unnecessary_wraps, reason = "native_method! requires a Result")]
fn gone<'local>(_env: &mut Env<'local>, _class: JClass<'local>, token: jlong) -> Result<(), Error> {
    LISTENERS.report(token, Event::Gone);
    Ok(())
}
