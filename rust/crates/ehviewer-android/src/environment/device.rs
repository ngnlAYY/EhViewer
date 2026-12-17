//! What the package manager and the `Build` classes report.

use jni::errors::Error as JniError;
use jni::objects::{JObject, JObjectArray};
use jni::strings::JNIStr;
use jni::{Env, JValue, jni_sig, jni_str};

use super::{Package, text};

/// The application's package: its name from the context, its version from the
/// package manager.
pub(super) fn package(env: &mut Env<'_>, context: &JObject<'_>) -> Result<Package, JniError> {
    let name = env
        .call_method(
            context,
            jni_str!("getPackageName"),
            jni_sig!(() -> JString),
            &[],
        )?
        .l()?;
    let manager = env
        .call_method(
            context,
            jni_str!("getPackageManager"),
            jni_sig!(() -> android.content.pm.PackageManager),
            &[],
        )?
        .l()?;
    let info = env
        .call_method(
            &manager,
            jni_str!("getPackageInfo"),
            jni_sig!((package: JString, flags: jint) -> android.content.pm.PackageInfo),
            &[JValue::Object(&name), JValue::Int(0)],
        )?
        .l()?;
    let version_name = env
        .get_field(&info, jni_str!("versionName"), jni_sig!(JString))?
        .l()?;
    let version_code = env
        .get_field(&info, jni_str!("versionCode"), jni_sig!(jint))?
        .i()?;
    Ok(Package {
        name: text(env, name)?,
        version_name: if version_name.is_null() {
            String::new()
        } else {
            text(env, version_name)?
        },
        version_code,
    })
}

/// The public static fields of `android.os.Build` and
/// `android.os.Build.VERSION`, one `NAME=value` line each; the values of an
/// array field are joined with `, `.
pub(super) fn build_fields(env: &mut Env<'_>) -> Result<String, JniError> {
    let build = static_fields(env, jni_str!("android/os/Build"))?;
    let version = static_fields(env, jni_str!("android/os/Build$VERSION"))?;
    Ok(format!("{build}\n{version}"))
}

fn static_fields(env: &mut Env<'_>, class: &JNIStr) -> Result<String, JniError> {
    let class = env.find_class(class)?;
    let fields = env
        .call_method(
            &class,
            jni_str!("getFields"),
            jni_sig!(() -> java.lang.reflect.Field[]),
            &[],
        )?
        .l()?;
    let fields = env.cast_local::<JObjectArray<'_, JObject<'_>>>(fields)?;
    let mut lines = Vec::new();
    for index in 0..fields.len(env)? {
        let field = fields.get_element(env, index)?;
        let name = env
            .call_method(&field, jni_str!("getName"), jni_sig!(() -> JString), &[])?
            .l()?;
        let value = env
            .call_method(
                &field,
                jni_str!("get"),
                jni_sig!((object: java.lang.Object) -> java.lang.Object),
                &[JValue::Object(&JObject::null())],
            )?
            .l()?;
        let name = text(env, name)?;
        lines.push(format!("{name}={}", value_text(env, &value)?));
    }
    Ok(lines.join("\n"))
}

fn value_text(env: &mut Env<'_>, value: &JObject<'_>) -> Result<String, JniError> {
    if value.is_null() {
        return Ok("null".to_owned());
    }
    let rendered = if env.is_instance_of(value, jni_str!("[Ljava/lang/Object;"))? {
        let joined = env
            .call_static_method(
                jni_str!("java/util/Arrays"),
                jni_str!("toString"),
                jni_sig!((array: java.lang.Object[]) -> JString),
                &[JValue::Object(value)],
            )?
            .l()?;
        let joined = text(env, joined)?;
        joined
            .strip_prefix('[')
            .and_then(|joined| joined.strip_suffix(']'))
            .unwrap_or(&joined)
            .to_owned()
    } else {
        let string = env
            .call_method(value, jni_str!("toString"), jni_sig!(() -> JString), &[])?
            .l()?;
        text(env, string)?
    };
    Ok(rendered)
}
