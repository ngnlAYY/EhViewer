//! The native entries of the main activity and the download service.
//!
//! The system can start the process without an activity, for the download
//! service or the daily check worker, so those entries install the runtime
//! and start the process's services themselves; a process an activity started
//! already has both.
//!
//! `NativeHost.install(Activity)` is the one call the activity makes before
//! the UI starts: it installs the JNI runtime and the platform TLS trust,
//! registers the native methods of the activity classes and queues the
//! activity's launch intent. `NativeHost.release(Activity)` ends the
//! runtime's reference to a destroyed activity.
//! `DownloadService.attach(Context)` is the call the service makes before its
//! lifecycle natives, which the started services register.

use std::sync::Arc;

use ehviewer_android::runtime::{self, Error};
use ehviewer_android::{entry, trust};
use jni::objects::{JClass, JObject};
use jni::{Env, native_method};

use crate::services::android::Android;
use crate::services::{Error as ServicesError, Host, Services, process};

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

/// The export of `DownloadService.attach(Context)`; the symbol is the use.
#[allow(
    unsafe_code,
    dead_code,
    deprecated,
    reason = "native_method! exports the JNI symbol of DownloadService.attach through an unsafe attribute and Atomic::fetch_update"
)]
const ATTACH: jni::NativeMethod<'static> = native_method! {
    java_type = "moe.tarsin.ehviewer.rust.DownloadService",
    static extern fn attach(context: android.content.Context),
};

/// Installs what a process without an activity lacks: the log, the JNI runtime
/// and the platform TLS trust. Later calls change nothing.
pub(crate) fn bootstrap(
    env: &mut Env<'_>,
    context: &JObject<'_>,
) -> Result<&'static runtime::Runtime, Error> {
    init_logging();
    let runtime = runtime::install_context(env, context)?;
    trust::initialize(runtime)?;
    Ok(runtime)
}

/// The services of the process, started by `start` for a background job when
/// the process has none.
pub(crate) fn job_services(
    start: fn(&dyn Host) -> Result<Services, ServicesError>,
) -> Result<&'static Arc<Services>, &'static ServicesError> {
    process().services(|| start(&Android::installed()?))
}

/// Starts the services, which register the natives of the download service. A
/// failure leaves them unregistered and the service stops itself.
#[allow(
    clippy::needless_pass_by_value,
    clippy::unnecessary_wraps,
    reason = "native_method! passes the Java references by value and requires a Result"
)]
fn attach<'local>(
    env: &mut Env<'local>,
    _class: JClass<'local>,
    context: JObject<'local>,
) -> Result<(), Error> {
    match bootstrap(env, &context) {
        Ok(_) => {
            if let Err(error) = job_services(Services::start_for_service) {
                log::error!("download service: services: {error}");
            }
        }
        Err(error) => log::error!("download service: {error}"),
    }
    Ok(())
}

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
fn init_logging() {
    crate::services::crash::install_log(Box::new(android_logger::AndroidLogger::new(
        android_logger::Config::default()
            .with_tag("EhViewerRust")
            .with_max_level(log::LevelFilter::Trace),
    )));
}
