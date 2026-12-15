//! The clipboard: copying text and images, and reading a link.

use ehviewer_effects::clipboard::url_text;
use ehviewer_effects::port::Error as EffectError;
use ehviewer_effects::request::Uri;
use jni::objects::{JObject, JString};
use jni::{Env, JValue, jni_sig, jni_str};

use super::{Android, failure, provider};
use crate::runtime::Error;

/// `ClipboardManager.setPrimaryClip` of a plain text; a sensitive text carries
/// the sensitive extra where the platform has it.
pub(super) fn copy_text(android: &Android, text: &str, sensitive: bool) -> Result<(), EffectError> {
    android
        .runtime
        .with_env(|env, context| {
            let manager = manager(env, context)?;
            let text = env.new_string(text)?;
            let label = JObject::null();
            let clip = env
                .call_static_method(
                    jni_str!("android/content/ClipData"),
                    jni_str!("newPlainText"),
                    jni_sig!(
                        (label: java.lang.CharSequence, text: java.lang.CharSequence)
                            -> android.content.ClipData
                    ),
                    &[JValue::Object(&label), JValue::Object(&text)],
                )?
                .l()?;
            if sensitive && android.sdk.marks_sensitive_clips() {
                mark_sensitive(env, &clip)?;
            }
            set_primary_clip(env, &manager, &clip)
        })
        .map_err(|error| failure("copy text", &error))
}

/// `ClipboardManager.setPrimaryClip` of an image by its address.
pub(super) fn copy_image(android: &Android, image: &Uri) -> Result<(), EffectError> {
    android
        .runtime
        .with_env(|env, context| {
            let manager = manager(env, context)?;
            let resolver = env
                .call_method(
                    context,
                    jni_str!("getContentResolver"),
                    jni_sig!(() -> android.content.ContentResolver),
                    &[],
                )?
                .l()?;
            let label = env.new_string("ehviewer")?;
            let uri = provider::readable(android, env, context, image.as_str())?;
            let clip = env
                .call_static_method(
                    jni_str!("android/content/ClipData"),
                    jni_str!("newUri"),
                    jni_sig!(
                        (
                            resolver: android.content.ContentResolver,
                            label: java.lang.CharSequence,
                            uri: android.net.Uri,
                        ) -> android.content.ClipData
                    ),
                    &[
                        JValue::Object(&resolver),
                        JValue::Object(&label),
                        JValue::Object(&uri),
                    ],
                )?
                .l()?;
            set_primary_clip(env, &manager, &clip)
        })
        .map_err(|error| failure("copy image", &error))
}

/// The text of the clipboard's first item when it can be a link.
pub(super) fn url(android: &Android) -> Option<String> {
    android
        .runtime
        .with_env(|env, context| read(android, env, context))
        .unwrap_or_else(|error| {
            log::warn!("read clipboard: {error}");
            None
        })
}

fn read(
    android: &Android,
    env: &mut Env<'_>,
    context: &JObject<'_>,
) -> Result<Option<String>, Error> {
    let manager = manager(env, context)?;
    let confidence = if android.sdk.classifies_clipboard() {
        confidence(env, &manager)?
    } else {
        None
    };
    let clip = env
        .call_method(
            &manager,
            jni_str!("getPrimaryClip"),
            jni_sig!(() -> android.content.ClipData),
            &[],
        )?
        .l()?;
    if clip.is_null() {
        return Ok(None);
    }
    let count = env
        .call_method(&clip, jni_str!("getItemCount"), jni_sig!(() -> jint), &[])?
        .i()?;
    if count == 0 {
        return Ok(None);
    }
    let item = env
        .call_method(
            &clip,
            jni_str!("getItemAt"),
            jni_sig!("(I)Landroid/content/ClipData$Item;"),
            &[JValue::Int(0)],
        )?
        .l()?;
    let text = env
        .call_method(
            &item,
            jni_str!("coerceToText"),
            jni_sig!((context: android.content.Context) -> java.lang.CharSequence),
            &[JValue::Object(context)],
        )?
        .l()?;
    if text.is_null() {
        return Ok(None);
    }
    let text = env
        .call_method(&text, jni_str!("toString"), jni_sig!(() -> JString), &[])?
        .l()?;
    let text = env.cast_local::<JString<'_>>(text)?.try_to_string(env)?;
    Ok(url_text(&text, confidence))
}

/// The system's score of the clipboard text as a URL, once its
/// classification is complete.
fn confidence(env: &mut Env<'_>, manager: &JObject<'_>) -> Result<Option<f32>, Error> {
    let description = env
        .call_method(
            manager,
            jni_str!("getPrimaryClipDescription"),
            jni_sig!(() -> android.content.ClipDescription),
            &[],
        )?
        .l()?;
    if description.is_null() {
        return Ok(None);
    }
    let status = env
        .call_method(
            &description,
            jni_str!("getClassificationStatus"),
            jni_sig!(() -> jint),
            &[],
        )?
        .i()?;
    let complete = env
        .get_static_field(
            jni_str!("android/content/ClipDescription"),
            jni_str!("CLASSIFICATION_COMPLETE"),
            jni_sig!(jint),
        )?
        .i()?;
    if status != complete {
        return Ok(None);
    }
    let kind = env.new_string("url")?;
    let score = env
        .call_method(
            &description,
            jni_str!("getConfidenceScore"),
            jni_sig!((kind: JString) -> jfloat),
            &[JValue::Object(&kind)],
        )?
        .f()?;
    Ok(Some(score))
}

/// `ClipDescription.setExtras` with the sensitive mark.
fn mark_sensitive(env: &mut Env<'_>, clip: &JObject<'_>) -> Result<(), Error> {
    let description = env
        .call_method(
            clip,
            jni_str!("getDescription"),
            jni_sig!(() -> android.content.ClipDescription),
            &[],
        )?
        .l()?;
    let bundle = env.new_object(
        jni_str!("android/os/PersistableBundle"),
        jni_sig!(() -> void),
        &[],
    )?;
    let key = env.new_string("android.content.extra.IS_SENSITIVE")?;
    env.call_method(
        &bundle,
        jni_str!("putBoolean"),
        jni_sig!((key: JString, value: jboolean) -> void),
        &[JValue::Object(&key), JValue::Bool(true)],
    )?;
    env.call_method(
        &description,
        jni_str!("setExtras"),
        jni_sig!((extras: android.os.PersistableBundle) -> void),
        &[JValue::Object(&bundle)],
    )?;
    Ok(())
}

fn set_primary_clip(
    env: &mut Env<'_>,
    manager: &JObject<'_>,
    clip: &JObject<'_>,
) -> Result<(), Error> {
    env.call_method(
        manager,
        jni_str!("setPrimaryClip"),
        jni_sig!((clip: android.content.ClipData) -> void),
        &[JValue::Object(clip)],
    )?;
    Ok(())
}

/// The `ClipboardManager` system service.
fn manager<'local>(env: &mut Env<'local>, context: &JObject<'_>) -> Result<JObject<'local>, Error> {
    let name = env.new_string("clipboard")?;
    Ok(env
        .call_method(
            context,
            jni_str!("getSystemService"),
            jni_sig!((name: JString) -> java.lang.Object),
            &[JValue::Object(&name)],
        )?
        .l()?)
}
