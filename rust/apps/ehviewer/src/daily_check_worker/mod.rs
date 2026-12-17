//! The native entry of the daily check worker.
//!
//! The scheduler can start the process without an activity, so the worker
//! starts the process's services itself (see [`process`]); a process an
//! activity started already has them.
//!
//! - `DailyCheckWorker.run`: the native method of the Java worker. It installs
//!   the JNI runtime and the platform TLS trust when the process has none,
//!   runs the daily event check on the process's services with the `WebView`
//!   session and posts the notice; its result tells the worker whether the
//!   scheduler retries.

use std::fmt;
use std::sync::Arc;

use ehviewer_android::daily::{self, Notifications, Outcome};
use ehviewer_android::runtime::{self, Error, Runtime};
use ehviewer_android::{cookies::WebViewCookies, trust};
use jni::objects::{JClass, JObject};
use jni::{Env, native_method};
use tokio::runtime::Builder;

use crate::services::android::Android;
use crate::services::{Error as ServicesError, Services, process};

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

/// Why the daily check failed.
enum Failure {
    /// The process's services did not start.
    Services(&'static ServicesError),
    /// The check itself failed.
    Check(ehviewer_data::Error),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Services(error) => write!(f, "services: {error}"),
            Self::Check(error) => write!(f, "check: {error}"),
        }
    }
}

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
    crate::entry::init_logging();
    let runtime = runtime::install_context(env, &context)?;
    trust::initialize(runtime)?;
    // The worker thread has no executor; the check runs to completion on it.
    let outcome = match Builder::new_current_thread().enable_all().build() {
        Ok(executor) => executor.block_on(daily::run(
            async || check(runtime).await,
            &Notifications::new(runtime),
        )),
        Err(error) => {
            log::error!("daily check executor: {error}");
            Outcome::Retry
        }
    };
    Ok(outcome == Outcome::Success)
}

/// The daily check on the services of the process, started for the job when
/// the process has none.
async fn check(runtime: &'static Runtime) -> Result<Option<String>, Failure> {
    let services: &Arc<Services> = process()
        .services(|| {
            let host = Android::installed()?;
            Services::start_for_job(&host)
        })
        .map_err(Failure::Services)?;
    let signed_in = WebViewCookies::new(runtime).jar().has_signed_in();
    services
        .data
        .check_dawn(signed_in)
        .await
        .map_err(Failure::Check)
}
