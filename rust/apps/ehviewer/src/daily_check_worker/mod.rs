//! The native entry of the daily check worker.
//!
//! The scheduler can start the process without an activity, so the worker
//! installs the runtime and starts the process's services itself (see
//! [`crate::entry`]).
//!
//! - `DailyCheckWorker.run`: the native method of the Java worker. It runs the
//!   daily event check on the process's services with the `WebView` session
//!   and posts the notice; its result tells the worker whether the scheduler
//!   retries.

use ehviewer_android::cookies::WebViewCookies;
use ehviewer_android::daily::{self, Notifications, Outcome};
use ehviewer_android::runtime::{Error, Runtime};
use jni::objects::{JClass, JObject};
use jni::{Env, native_method};

use crate::entry::{bootstrap, job_services};
use crate::services::Services;

/// The export of `DailyCheckWorker.run(Context)`; the symbol is the use.
#[allow(
    unsafe_code,
    dead_code,
    deprecated,
    reason = "native_method! exports the JNI symbol of DailyCheckWorker.run through an unsafe attribute and Atomic::fetch_update"
)]
const RUN: jni::NativeMethod<'static> = native_method! {
    java_type = "moe.tarsin.ehviewer.rust.DailyCheckWorker",
    static extern fn run(context: android.content.Context) -> boolean,
};

/// Runs the daily check for the worker and reports whether it succeeded.
#[allow(
    clippy::needless_pass_by_value,
    reason = "native_method! passes the Java references by value"
)]
fn run<'local>(
    env: &mut Env<'local>,
    _class: JClass<'local>,
    context: JObject<'local>,
) -> Result<bool, Error> {
    let runtime = bootstrap(env, &context)?;
    // The services start outside any executor, as their start requires; the
    // check runs on their executor, which also drives the connections it
    // leaves open.
    let outcome = match job_services(Services::start_for_job) {
        Ok(services) => services.handle().block_on(daily::run(
            async || check(services, runtime).await,
            &Notifications::new(runtime),
        )),
        Err(error) => {
            log::error!("daily check: services: {error}");
            Outcome::Retry
        }
    };
    Ok(outcome == Outcome::Success)
}

/// The daily check on the services of the process.
async fn check(
    services: &Services,
    runtime: &'static Runtime,
) -> Result<Option<String>, ehviewer_data::Error> {
    let signed_in = WebViewCookies::new(runtime).jar().has_signed_in();
    let found = services.data.check_dawn(signed_in).await;
    // The system may end a process started for the job as soon as it returns.
    services.flush();
    found
}
