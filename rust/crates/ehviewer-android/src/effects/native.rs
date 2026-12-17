//! The native methods of the Java `EffectResult` and
//! `AuthenticationResult` classes.

use std::sync::OnceLock;

use ehviewer_effects::event::{Event, Sink, Ticket};
use ehviewer_effects::request::Uri;
use jni::objects::{JClass, JString};
use jni::sys::jlong;
use jni::{Env, NativeMethod, jni_str, native_method};

use crate::runtime::{Error, Runtime};

#[allow(deprecated, reason = "jni native_method! expands Atomic::fetch_update")]
const PICKED: NativeMethod<'static> = native_method! {
    java_type = "moe.tarsin.ehviewer.rust.EffectResult",
    static fn picked(ticket: jlong, uri: java.lang.String),
};

#[allow(deprecated, reason = "jni native_method! expands Atomic::fetch_update")]
const PERMISSION: NativeMethod<'static> = native_method! {
    java_type = "moe.tarsin.ehviewer.rust.EffectResult",
    static fn permission(ticket: jlong, granted: boolean),
};

#[allow(deprecated, reason = "jni native_method! expands Atomic::fetch_update")]
const FINISHED: NativeMethod<'static> = native_method! {
    java_type = "moe.tarsin.ehviewer.rust.AuthenticationResult",
    static fn finished(ticket: jlong, succeeded: boolean),
};

static SINK: OnceLock<Sink> = OnceLock::new();

/// Sets where the callbacks send their events; the first sink stays.
pub(super) fn set_sink(sink: Sink) {
    let _ = SINK.set(sink);
}

fn send(event: Event) {
    match SINK.get() {
        Some(sink) => {
            sink.send(event);
        }
        None => log::error!("an effect answer arrived before the effects were installed"),
    }
}

fn ticket_of(number: jlong) -> Ticket {
    Ticket::new(u64::try_from(number).unwrap_or_default())
}

/// Registers the natives of both callback classes.
pub(super) fn register(env: &mut Env<'_>, runtime: &Runtime) -> Result<(), Error> {
    let result = runtime.load_class(env, jni_str!("moe.tarsin.ehviewer.rust.EffectResult"))?;
    register_class(env, &result, &[PICKED, PERMISSION])?;
    let authentication = runtime.load_class(
        env,
        jni_str!("moe.tarsin.ehviewer.rust.AuthenticationResult"),
    )?;
    register_class(env, &authentication, &[FINISHED])
}

#[allow(unsafe_code, reason = "registers native methods with the JVM")]
fn register_class(
    env: &mut Env<'_>,
    class: &JClass<'_>,
    methods: &[NativeMethod<'static>],
) -> Result<(), Error> {
    // SAFETY: PICKED, PERMISSION and FINISHED come from native_method!, which
    // checks each Rust function against the static signature declared in its
    // class: `picked(long, String)`, `permission(long, boolean)` and
    // `finished(long, boolean)`, all returning void.
    unsafe { env.register_native_methods(class, methods)? };
    Ok(())
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "native_method! passes the Java references by value"
)]
fn picked<'local>(
    env: &mut Env<'local>,
    _class: JClass<'local>,
    ticket: jlong,
    uri: JString<'local>,
) -> Result<(), Error> {
    let uri = if uri.is_null() {
        None
    } else {
        Some(Uri::new(uri.try_to_string(env)?))
    };
    send(Event::Picked {
        ticket: ticket_of(ticket),
        uri,
    });
    Ok(())
}

#[allow(
    clippy::needless_pass_by_value,
    clippy::unnecessary_wraps,
    reason = "native_method! passes the Java references by value and requires a Result"
)]
fn permission<'local>(
    _env: &mut Env<'local>,
    _class: JClass<'local>,
    ticket: jlong,
    granted: bool,
) -> Result<(), Error> {
    send(Event::PermissionAnswered {
        ticket: ticket_of(ticket),
        granted,
    });
    Ok(())
}

#[allow(
    clippy::needless_pass_by_value,
    clippy::unnecessary_wraps,
    reason = "native_method! passes the Java references by value and requires a Result"
)]
fn finished<'local>(
    _env: &mut Env<'local>,
    _class: JClass<'local>,
    ticket: jlong,
    succeeded: bool,
) -> Result<(), Error> {
    send(Event::Authenticated {
        ticket: ticket_of(ticket),
        succeeded,
    });
    Ok(())
}
