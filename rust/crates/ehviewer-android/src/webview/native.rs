//! The native methods of the Java `WebPageClient` and `WebPageProgress`
//! classes: the page callbacks of a `WebView`.

use ehviewer_signin::web_page::{Event, Failure};
use jni::objects::{JClass, JString};
use jni::refs::LoaderContext;
use jni::sys::{jint, jlong};
use jni::{Env, NativeMethod, jni_str, native_method};

use super::Listeners;
use crate::runtime::{Error, Runtime};

const CLIENT: &jni::strings::JNIStr = jni_str!("moe.tarsin.ehviewer.rust.WebPageClient");
const PROGRESS: &jni::strings::JNIStr = jni_str!("moe.tarsin.ehviewer.rust.WebPageProgress");

#[allow(deprecated, reason = "jni native_method! expands Atomic::fetch_update")]
const STARTED: NativeMethod<'static> = native_method! {
    java_type = "moe.tarsin.ehviewer.rust.WebPageClient",
    static fn started(token: jlong, url: java.lang.String),
};

#[allow(deprecated, reason = "jni native_method! expands Atomic::fetch_update")]
const FINISHED: NativeMethod<'static> = native_method! {
    java_type = "moe.tarsin.ehviewer.rust.WebPageClient",
    static fn finished(token: jlong, url: java.lang.String),
};

#[allow(deprecated, reason = "jni native_method! expands Atomic::fetch_update")]
const HISTORY: NativeMethod<'static> = native_method! {
    java_type = "moe.tarsin.ehviewer.rust.WebPageClient",
    static fn history(token: jlong, can_go_back: boolean),
};

#[allow(deprecated, reason = "jni native_method! expands Atomic::fetch_update")]
const FAILED: NativeMethod<'static> = native_method! {
    java_type = "moe.tarsin.ehviewer.rust.WebPageClient",
    static fn failed(token: jlong, code: jint),
};

#[allow(deprecated, reason = "jni native_method! expands Atomic::fetch_update")]
const PROGRESS_CHANGED: NativeMethod<'static> = native_method! {
    java_type = "moe.tarsin.ehviewer.rust.WebPageProgress",
    static fn progress(token: jlong, percent: jint),
};

static LISTENERS: Listeners = Listeners::new();

/// The sinks the native methods report to.
pub(super) fn listeners() -> &'static Listeners {
    &LISTENERS
}

/// Registers the native methods of both classes. Registering twice replaces
/// the methods with themselves.
pub(super) fn register(env: &mut Env<'_>, runtime: &Runtime) -> Result<(), Error> {
    let client = LoaderContext::Loader(runtime.class_loader()).load_class(env, CLIENT, true)?;
    register_class(env, &client, &[STARTED, FINISHED, HISTORY, FAILED])?;
    let progress = LoaderContext::Loader(runtime.class_loader()).load_class(env, PROGRESS, true)?;
    register_class(env, &progress, &[PROGRESS_CHANGED])
}

#[allow(unsafe_code, reason = "registers native methods with the JVM")]
fn register_class(
    env: &mut Env<'_>,
    class: &JClass<'_>,
    methods: &[NativeMethod<'static>],
) -> Result<(), Error> {
    // SAFETY: every method comes from native_method!, which checks the Rust
    // function against the static signature declared for its Java class.
    unsafe { env.register_native_methods(class, methods)? };
    Ok(())
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "native_method! passes the Java references by value"
)]
fn started<'local>(
    env: &mut Env<'local>,
    _class: JClass<'local>,
    token: jlong,
    url: JString<'local>,
) -> Result<(), Error> {
    let url = url.try_to_string(env)?;
    LISTENERS.report(token, Event::Started { url });
    Ok(())
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "native_method! passes the Java references by value"
)]
fn finished<'local>(
    env: &mut Env<'local>,
    _class: JClass<'local>,
    token: jlong,
    url: JString<'local>,
) -> Result<(), Error> {
    let url = url.try_to_string(env)?;
    LISTENERS.report(token, Event::Finished { url });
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
fn failed<'local>(
    _env: &mut Env<'local>,
    _class: JClass<'local>,
    token: jlong,
    code: jint,
) -> Result<(), Error> {
    LISTENERS.report(token, Event::Failed(Failure { code }));
    Ok(())
}

#[allow(clippy::unnecessary_wraps, reason = "native_method! requires a Result")]
fn progress<'local>(
    _env: &mut Env<'local>,
    _class: JClass<'local>,
    token: jlong,
    percent: jint,
) -> Result<(), Error> {
    let percent = u8::try_from(percent.clamp(0, 100)).unwrap_or(100);
    LISTENERS.report(token, Event::Progress { percent });
    Ok(())
}
