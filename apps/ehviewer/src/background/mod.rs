//! Background jobs the platform scheduler starts in the application process.
//!
//! The scheduler can start the process without an activity, so a job builds
//! only what it needs from the application context: the settings file, the
//! cookie store, the transport and the database, never the download queue or
//! the scratch directory the running application owns.
//!
//! - `DailyCheckWorker.run`: the native method of the Java worker. It installs
//!   the JNI runtime and the platform TLS trust when the process has none,
//!   runs the daily event check with the `WebView` session and posts the
//!   notice; its result tells the worker whether the scheduler retries.

use std::sync::Arc;

use ehviewer_android::daily::{self, Notifications, Outcome};
use ehviewer_android::runtime::{self, Error, Runtime};
use ehviewer_android::{cookies::WebViewCookies, trust};
use ehviewer_data::Data;
use ehviewer_data::clock::UtcClock;
use ehviewer_database::schema::Database;
use ehviewer_engine::Engine;
use ehviewer_http::Config;
use ehviewer_preferences::store::PreferencesFile;
use ehviewer_storage::writer;
use jni::objects::{JClass, JObject};
use jni::{Env, native_method};
use tokio::runtime::Builder;

use crate::services::android::Android;
use crate::services::{Error as ServicesError, Host, Layout, Startup};

/// The export of `DailyCheckWorker.run(Context)`; the symbol is the use.
#[allow(
    unsafe_code,
    dead_code,
    reason = "native_method! exports the JNI symbol of DailyCheckWorker.run through an unsafe attribute"
)]
const RUN: jni::NativeMethod<'static> = native_method! {
    java_type = "moe.tarsin.ehviewer.rust.prototype.DailyCheckWorker",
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
    crate::bootstrap::init_logging();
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

/// The daily check over data services built for this run.
async fn check(runtime: &'static Runtime) -> Result<Option<String>, ServicesError> {
    let host = Android::installed()?;
    let environment = host.environment();
    let layout = Layout::of(environment);
    layout.create()?;
    let preferences = PreferencesFile::new(&layout.settings);
    let startup = Startup::from_preferences(&preferences.read()?)?;
    let mut config = Config::new(environment.chrome_version.clone());
    config.desktop_site = startup.desktop_site;
    let engine = Engine::new(config, host.cookies())?;
    let data = Data::new(
        engine,
        writer::open(&layout.database, Database::Eh, &environment.database)?,
        preferences,
        Arc::new(UtcClock),
    );
    let signed_in = WebViewCookies::new(runtime).jar().has_signed_in();
    Ok(data.check_dawn(signed_in).await?)
}
