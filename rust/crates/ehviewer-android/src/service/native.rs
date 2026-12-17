//! The native methods of the Java `DownloadService` class.

use std::sync::{Arc, OnceLock};

use ehviewer_download::service::{Command, Keep, Step};
use ehviewer_download::{Error as DownloadError, Event, Service};
use jni::NativeMethod;
use jni::objects::{JObject, JString};
use jni::{Env, jni_str, native_method};
use tokio::runtime::Handle;
use tokio::sync::mpsc::UnboundedReceiver;

use super::controller::{Controller, Downloads};
use super::intent::Request;
use super::system::{System, application_class};
use crate::runtime::{Error, Runtime};

#[allow(deprecated, reason = "jni native_method! expands Atomic::fetch_update")]
const CREATE: NativeMethod<'static> = native_method! {
    java_type = "moe.tarsin.ehviewer.rust.DownloadService",
    fn create(),
};

#[allow(deprecated, reason = "jni native_method! expands Atomic::fetch_update")]
const COMMAND: NativeMethod<'static> = native_method! {
    java_type = "moe.tarsin.ehviewer.rust.DownloadService",
    fn command(action: java.lang.String),
};

#[allow(deprecated, reason = "jni native_method! expands Atomic::fetch_update")]
const DESTROY: NativeMethod<'static> = native_method! {
    java_type = "moe.tarsin.ehviewer.rust.DownloadService",
    fn destroy(),
};

/// The controller of the download service on Android.
pub type AndroidController = Controller<System, Service>;

impl Downloads for Service {
    fn created(&self) -> Step {
        Self::created(self)
    }

    fn subscribe(&self) -> UnboundedReceiver<Event> {
        self.manager().library().subscribe()
    }

    fn on_event(&self, event: &Event) -> Step {
        Self::on_event(self, event)
    }

    fn handle(&self, command: Command) -> impl Future<Output = Result<Keep, DownloadError>> + Send {
        Self::handle(self, command)
    }

    fn keep(&self) -> Keep {
        Self::keep(self)
    }
}

static CONTROLLER: OnceLock<Arc<AndroidController>> = OnceLock::new();

/// The installed controller, or `None` before [`install`].
#[must_use]
pub fn controller() -> Option<&'static Arc<AndroidController>> {
    CONTROLLER.get()
}

/// Registers the native methods of the `DownloadService` class and returns
/// the controller of `service`; later calls return the installed controller.
///
/// `tokio` runs the tasks that follow the downloads. The application calls
/// this at startup, before the first download starts.
///
/// # Errors
/// [`Error`] when the class is not in the application or its native methods
/// cannot be registered.
pub fn install(
    runtime: &'static Runtime,
    service: Arc<Service>,
    tokio: Handle,
) -> Result<Arc<AndroidController>, Error> {
    if let Some(controller) = CONTROLLER.get() {
        return Ok(Arc::clone(controller));
    }
    runtime.with_env(|env, _| register(env, runtime))?;
    let controller = Controller::new(Arc::new(System::new(runtime)), service, tokio);
    Ok(Arc::clone(CONTROLLER.get_or_init(|| controller)))
}

#[allow(unsafe_code, reason = "registers native methods with the JVM")]
fn register(env: &mut Env<'_>, runtime: &Runtime) -> Result<(), Error> {
    let class = application_class(
        env,
        runtime,
        jni_str!("moe.tarsin.ehviewer.rust.DownloadService"),
    )?;
    // SAFETY: CREATE, COMMAND and DESTROY come from native_method!, which
    // checks each Rust function against the signature declared in the class:
    // `create()`, `command(String)` and `destroy()`, all returning void.
    unsafe { env.register_native_methods(&class, &[CREATE, COMMAND, DESTROY])? };
    Ok(())
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "native_method! passes the Java references by value"
)]
fn create<'local>(env: &mut Env<'local>, this: JObject<'local>) -> Result<(), Error> {
    if let Some(controller) = CONTROLLER.get() {
        controller.platform().bind(env.new_global_ref(&this)?);
        controller.on_create();
    }
    Ok(())
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "native_method! passes the Java references by value"
)]
fn command<'local>(
    env: &mut Env<'local>,
    _this: JObject<'local>,
    action: JString<'local>,
) -> Result<(), Error> {
    let request = if action.is_null() {
        None
    } else {
        Request::from_action(&action.try_to_string(env)?)
    };
    if let Some(controller) = CONTROLLER.get() {
        controller.on_command(request);
    }
    Ok(())
}

#[allow(clippy::unnecessary_wraps, reason = "native_method! requires a Result")]
fn destroy<'local>(_env: &mut Env<'local>, _this: JObject<'local>) -> Result<(), Error> {
    if let Some(controller) = CONTROLLER.get() {
        controller.on_destroy();
        controller.platform().unbind();
    }
    Ok(())
}
