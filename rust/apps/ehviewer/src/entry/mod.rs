//! The native entry of the main activity.
//!
//! `NativeHost.install(Activity)` is the one call the activity makes before
//! the UI starts: it installs the JNI runtime and the platform TLS trust,
//! registers the native methods of the activity classes and queues the
//! activity's launch intent. `NativeHost.release(Activity)` ends the
//! runtime's reference to a destroyed activity.

use ehviewer_android::runtime::{self, Error};
use ehviewer_android::{entry, trust};
use jni::objects::{JClass, JObject};
use jni::{Env, native_method};

/// The export of `NativeHost.install(Activity)`; the symbol is the use.
#[allow(
    unsafe_code,
    dead_code,
    deprecated,
    reason = "native_method! exports the JNI symbol of NativeHost.install through an unsafe attribute and Atomic::fetch_update"
)]
const INSTALL: jni::NativeMethod<'static> = native_method! {
    java_type = "moe.tarsin.ehviewer.rust.NativeHost",
    static extern fn install(activity: android.app.Activity) -> boolean,
};

/// The export of `NativeHost.release(Activity)`; the symbol is the use.
#[allow(
    unsafe_code,
    dead_code,
    deprecated,
    reason = "native_method! exports the JNI symbol of NativeHost.release through an unsafe attribute and Atomic::fetch_update"
)]
const RELEASE: jni::NativeMethod<'static> = native_method! {
    java_type = "moe.tarsin.ehviewer.rust.NativeHost",
    static extern fn release(activity: android.app.Activity),
};

/// Installs the runtime of `activity`. True when this call created the
/// queue of entries and so queued the activity's launch intent; false when an
/// earlier activity of the process did, and the new activity delivers its own
/// intent.
#[allow(
    clippy::needless_pass_by_value,
    reason = "native_method! passes the Java references by value"
)]
fn install<'local>(
    env: &mut Env<'local>,
    _class: JClass<'local>,
    activity: JObject<'local>,
) -> Result<bool, Error> {
    init_logging();
    let runtime = runtime::install(env, &activity)?;
    // TLS needs the platform trust store before the first connection.
    if let Err(error) = trust::initialize(runtime) {
        log::error!("Android networking prerequisites failed: {error}");
    }
    let first = entry::entries().is_none();
    if let Err(error) = entry::install(runtime) {
        log::error!("Android entry points failed: {error}");
    }
    Ok(first)
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "native_method! passes the Java references by value"
)]
fn release<'local>(
    env: &mut Env<'local>,
    _class: JClass<'local>,
    activity: JObject<'local>,
) -> Result<(), Error> {
    runtime::release(env, &activity)
}

/// Sends the application's errors to logcat; later calls change nothing.
pub(crate) fn init_logging() {
    crate::services::crash::install_log(Box::new(android_logger::AndroidLogger::new(
        android_logger::Config::default()
            .with_tag("EhViewerRust")
            .with_max_level(log::LevelFilter::Trace),
    )));
}
