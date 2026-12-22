//! The application's language through `AppCompatDelegate`.

use ehviewer_effects::language::AppLanguage;
use ehviewer_effects::port::Outcome;
use jni::objects::JObject;
use jni::{Env, JValue, jni_sig, jni_str};

use super::Android;
use crate::framework::java_string;
use crate::runtime::{Error, Runtime};

/// `AppCompatDelegate.setApplicationLocales` on the main thread; the system's
/// language is the empty list.
pub(super) fn set(android: &Android, language: &AppLanguage) -> Outcome {
    let runtime = android.runtime;
    let tag = language.tag().map(str::to_owned);
    android.on_main(
        "set language",
        move |env, _| {
            let list = locale_list(env, runtime, tag.as_deref())?;
            let delegate =
                runtime.load_class(env, jni_str!("androidx.appcompat.app.AppCompatDelegate"))?;
            env.call_static_method(
                &delegate,
                jni_str!("setApplicationLocales"),
                jni_sig!((locale_list_compat: androidx.core.os.LocaleListCompat) -> void),
                &[JValue::Object(&list)],
            )?;
            Ok(())
        },
        || {},
    );
    Outcome::Done
}

/// The language of the first application locale.
pub(super) fn get(android: &Android) -> AppLanguage {
    let runtime = android.runtime;
    runtime
        .with_env(|env, _| read(env, runtime))
        .unwrap_or_else(|error| {
            log::warn!("read language: {error}");
            AppLanguage::System
        })
}

fn read(env: &mut Env<'_>, runtime: &Runtime) -> Result<AppLanguage, Error> {
    let delegate = runtime.load_class(env, jni_str!("androidx.appcompat.app.AppCompatDelegate"))?;
    let list = env
        .call_static_method(
            &delegate,
            jni_str!("getApplicationLocales"),
            jni_sig!(() -> androidx.core.os.LocaleListCompat),
            &[],
        )?
        .l()?;
    let locale = env
        .call_method(
            &list,
            jni_str!("get"),
            jni_sig!((value: jint) -> java.util.Locale),
            &[JValue::Int(0)],
        )?
        .l()?;
    if locale.is_null() {
        return Ok(AppLanguage::System);
    }
    let language = text(env, &locale, jni_str!("getLanguage"))?;
    let country = text(env, &locale, jni_str!("getCountry"))?;
    Ok(AppLanguage::from_locale(Some(&language), &country))
}

fn text(
    env: &mut Env<'_>,
    locale: &JObject<'_>,
    getter: &jni::strings::JNIStr,
) -> Result<String, Error> {
    let value = env
        .call_method(locale, getter, jni_sig!(() -> JString), &[])?
        .l()?;
    Ok(java_string(env, value)?)
}

/// `LocaleListCompat.forLanguageTags` of `tag`, or the empty list.
fn locale_list<'local>(
    env: &mut Env<'local>,
    runtime: &Runtime,
    tag: Option<&str>,
) -> Result<JObject<'local>, Error> {
    let class = runtime.load_class(env, jni_str!("androidx.core.os.LocaleListCompat"))?;
    Ok(match tag {
        Some(tag) => {
            let tag = env.new_string(tag)?;
            env.call_static_method(
                &class,
                jni_str!("forLanguageTags"),
                jni_sig!((text: JString) -> androidx.core.os.LocaleListCompat),
                &[JValue::Object(&tag)],
            )?
            .l()?
        }
        None => env
            .call_static_method(
                &class,
                jni_str!("getEmptyLocaleList"),
                jni_sig!(() -> androidx.core.os.LocaleListCompat),
                &[],
            )?
            .l()?,
    })
}
