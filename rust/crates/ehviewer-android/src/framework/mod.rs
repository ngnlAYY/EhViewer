//! The platform calls that several adapters make, each written once.

use std::path::Path;
use std::sync::OnceLock;

use ehviewer_i18n::Catalog;
use jni::errors::Error as JniError;
use jni::objects::{JClass, JObject, JString};
use jni::sys::jint;
use jni::{Env, JValue, NativeMethod, jni_sig, jni_str};

use crate::runtime::{Error, Runtime};

/// `PackageManager.PERMISSION_GRANTED`.
const PERMISSION_GRANTED: jint = 0;

/// The first API level with a list of locales in the configuration.
const LOCALE_LIST_SDK: u32 = 24;

/// Runs `cleanup` after `result`, also when a Java exception is pending, during
/// which JNI calls are refused: the exception is set aside for `cleanup` and
/// thrown again. The failure of `result` comes before that of `cleanup`.
pub(crate) fn after<T>(
    env: &mut Env<'_>,
    result: Result<T, Error>,
    cleanup: impl FnOnce(&mut Env<'_>) -> Result<(), Error>,
) -> Result<T, Error> {
    let pending = env.exception_occurred();
    env.exception_clear();
    let cleaned = cleanup(env);
    if let Some(thrown) = pending {
        env.exception_clear();
        // Success is reported as `Error::JavaException`; `result` carries it.
        let _ = env.throw(thrown);
    }
    let value = result?;
    cleaned?;
    Ok(value)
}

/// The text of `object`, a Java string that is not null.
pub(crate) fn java_string(env: &mut Env<'_>, object: JObject<'_>) -> Result<String, JniError> {
    let string = env.cast_local::<JString<'_>>(object)?;
    string.try_to_string(env)
}

/// The text of `object`, a Java string or null.
pub(crate) fn optional_java_string(
    env: &mut Env<'_>,
    object: JObject<'_>,
) -> Result<Option<String>, JniError> {
    if object.is_null() {
        return Ok(None);
    }
    java_string(env, object).map(Some)
}

/// `Build.VERSION.SDK_INT`.
pub(crate) fn sdk_int(env: &mut Env<'_>) -> Result<u32, JniError> {
    let level = env
        .get_static_field(
            jni_str!("android/os/Build$VERSION"),
            jni_str!("SDK_INT"),
            jni_sig!(jint),
        )?
        .i()?;
    Ok(u32::try_from(level).unwrap_or_default())
}

/// `Context.getPackageName`, read once per process.
pub(crate) fn package_name(
    env: &mut Env<'_>,
    context: &JObject<'_>,
) -> Result<&'static str, JniError> {
    static PACKAGE: OnceLock<String> = OnceLock::new();
    if let Some(name) = PACKAGE.get() {
        return Ok(name);
    }
    let name = env
        .call_method(
            context,
            jni_str!("getPackageName"),
            jni_sig!(() -> JString),
            &[],
        )?
        .l()?;
    let name = java_string(env, name)?;
    Ok(PACKAGE.get_or_init(|| name))
}

/// `Context.getSystemService`.
pub(crate) fn system_service<'local>(
    env: &mut Env<'local>,
    context: &JObject<'_>,
    name: &str,
) -> Result<JObject<'local>, JniError> {
    let name = env.new_string(name)?;
    env.call_method(
        context,
        jni_str!("getSystemService"),
        jni_sig!((name: JString) -> java.lang.Object),
        &[JValue::Object(&name)],
    )?
    .l()
}

/// `Context.getResources`.
fn resources<'local>(
    env: &mut Env<'local>,
    context: &JObject<'_>,
) -> Result<JObject<'local>, JniError> {
    env.call_method(
        context,
        jni_str!("getResources"),
        jni_sig!(() -> android.content.res.Resources),
        &[],
    )?
    .l()
}

/// The identifier of the resource `name` of `kind` in the package `package`, 0
/// when there is none.
pub(crate) fn resource_id(
    env: &mut Env<'_>,
    context: &JObject<'_>,
    name: &str,
    kind: &str,
    package: &str,
) -> Result<jint, JniError> {
    let resources = resources(env, context)?;
    let name = env.new_string(name)?;
    let kind = env.new_string(kind)?;
    let package = env.new_string(package)?;
    env.call_method(
        &resources,
        jni_str!("getIdentifier"),
        jni_sig!((name: JString, kind: JString, package: JString) -> jint),
        &[
            JValue::Object(&name),
            JValue::Object(&kind),
            JValue::Object(&package),
        ],
    )?
    .i()
}

/// Registers `methods` with the Java class `class`. Registering a method again
/// replaces it with itself. Every method must come from `native_method!`.
#[allow(unsafe_code, reason = "registers native methods with the JVM")]
pub(crate) fn register_natives(
    env: &mut Env<'_>,
    class: &JClass<'_>,
    methods: &[NativeMethod<'static>],
) -> Result<(), JniError> {
    // SAFETY: every entry comes from native_method!, which checks the Rust
    // function, its receiver or class parameter included, against the
    // declaration written in Rust; the JVM matches only name and descriptor with
    // the Java method, so each declaration is `static` exactly when the Java
    // method is.
    unsafe { env.register_native_methods(class, methods) }
}

/// The string catalog of the languages `context` shows its resources in: the
/// locales of its configuration, which hold the application's language when the
/// platform applies one to the context.
pub(crate) fn catalog(env: &mut Env<'_>, context: &JObject<'_>) -> Result<Catalog, JniError> {
    let resources = resources(env, context)?;
    let configuration = env
        .call_method(
            &resources,
            jni_str!("getConfiguration"),
            jni_sig!(() -> android.content.res.Configuration),
            &[],
        )?
        .l()?;
    let tags = if sdk_int(env)? >= LOCALE_LIST_SDK {
        let locales = env
            .call_method(
                &configuration,
                jni_str!("getLocales"),
                jni_sig!(() -> android.os.LocaleList),
                &[],
            )?
            .l()?;
        env.call_method(
            &locales,
            jni_str!("toLanguageTags"),
            jni_sig!(() -> JString),
            &[],
        )?
        .l()?
    } else {
        let locale = env
            .get_field(
                &configuration,
                jni_str!("locale"),
                jni_sig!(java.util.Locale),
            )?
            .l()?;
        env.call_method(
            &locale,
            jni_str!("toLanguageTag"),
            jni_sig!(() -> JString),
            &[],
        )?
        .l()?
    };
    let tags = java_string(env, tags)?;
    Ok(Catalog::for_tags(&tags.split(',').collect::<Vec<_>>()))
}

/// Whether `ContextCompat.checkSelfPermission` reports `permission` as granted.
pub(crate) fn permission_granted(
    env: &mut Env<'_>,
    runtime: &Runtime,
    context: &JObject<'_>,
    permission: &str,
) -> Result<bool, Error> {
    let class = runtime.load_class(env, jni_str!("androidx.core.content.ContextCompat"))?;
    let permission = env.new_string(permission)?;
    let state = env
        .call_static_method(
            &class,
            jni_str!("checkSelfPermission"),
            jni_sig!((context: android.content.Context, permission: JString) -> jint),
            &[JValue::Object(context), JValue::Object(&permission)],
        )?
        .i()?;
    Ok(state == PERMISSION_GRANTED)
}

/// `FileProvider.getUriForFile`: the content address of the file at `path` over
/// the provider `authority`.
pub(crate) fn file_provider_uri<'local>(
    env: &mut Env<'local>,
    runtime: &Runtime,
    context: &JObject<'_>,
    authority: &str,
    path: &Path,
) -> Result<JObject<'local>, Error> {
    let authority = env.new_string(authority)?;
    let path = env.new_string(path.to_string_lossy())?;
    let file = env.new_object(
        jni_str!("java/io/File"),
        jni_sig!((path: JString) -> void),
        &[JValue::Object(&path)],
    )?;
    let provider = runtime.load_class(env, jni_str!("androidx.core.content.FileProvider"))?;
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

/// `Context.startActivity`.
pub(crate) fn start_activity(
    env: &mut Env<'_>,
    context: &JObject<'_>,
    intent: &JObject<'_>,
) -> Result<(), JniError> {
    env.call_method(
        context,
        jni_str!("startActivity"),
        jni_sig!((intent: android.content.Intent) -> void),
        &[JValue::Object(intent)],
    )?;
    Ok(())
}

/// `NotificationManagerCompat.from(context)`.
pub(crate) fn notification_manager<'local>(
    env: &mut Env<'local>,
    runtime: &Runtime,
    context: &JObject<'_>,
) -> Result<JObject<'local>, Error> {
    let class = runtime.load_class(env, jni_str!("androidx.core.app.NotificationManagerCompat"))?;
    Ok(env
        .call_static_method(
            &class,
            jni_str!("from"),
            jni_sig!((context: android.content.Context) -> androidx.core.app.NotificationManagerCompat),
            &[JValue::Object(context)],
        )?
        .l()?)
}

/// Creates a notification channel through `manager`; creating an existing
/// channel changes nothing.
pub(crate) fn create_channel(
    env: &mut Env<'_>,
    runtime: &Runtime,
    manager: &JObject<'_>,
    id: &str,
    name: &str,
    importance: jint,
) -> Result<(), Error> {
    let class = runtime.load_class(
        env,
        jni_str!("androidx.core.app.NotificationChannelCompat$Builder"),
    )?;
    let id = env.new_string(id)?;
    let name = env.new_string(name)?;
    let builder = env.new_object(
        &class,
        jni_sig!((id: JString, importance: jint) -> void),
        &[JValue::Object(&id), JValue::Int(importance)],
    )?;
    env.call_method(
        &builder,
        jni_str!("setName"),
        jni_sig!((name: java.lang.CharSequence) -> androidx.core.app.NotificationChannelCompat::Builder),
        &[JValue::Object(&name)],
    )?;
    let channel = env
        .call_method(
            &builder,
            jni_str!("build"),
            jni_sig!(() -> androidx.core.app.NotificationChannelCompat),
            &[],
        )?
        .l()?;
    env.call_method(
        manager,
        jni_str!("createNotificationChannel"),
        jni_sig!((channel: androidx.core.app.NotificationChannelCompat) -> void),
        &[JValue::Object(&channel)],
    )?;
    Ok(())
}
