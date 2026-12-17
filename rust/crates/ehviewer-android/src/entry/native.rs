//! The native methods of the Java `MainActivity` and
//! `ShortcutsActivity` classes.

use std::sync::OnceLock;

use jni::objects::{JClass, JObject};
use jni::refs::LoaderContext;
use jni::{Env, NativeMethod, jni_str, native_method};

use super::read::received;
use super::{Entries, Entry};
use crate::runtime::{Error, Runtime};
use crate::service;

#[allow(deprecated, reason = "jni native_method! expands Atomic::fetch_update")]
const MAIN_RECEIVED: NativeMethod<'static> = native_method! {
    java_type = "moe.tarsin.ehviewer.rust.MainActivity",
    fn received(intent: android.content.Intent) -> boolean,
    fn = main_received,
};

#[allow(deprecated, reason = "jni native_method! expands Atomic::fetch_update")]
const SHORTCUT_RECEIVED: NativeMethod<'static> = native_method! {
    java_type = "moe.tarsin.ehviewer.rust.ShortcutsActivity",
    fn received(intent: android.content.Intent) -> boolean,
    fn = shortcut_received,
};

static ENTRIES: OnceLock<Entries> = OnceLock::new();

/// The entries the activities delivered, or `None` before [`install`].
#[must_use]
pub fn entries() -> Option<&'static Entries> {
    ENTRIES.get()
}

/// Registers the native methods of the activities, queues the intent that
/// started the main activity and returns the queue; later calls return the
/// installed queue.
///
/// The application calls this at startup, on the thread that owns the
/// activity reference `runtime` was installed with.
///
/// # Errors
/// [`Error`] when an activity class is not in the application, its native
/// methods cannot be registered or the launch intent cannot be read.
pub fn install(runtime: &'static Runtime) -> Result<&'static Entries, Error> {
    if let Some(entries) = ENTRIES.get() {
        return Ok(entries);
    }
    let entries = ENTRIES.get_or_init(Entries::new);
    runtime.with_env(|env, _| register(env, runtime))?;
    runtime.with_env(|env, _| launch(env, runtime, entries))?;
    Ok(entries)
}

fn register(env: &mut Env<'_>, runtime: &Runtime) -> Result<(), Error> {
    for (name, method) in [
        (
            jni_str!("moe.tarsin.ehviewer.rust.MainActivity"),
            MAIN_RECEIVED,
        ),
        (
            jni_str!("moe.tarsin.ehviewer.rust.ShortcutsActivity"),
            SHORTCUT_RECEIVED,
        ),
    ] {
        let class = LoaderContext::Loader(runtime.class_loader()).load_class(env, name, true)?;
        register_class(env, &class, method)?;
    }
    Ok(())
}

#[allow(unsafe_code, reason = "registers native methods with the JVM")]
fn register_class(
    env: &mut Env<'_>,
    class: &JClass<'_>,
    method: NativeMethod<'static>,
) -> Result<(), Error> {
    // SAFETY: MAIN_RECEIVED and SHORTCUT_RECEIVED come from native_method!,
    // which checks each Rust function against the signature declared in its
    // class: `received(Intent)`, returning boolean.
    unsafe { env.register_native_methods(class, &[method])? };
    Ok(())
}

/// Queues the intent the main activity holds, unless it is the launcher's
/// start intent.
fn launch(env: &mut Env<'_>, runtime: &Runtime, entries: &Entries) -> Result<(), Error> {
    let intent = runtime.activity_intent(env)?;
    if !intent.is_null() {
        deliver(env, &intent, entries)?;
    }
    Ok(())
}

fn deliver(env: &mut Env<'_>, intent: &JObject<'_>, entries: &Entries) -> Result<bool, Error> {
    let entry: Option<Entry> = received(env, intent)?.entry();
    let delivered = entry.is_some_and(|entry| {
        entries.push(entry);
        true
    });
    apply_shortcuts();
    Ok(delivered)
}

/// Starts the download commands of the shortcuts that wait, through the
/// download service's controller. Without a controller the shortcuts keep
/// waiting: the application calls this again once its services are up.
pub fn apply_shortcuts() {
    if let (Some(entries), Some(controller)) = (ENTRIES.get(), service::controller()) {
        entries.apply_shortcuts(|command| controller.start(command));
    }
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "native_method! passes the Java references by value"
)]
fn main_received<'local>(
    env: &mut Env<'local>,
    _this: JObject<'local>,
    intent: JObject<'local>,
) -> Result<bool, Error> {
    delivered(env, &intent)
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "native_method! passes the Java references by value"
)]
fn shortcut_received<'local>(
    env: &mut Env<'local>,
    _this: JObject<'local>,
    intent: JObject<'local>,
) -> Result<bool, Error> {
    delivered(env, &intent)
}

/// Queues the entry of `intent`; false when Rust holds no queue or the
/// intent makes no entry.
fn delivered(env: &mut Env<'_>, intent: &JObject<'_>) -> Result<bool, Error> {
    ENTRIES
        .get()
        .map_or(Ok(false), |entries| deliver(env, intent, entries))
}
