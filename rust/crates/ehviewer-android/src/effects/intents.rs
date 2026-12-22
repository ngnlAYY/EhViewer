//! Intents: the chooser, a custom tab and the settings screens.

use ehviewer_effects::port::Error as EffectError;
use ehviewer_effects::settings::Screen;
use ehviewer_effects::share::{ChooserTitle, SendIntent};
use ehviewer_i18n::Str;
use jni::{JValue, jni_sig, jni_str};

use super::{Android, provider};
use crate::framework::{catalog, package_name, start_activity};
use crate::saf::parse;

/// `Intent.FLAG_GRANT_READ_URI_PERMISSION`.
const GRANT_READ: i32 = 1;

/// Opens the chooser for `send`: a `send` action with the text, the image as
/// the stream and the data, and the receiver's read grant.
pub(super) fn share(android: &Android, send: &SendIntent) -> Result<(), EffectError> {
    android.activity("share", |env, activity| {
        let action = env.new_string("android.intent.action.SEND")?;
        let intent = env.new_object(
            jni_str!("android/content/Intent"),
            jni_sig!((action: JString) -> void),
            &[JValue::Object(&action)],
        )?;
        let image = match &send.image {
            Some(image) => Some(provider::readable(android, env, activity, image.as_str())?),
            None => None,
        };
        if let Some(image) = &image {
            env.call_method(
                &intent,
                jni_str!("addFlags"),
                jni_sig!((flags: jint) -> android.content.Intent),
                &[JValue::Int(GRANT_READ)],
            )?;
            let name = env.new_string("android.intent.extra.STREAM")?;
            env.call_method(
                &intent,
                jni_str!("putExtra"),
                jni_sig!(
                    (name: JString, value: android.os.Parcelable) -> android.content.Intent
                ),
                &[JValue::Object(&name), JValue::Object(image)],
            )?;
        }
        if let Some(text) = &send.text {
            let name = env.new_string("android.intent.extra.TEXT")?;
            let text = env.new_string(text)?;
            env.call_method(
                &intent,
                jni_str!("putExtra"),
                jni_sig!(
                    (name: JString, value: java.lang.CharSequence) -> android.content.Intent
                ),
                &[JValue::Object(&name), JValue::Object(&text)],
            )?;
        }
        let mime = env.new_string(&send.mime_type)?;
        match &image {
            Some(image) => env.call_method(
                &intent,
                jni_str!("setDataAndType"),
                jni_sig!((uri: android.net.Uri, mime: JString) -> android.content.Intent),
                &[JValue::Object(image), JValue::Object(&mime)],
            )?,
            None => env.call_method(
                &intent,
                jni_str!("setType"),
                jni_sig!((mime: JString) -> android.content.Intent),
                &[JValue::Object(&mime)],
            )?,
        };
        let title = match send.title {
            ChooserTitle::Share => Str::Share,
            ChooserTitle::ShareImage => Str::ShareImage,
        };
        let title = catalog(env, activity)?.text(title);
        let title = env.new_string(title)?;
        let chooser = env
            .call_static_method(
                jni_str!("android/content/Intent"),
                jni_str!("createChooser"),
                jni_sig!(
                    (intent: android.content.Intent, title: java.lang.CharSequence)
                        -> android.content.Intent
                ),
                &[JValue::Object(&intent), JValue::Object(&title)],
            )?
            .l()?;
        Ok(start_activity(env, activity, &chooser)?)
    })
}

/// Opens `url` in a custom tab that shows the page title.
pub(super) fn open_url(android: &Android, url: &str) -> Result<(), EffectError> {
    android.activity("open url", |env, activity| {
        let builder_class = android.runtime.load_class(
            env,
            jni_str!("androidx.browser.customtabs.CustomTabsIntent$Builder"),
        )?;
        let builder = env.new_object(&builder_class, jni_sig!(() -> void), &[])?;
        env.call_method(
            &builder,
            jni_str!("setShowTitle"),
            jni_sig!((value: boolean) -> androidx.browser.customtabs.CustomTabsIntent::Builder),
            &[JValue::Bool(true)],
        )?;
        let tab = env
            .call_method(
                &builder,
                jni_str!("build"),
                jni_sig!(() -> androidx.browser.customtabs.CustomTabsIntent),
                &[],
            )?
            .l()?;
        let uri = parse(env, url)?;
        env.call_method(
            &tab,
            jni_str!("launchUrl"),
            jni_sig!((context: android.content.Context, uri: android.net.Uri) -> void),
            &[JValue::Object(activity), JValue::Object(&uri)],
        )?;
        Ok(())
    })
}

/// Opens `url` with the application that handles it, as `mime` when given.
pub(super) fn open_with(
    android: &Android,
    url: &str,
    mime: Option<&str>,
) -> Result<(), EffectError> {
    android.activity("open with", |env, activity| {
        let action = env.new_string("android.intent.action.VIEW")?;
        let uri = parse(env, url)?;
        let intent = env.new_object(
            jni_str!("android/content/Intent"),
            jni_sig!((action: JString, uri: android.net.Uri) -> void),
            &[JValue::Object(&action), JValue::Object(&uri)],
        )?;
        if let Some(mime) = mime {
            let mime = env.new_string(mime)?;
            env.call_method(
                &intent,
                jni_str!("setDataAndType"),
                jni_sig!((uri: android.net.Uri, mime: JString) -> android.content.Intent),
                &[JValue::Object(&uri), JValue::Object(&mime)],
            )?;
        }
        Ok(start_activity(env, activity, &intent)?)
    })
}

/// Opens a system settings screen; a screen the API level lacks is
/// unsupported.
pub(super) fn open_settings(android: &Android, screen: Screen) -> Result<(), EffectError> {
    if !screen.available(android.sdk) {
        return Err(EffectError::Unsupported);
    }
    android.activity("open settings", |env, activity| {
        let package = package_name(env, activity)?;
        let action = env.new_string(screen.action())?;
        let intent = match screen.data(package) {
            Some(data) => {
                let uri = parse(env, &data)?;
                env.new_object(
                    jni_str!("android/content/Intent"),
                    jni_sig!((action: JString, uri: android.net.Uri) -> void),
                    &[JValue::Object(&action), JValue::Object(&uri)],
                )?
            }
            None => env.new_object(
                jni_str!("android/content/Intent"),
                jni_sig!((action: JString) -> void),
                &[JValue::Object(&action)],
            )?,
        };
        Ok(start_activity(env, activity, &intent)?)
    })
}
