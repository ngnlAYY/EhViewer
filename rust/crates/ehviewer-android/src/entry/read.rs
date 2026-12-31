//! `android.content.Intent` read into [`Received`].

use jni::objects::{JObject, JString};
use jni::{Env, JValue, jni_sig, jni_str};

use super::received::ACTION_SEND;
use super::{Data, Received};
use crate::runtime::Error;
use crate::service::OPEN_DOWNLOADS_ACTION;

const EXTRA_TEXT: &str = "android.intent.extra.TEXT";
const EXTRA_STREAM: &str = "android.intent.extra.STREAM";
const CLEAR_EXTRA: &str = crate::service::CLEAR_EXTRA;

pub(super) fn received(env: &mut Env<'_>, intent: &JObject<'_>) -> Result<Received, Error> {
    let action = optional_string(env, intent, "getAction")?;
    let mime_type = optional_string(env, intent, "getType")?;
    let data = env
        .call_method(
            intent,
            jni_str!("getData"),
            jni_sig!(() -> android.net.Uri),
            &[],
        )?
        .l()?;
    let data = if data.is_null() {
        None
    } else {
        Some(Data {
            text: optional_string(env, &data, "toString")?.unwrap_or_default(),
            scheme: optional_string(env, &data, "getScheme")?,
            path: optional_string(env, &data, "getPath")?,
        })
    };
    // Any application can send an intent, and below API 33 one extra of a class
    // of its own makes the first read of any extra throw. So the extras stay
    // unread where the action needs none.
    let (mut text, mut stream, mut clear) = (None, None, false);
    match action.as_deref() {
        Some(ACTION_SEND) => {
            text = string_extra(env, intent, EXTRA_TEXT)?;
            stream = parcelable_text(env, intent, EXTRA_STREAM)?;
        }
        Some(OPEN_DOWNLOADS_ACTION) => clear = boolean_extra(env, intent, CLEAR_EXTRA)?,
        _ => {}
    }
    Ok(Received {
        action,
        data,
        mime_type,
        text,
        stream,
        clear,
    })
}

/// A method of `object` without arguments that returns a string or null.
fn optional_string(
    env: &mut Env<'_>,
    object: &JObject<'_>,
    method: &'static str,
) -> Result<Option<String>, Error> {
    let name = jni::strings::JNIString::new(method);
    let value = env
        .call_method(object, &name, jni_sig!(() -> JString), &[])?
        .l()?;
    string_of(env, value)
}

fn string_of(env: &mut Env<'_>, value: JObject<'_>) -> Result<Option<String>, Error> {
    if value.is_null() {
        return Ok(None);
    }
    let text = env.cast_local::<JString<'_>>(value)?;
    Ok(Some(text.try_to_string(env)?))
}

fn string_extra(
    env: &mut Env<'_>,
    intent: &JObject<'_>,
    name: &str,
) -> Result<Option<String>, Error> {
    let name = env.new_string(name)?;
    let value = env
        .call_method(
            intent,
            jni_str!("getStringExtra"),
            jni_sig!((name: JString) -> JString),
            &[JValue::Object(&name)],
        )?
        .l()?;
    string_of(env, value)
}

fn parcelable_text(
    env: &mut Env<'_>,
    intent: &JObject<'_>,
    name: &str,
) -> Result<Option<String>, Error> {
    let name = env.new_string(name)?;
    let value = env
        .call_method(
            intent,
            jni_str!("getParcelableExtra"),
            jni_sig!((name: JString) -> android.os.Parcelable),
            &[JValue::Object(&name)],
        )?
        .l()?;
    if value.is_null() {
        return Ok(None);
    }
    optional_string(env, &value, "toString")
}

fn boolean_extra(env: &mut Env<'_>, intent: &JObject<'_>, name: &str) -> Result<bool, Error> {
    let name = env.new_string(name)?;
    Ok(env
        .call_method(
            intent,
            jni_str!("getBooleanExtra"),
            jni_sig!((name: JString, default: boolean) -> boolean),
            &[JValue::Object(&name), JValue::Bool(false)],
        )?
        .z()?)
}
