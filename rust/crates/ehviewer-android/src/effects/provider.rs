//! Files the application hands to other applications.

use jni::objects::{JObject, JString};
use jni::{Env, JValue, jni_sig, jni_str};

use super::Android;
use crate::provider::{authority, file_of};
use crate::runtime::Error;
use crate::saf::parse;

/// The address another application can read: a `file:` address becomes the
/// content address `FileProvider.getUriForFile` gives over the provider of
/// the manifest; any other address is parsed as it is.
pub(super) fn readable<'local>(
    android: &Android,
    env: &mut Env<'local>,
    context: &JObject<'_>,
    address: &str,
) -> Result<JObject<'local>, Error> {
    let Some(path) = file_of(address) else {
        return parse(env, address);
    };
    let package = env
        .call_method(
            context,
            jni_str!("getPackageName"),
            jni_sig!(() -> JString),
            &[],
        )?
        .l()?;
    let package = env.cast_local::<JString<'_>>(package)?.try_to_string(env)?;
    let authority = env.new_string(authority(&package))?;
    let path = env.new_string(path.to_string_lossy())?;
    let file = env.new_object(
        jni_str!("java/io/File"),
        jni_sig!((path: JString) -> void),
        &[JValue::Object(&path)],
    )?;
    let provider = android
        .runtime
        .load_class(env, jni_str!("androidx.core.content.FileProvider"))?;
    Ok(env
        .call_static_method(
            &provider,
            jni_str!("getUriForFile"),
            jni_sig!(
                (context: android.content.Context, authority: JString, file: java.io.File)
                    -> android.net.Uri
            ),
            &[
                JValue::Object(context),
                JValue::Object(&authority),
                JValue::Object(&file),
            ],
        )?
        .l()?)
}
