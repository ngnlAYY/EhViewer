//! The media store: adding, writing, publishing and removing a saved image.

use std::fs::File;
use std::io;
use std::path::PathBuf;

use ehviewer_effects::gallery::{NewImage, Placement};
use ehviewer_effects::port::Error as EffectError;
use ehviewer_effects::request::Uri;
use jni::objects::JObject;
use jni::{Env, JValue, jni_sig, jni_str};

use super::Android;
use crate::documents::DocumentStore;
use crate::framework::java_string;
use crate::runtime::Error;
use crate::saf::{ContentStore, parse, text, with_resolver};

/// The shared pictures directory (`Environment.DIRECTORY_PICTURES`).
pub(super) fn pictures_directory(android: &Android) -> Option<PathBuf> {
    android
        .runtime
        .with_env(|env, _| {
            let name = env.new_string("Pictures")?;
            let file = env
                .call_static_method(
                    jni_str!("android/os/Environment"),
                    jni_str!("getExternalStoragePublicDirectory"),
                    jni_sig!((kind: JString) -> java.io.File),
                    &[JValue::Object(&name)],
                )?
                .l()?;
            if file.is_null() {
                return Ok::<_, Error>(None);
            }
            let path = env
                .call_method(&file, jni_str!("getPath"), jni_sig!(() -> JString), &[])?
                .l()?;
            let path = java_string(env, path)?;
            Ok(Some(PathBuf::from(path)))
        })
        .unwrap_or_else(|error| {
            log::warn!("pictures directory: {error}");
            None
        })
}

/// `ContentResolver.insert` of the record into the external images.
pub(super) fn insert(android: &Android, image: &NewImage) -> Result<Uri, EffectError> {
    let inserted = with_resolver(android.runtime, |env, resolver| {
        let values = env.new_object(
            jni_str!("android/content/ContentValues"),
            jni_sig!(() -> void),
            &[],
        )?;
        put_text(env, &values, "_display_name", &image.display_name)?;
        put_long(env, &values, "date_added", image.date_added)?;
        put_text(env, &values, "mime_type", &image.mime_type)?;
        match &image.placement {
            Placement::Pending { relative_path } => {
                put_text(env, &values, "relative_path", relative_path)?;
                put_int(env, &values, "is_pending", 1)?;
            }
            Placement::Shared { path } => put_text(env, &values, "_data", path)?,
        }
        let collection = env
            .get_static_field(
                jni_str!("android/provider/MediaStore$Images$Media"),
                jni_str!("EXTERNAL_CONTENT_URI"),
                jni_sig!(android.net.Uri),
            )?
            .l()?;
        let uri = env
            .call_method(
                resolver,
                jni_str!("insert"),
                jni_sig!(
                    (uri: android.net.Uri, values: android.content.ContentValues)
                        -> android.net.Uri
                ),
                &[JValue::Object(&collection), JValue::Object(&values)],
            )?
            .l()?;
        if uri.is_null() {
            return Ok(None);
        }
        text(env, &uri).map(Some)
    });
    match inserted {
        Ok(Some(uri)) => Ok(Uri::new(uri)),
        Ok(None) => {
            log::warn!("insert image: the media store refused");
            Err(EffectError::Failed)
        }
        Err(error) => {
            log::warn!("insert image: {error}");
            Err(EffectError::Failed)
        }
    }
}

/// The name the document's provider shows it by.
pub(super) fn display_name(android: &Android, uri: &Uri) -> Option<String> {
    ContentStore::new(android.runtime)
        .display_name(uri.as_str())
        .unwrap_or_else(|error| {
            log::warn!("display name: {error}");
            None
        })
}

/// Opens the document for reading.
pub(super) fn open_for_read(android: &Android, source: &Uri) -> io::Result<File> {
    ContentStore::new(android.runtime).open(source.as_str(), "r")
}

/// Opens the document for writing, replacing its content.
pub(super) fn open_for_write(android: &Android, target: &Uri) -> io::Result<File> {
    ContentStore::new(android.runtime).open(target.as_str(), "wt")
}

/// `DocumentsContract.deleteDocument` of the document.
pub(super) fn delete_document(android: &Android, target: &Uri) -> io::Result<()> {
    ContentStore::new(android.runtime).delete(target.as_str())
}

/// Clears `IS_PENDING`, which makes the image visible to other applications.
pub(super) fn publish(android: &Android, image: &Uri) -> Result<(), EffectError> {
    with_resolver(android.runtime, |env, resolver| {
        let uri = parse(env, image.as_str())?;
        let values = env.new_object(
            jni_str!("android/content/ContentValues"),
            jni_sig!(() -> void),
            &[],
        )?;
        put_int(env, &values, "is_pending", 0)?;
        let none = JObject::null();
        env.call_method(
            resolver,
            jni_str!("update"),
            jni_sig!((uri: android.net.Uri, content_values: android.content.ContentValues, text: JString, values: JString[]) -> jint),
            &[
                JValue::Object(&uri),
                JValue::Object(&values),
                JValue::Object(&none),
                JValue::Object(&none),
            ],
        )?;
        Ok(())
    })
    .map_err(|error| refused("publish image", &error))
}

/// `ContentResolver.delete` of the image.
pub(super) fn delete(android: &Android, image: &Uri) -> Result<(), EffectError> {
    with_resolver(android.runtime, |env, resolver| {
        let uri = parse(env, image.as_str())?;
        let none = JObject::null();
        env.call_method(
            resolver,
            jni_str!("delete"),
            jni_sig!((uri: android.net.Uri, text: JString, values: JString[]) -> jint),
            &[
                JValue::Object(&uri),
                JValue::Object(&none),
                JValue::Object(&none),
            ],
        )?;
        Ok(())
    })
    .map_err(|error| refused("delete image", &error))
}

fn refused(what: &str, error: &io::Error) -> EffectError {
    log::warn!("{what}: {error}");
    EffectError::Failed
}

/// `ContentValues.put(String, String)`.
fn put_text(env: &mut Env<'_>, values: &JObject<'_>, key: &str, value: &str) -> Result<(), Error> {
    let key = env.new_string(key)?;
    let value = env.new_string(value)?;
    env.call_method(
        values,
        jni_str!("put"),
        jni_sig!((text: JString, text2: JString) -> void),
        &[JValue::Object(&key), JValue::Object(&value)],
    )?;
    Ok(())
}

/// `ContentValues.put(String, Long)`.
fn put_long(env: &mut Env<'_>, values: &JObject<'_>, key: &str, value: i64) -> Result<(), Error> {
    let key = env.new_string(key)?;
    let boxed = env
        .call_static_method(
            jni_str!("java/lang/Long"),
            jni_str!("valueOf"),
            jni_sig!((value: jlong) -> java.lang.Long),
            &[JValue::Long(value)],
        )?
        .l()?;
    env.call_method(
        values,
        jni_str!("put"),
        jni_sig!((text: JString, long: java.lang.Long) -> void),
        &[JValue::Object(&key), JValue::Object(&boxed)],
    )?;
    Ok(())
}

/// `ContentValues.put(String, Integer)`.
fn put_int(env: &mut Env<'_>, values: &JObject<'_>, key: &str, value: i32) -> Result<(), Error> {
    let key = env.new_string(key)?;
    let boxed = env
        .call_static_method(
            jni_str!("java/lang/Integer"),
            jni_str!("valueOf"),
            jni_sig!((value: jint) -> java.lang.Integer),
            &[JValue::Int(value)],
        )?
        .l()?;
    env.call_method(
        values,
        jni_str!("put"),
        jni_sig!((text: JString, integer: java.lang.Integer) -> void),
        &[JValue::Object(&key), JValue::Object(&boxed)],
    )?;
    Ok(())
}
