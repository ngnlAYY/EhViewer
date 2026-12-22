//! The native methods of the Java `MainActivity` and
//! `ShortcutsActivity` classes.

use std::sync::OnceLock;

use jni::objects::{JClass, JObject};
use jni::{Env, NativeMethod, jni_str, native_method};

use super::read::received;
use super::{Entries, Entry, Received};
use crate::framework::register_natives;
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
    static fn received(intent: android.content.Intent) -> boolean,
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
        let class = runtime.load_class(env, name)?;
        register_natives(env, &class, &[method])?;
    }
    Ok(())
}

/// Queues the intent the main activity holds, unless it is the launcher's
/// start intent.
fn launch(env: &mut Env<'_>, runtime: &Runtime, entries: &Entries) -> Result<(), Error> {
    let intent = runtime.activity_intent(env)?;
    if !intent.is_null() {
        let received = received(env, &intent)?;
        deliver(received.activity_entry(), entries);
    }
    Ok(())
}

/// Queues `entry`; false when there is none.
fn deliver(entry: Option<Entry>, entries: &Entries) -> bool {
    let delivered = entry.is_some_and(|entry| {
        entries.push(entry);
        true
    });
    apply_shortcuts();
    delivered
}

/// Starts the download commands of the shortcuts that wait, through the
/// download service's controller. Without a controller the shortcuts keep
/// waiting: the application calls this again once its services are up.
pub fn apply_shortcuts() {
    if let (Some(entries), Some(controller)) = (ENTRIES.get(), service::controller()) {
        entries.apply_shortcuts(|command| drop(controller.start(command)));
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
    delivered(env, &intent, Received::activity_entry)
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "native_method! passes the Java references by value"
)]
fn shortcut_received<'local>(
    env: &mut Env<'local>,
    _class: JClass<'local>,
    intent: JObject<'local>,
) -> Result<bool, Error> {
    delivered(env, &intent, Received::entry)
}

/// Queues the entry `entry_of` reads from `intent`; false when Rust holds no
/// queue or the intent makes no entry.
fn delivered(
    env: &mut Env<'_>,
    intent: &JObject<'_>,
    entry_of: fn(&Received) -> Option<Entry>,
) -> Result<bool, Error> {
    let Some(entries) = ENTRIES.get() else {
        return Ok(false);
    };
    let entry = entry_of(&received(env, intent)?);
    Ok(deliver(entry, entries))
}
