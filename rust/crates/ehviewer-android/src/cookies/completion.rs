//! The platform callback of `CookieManager.removeAllCookies`.

use jni::NativeMethod;
use jni::objects::JClass;
use jni::refs::LoaderContext;
use jni::sys::jlong;
use jni::{Env, JValue, jni_sig, jni_str, native_method};
use tokio::sync::oneshot;

use crate::runtime::{Error, Runtime};

#[allow(deprecated, reason = "jni native_method! expands Atomic::fetch_update")]
const COMPLETE: NativeMethod<'static> = native_method! {
    java_type = "moe.tarsin.ehviewer.rust.CookieCompletion",
    static fn complete(token: jlong),
};

/// Removes every `WebView` cookie and returns once the platform reports it.
///
/// The removal starts on the Java main thread, whose `Looper` receives the
/// callback. A start that fails is logged and returns at once.
pub(super) async fn remove_all(runtime: &'static Runtime) {
    let (sender, receiver) = oneshot::channel::<()>();
    let token = Box::into_raw(Box::new(sender)) as jlong;
    runtime.run_on_main_thread(move || {
        if let Err(error) = runtime.with_env(|env, _| start(env, runtime, token)) {
            log::error!("WebView cookie removal: {error}");
            reclaim(token);
        }
    });
    // An error means the removal did not start and its sender was dropped.
    let _ = receiver.await;
}

fn start(env: &mut Env<'_>, runtime: &Runtime, token: jlong) -> Result<(), Error> {
    let class = LoaderContext::Loader(runtime.class_loader()).load_class(
        env,
        jni_str!("moe.tarsin.ehviewer.rust.CookieCompletion"),
        true,
    )?;
    register(env, &class)?;
    let callback = env.new_object(
        &class,
        jni_sig!((token: jlong) -> void),
        &[JValue::Long(token)],
    )?;
    let manager = env
        .call_static_method(
            jni_str!("android/webkit/CookieManager"),
            jni_str!("getInstance"),
            jni_sig!(() -> android.webkit.CookieManager),
            &[],
        )?
        .l()?;
    env.call_method(
        &manager,
        jni_str!("removeAllCookies"),
        jni_sig!((callback: android.webkit.ValueCallback) -> void),
        &[JValue::Object(&callback)],
    )?;
    Ok(())
}

#[allow(unsafe_code, reason = "registers a native method with the JVM")]
fn register(env: &mut Env<'_>, class: &JClass<'_>) -> Result<(), Error> {
    // SAFETY: COMPLETE comes from native_method!, which checks the Rust
    // function against the static `(J)V` signature of `complete` declared
    // in CookieCompletion.
    unsafe { env.register_native_methods(class, &[COMPLETE])? };
    Ok(())
}

/// Frees the sender of a removal whose callback will never run.
#[allow(unsafe_code, reason = "takes back the sender behind a callback token")]
fn reclaim(token: jlong) {
    // SAFETY: the token is the `Box<oneshot::Sender<()>>` pointer `remove_all`
    // made. It is reclaimed here only when the removal failed to start, so
    // the callback that would reclaim it too never runs.
    drop(unsafe { Box::from_raw(token as *mut oneshot::Sender<()>) });
}

#[allow(
    unsafe_code,
    clippy::unnecessary_wraps,
    reason = "takes back the sender behind a callback token; native_method! requires a Result"
)]
fn complete<'local>(
    _env: &mut Env<'local>,
    _class: JClass<'local>,
    token: jlong,
) -> Result<(), Error> {
    // SAFETY: the token is the `Box<oneshot::Sender<()>>` pointer `remove_all`
    // made. `CookieCompletion` passes it back once, from the callback of the
    // one removal it was created for.
    let sender = unsafe { Box::from_raw(token as *mut oneshot::Sender<()>) };
    let _ = sender.send(());
    Ok(())
}
