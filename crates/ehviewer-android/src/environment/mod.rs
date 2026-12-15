//! The application's directories and the device's facts, read through JNI.

use std::path::PathBuf;

use jni::errors::Error as JniError;
use jni::objects::{JObject, JObjectArray, JString};
use jni::{Env, JValue, jni_sig, jni_str};

mod device;
mod zone;

use crate::runtime::{Error, Runtime};

pub use zone::offset_seconds;

/// The application's package.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Package {
    /// The application ID.
    pub name: String,
    /// The version name; empty when the package has none.
    pub version_name: String,
    /// The version code.
    pub version_code: i32,
}

/// What the application and the device report about themselves.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Environment {
    /// The application's private files directory.
    pub files_dir: PathBuf,
    /// The application's private cache directory.
    pub cache_dir: PathBuf,
    /// The application's directory on shared storage, when it is mounted.
    pub external_files_dir: Option<PathBuf>,
    /// The application's cache directory on shared storage, when there is one.
    pub external_cache_dir: Option<PathBuf>,
    /// The directory of the primary shared storage volume.
    pub external_storage_dir: PathBuf,
    /// The application's cache directory on every shared storage volume, the
    /// ones that are mounted.
    pub external_cache_dirs: Vec<PathBuf>,
    /// The application's package.
    pub package: Package,
    /// The public fields of `Build` and `Build.VERSION`, one `NAME=value` line
    /// each.
    pub build_fields: String,
    /// The version name of the `WebView` package, such as `131.0.6778.39`.
    ///
    /// Read through `WebViewCompat`, which also answers on API 23 to 25.
    pub webview_version: String,
    /// The Android API level.
    pub sdk: u32,
    /// The display width in pixels.
    pub screen_width: u32,
    /// The display height in pixels.
    pub screen_height: u32,
    /// The most bytes the application's heap may grow to.
    pub max_memory: i64,
    /// The device's RAM in bytes.
    pub total_memory: i64,
    /// Whether the device is a low-RAM device.
    pub low_ram: bool,
    /// The block size of the file system that holds the application's data.
    pub page_size: i64,
    /// The default locale, such as `en_US`.
    pub locale: String,
}

/// Reads the environment of the installed runtime.
///
/// # Errors
/// [`Error`] when a platform call fails or a required value is missing.
pub fn read(runtime: &Runtime) -> Result<Environment, Error> {
    runtime.with_env(|env, context| {
        let files_dir = absolute_path(env, context, jni_str!("getFilesDir"))?;
        let cache_dir = absolute_path(env, context, jni_str!("getCacheDir"))?;
        let external_files_dir = if external_storage_mounted(env)? {
            let directory = env
                .call_method(
                    context,
                    jni_str!("getExternalFilesDir"),
                    jni_sig!((kind: JString) -> java.io.File),
                    &[JValue::Object(&JObject::null())],
                )?
                .l()?;
            optional_path(env, &directory)?
        } else {
            None
        };
        let external_cache = env
            .call_method(
                context,
                jni_str!("getExternalCacheDir"),
                jni_sig!(() -> java.io.File),
                &[],
            )?
            .l()?;
        let external_cache_dir = optional_path(env, &external_cache)?;
        let (screen_width, screen_height) = screen(env, context)?;
        let manager = system_service(env, context, "activity")?;
        let info = env.new_object(
            jni_str!("android/app/ActivityManager$MemoryInfo"),
            jni_sig!(() -> void),
            &[],
        )?;
        env.call_method(
            &manager,
            jni_str!("getMemoryInfo"),
            jni_sig!((info: android.app.ActivityManager::MemoryInfo) -> void),
            &[JValue::Object(&info)],
        )?;
        let total_memory = env
            .get_field(&info, jni_str!("totalMem"), jni_sig!(jlong))?
            .j()?;
        let low_ram = env
            .call_method(
                &manager,
                jni_str!("isLowRamDevice"),
                jni_sig!(() -> boolean),
                &[],
            )?
            .z()?;
        let max_memory = max_memory(env)?;
        let page_size = block_size(env, &files_dir)?;
        Ok(Environment {
            files_dir,
            cache_dir,
            external_files_dir,
            external_cache_dir,
            external_storage_dir: external_storage_dir(env)?,
            external_cache_dirs: external_cache_dirs(env, context)?,
            package: device::package(env, context)?,
            build_fields: device::build_fields(env)?,
            webview_version: webview_version(runtime, env, context)?,
            sdk: sdk(env)?,
            screen_width,
            screen_height,
            max_memory,
            total_memory,
            low_ram,
            page_size,
            locale: locale(env)?,
        })
    })
}

fn text(env: &mut Env<'_>, object: JObject<'_>) -> Result<String, JniError> {
    let string = env.cast_local::<JString<'_>>(object)?;
    string.try_to_string(env)
}

fn path_of(env: &mut Env<'_>, file: &JObject<'_>) -> Result<PathBuf, JniError> {
    let path = env
        .call_method(
            file,
            jni_str!("getAbsolutePath"),
            jni_sig!(() -> JString),
            &[],
        )?
        .l()?;
    Ok(PathBuf::from(text(env, path)?))
}

fn absolute_path(
    env: &mut Env<'_>,
    context: &JObject<'_>,
    getter: &'static jni::strings::JNIStr,
) -> Result<PathBuf, JniError> {
    let file = env
        .call_method(context, getter, jni_sig!(() -> java.io.File), &[])?
        .l()?;
    path_of(env, &file)
}

fn system_service<'local>(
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

/// The version name of the current `WebView` package, through
/// `WebViewCompat.getCurrentWebViewPackage`. The class is the application's:
/// a thread the JVM did not start finds it through the application's class
/// loader only.
fn webview_version(
    runtime: &Runtime,
    env: &mut Env<'_>,
    context: &JObject<'_>,
) -> Result<String, Error> {
    let class = runtime.load_class(env, jni_str!("androidx.webkit.WebViewCompat"))?;
    let package = env
        .call_static_method(
            &class,
            jni_str!("getCurrentWebViewPackage"),
            jni_sig!((context: android.content.Context) -> android.content.pm.PackageInfo),
            &[JValue::Object(context)],
        )?
        .l()?;
    if package.is_null() {
        return Err(JniError::NullPtr("WebView package").into());
    }
    let version = env
        .get_field(&package, jni_str!("versionName"), jni_sig!(JString))?
        .l()?;
    if version.is_null() {
        return Err(JniError::NullPtr("WebView version name").into());
    }
    Ok(text(env, version)?)
}

/// `Environment.getExternalStorageDirectory`.
fn external_storage_dir(env: &mut Env<'_>) -> Result<PathBuf, JniError> {
    let file = env
        .call_static_method(
            jni_str!("android/os/Environment"),
            jni_str!("getExternalStorageDirectory"),
            jni_sig!(() -> java.io.File),
            &[],
        )?
        .l()?;
    path_of(env, &file)
}

/// `Context.getExternalCacheDirs`, without the volumes that are not mounted.
fn external_cache_dirs(env: &mut Env<'_>, context: &JObject<'_>) -> Result<Vec<PathBuf>, JniError> {
    let files = env
        .call_method(
            context,
            jni_str!("getExternalCacheDirs"),
            jni_sig!(() -> java.io.File[]),
            &[],
        )?
        .l()?;
    let files = env.cast_local::<JObjectArray<'_, JObject<'_>>>(files)?;
    let mut directories = Vec::new();
    for index in 0..files.len(env)? {
        let file = files.get_element(env, index)?;
        if let Some(path) = optional_path(env, &file)? {
            directories.push(path);
        }
    }
    Ok(directories)
}

/// Whether shared storage is mounted for reading and writing.
fn external_storage_mounted(env: &mut Env<'_>) -> Result<bool, JniError> {
    let state = env
        .call_static_method(
            jni_str!("android/os/Environment"),
            jni_str!("getExternalStorageState"),
            jni_sig!(() -> JString),
            &[],
        )?
        .l()?;
    Ok(text(env, state)? == "mounted")
}

/// The path of `file`, or `None` when it is null.
fn optional_path(env: &mut Env<'_>, file: &JObject<'_>) -> Result<Option<PathBuf>, JniError> {
    if file.is_null() {
        Ok(None)
    } else {
        path_of(env, file).map(Some)
    }
}

fn sdk(env: &mut Env<'_>) -> Result<u32, JniError> {
    let level = env
        .get_static_field(
            jni_str!("android/os/Build$VERSION"),
            jni_str!("SDK_INT"),
            jni_sig!(jint),
        )?
        .i()?;
    Ok(u32::try_from(level).unwrap_or_default())
}

fn screen(env: &mut Env<'_>, context: &JObject<'_>) -> Result<(u32, u32), JniError> {
    let resources = env
        .call_method(
            context,
            jni_str!("getResources"),
            jni_sig!(() -> android.content.res.Resources),
            &[],
        )?
        .l()?;
    let metrics = env
        .call_method(
            &resources,
            jni_str!("getDisplayMetrics"),
            jni_sig!(() -> android.util.DisplayMetrics),
            &[],
        )?
        .l()?;
    let mut pixels = |name: &'static jni::strings::JNIStr| -> Result<u32, JniError> {
        let value = env.get_field(&metrics, name, jni_sig!(jint))?.i()?;
        Ok(u32::try_from(value).unwrap_or_default())
    };
    Ok((
        pixels(jni_str!("widthPixels"))?,
        pixels(jni_str!("heightPixels"))?,
    ))
}

fn max_memory(env: &mut Env<'_>) -> Result<i64, JniError> {
    let runtime = env
        .call_static_method(
            jni_str!("java/lang/Runtime"),
            jni_str!("getRuntime"),
            jni_sig!(() -> java.lang.Runtime),
            &[],
        )?
        .l()?;
    env.call_method(&runtime, jni_str!("maxMemory"), jni_sig!(() -> jlong), &[])?
        .j()
}

fn block_size(env: &mut Env<'_>, directory: &std::path::Path) -> Result<i64, JniError> {
    let path = env.new_string(directory.to_string_lossy())?;
    let stat = env.new_object(
        jni_str!("android/os/StatFs"),
        jni_sig!((path: JString) -> void),
        &[JValue::Object(&path)],
    )?;
    env.call_method(
        &stat,
        jni_str!("getBlockSizeLong"),
        jni_sig!(() -> jlong),
        &[],
    )?
    .j()
}

fn locale(env: &mut Env<'_>) -> Result<String, JniError> {
    let locale = env
        .call_static_method(
            jni_str!("java/util/Locale"),
            jni_str!("getDefault"),
            jni_sig!(() -> java.util.Locale),
            &[],
        )?
        .l()?;
    let name = env
        .call_method(&locale, jni_str!("toString"), jni_sig!(() -> JString), &[])?
        .l()?;
    text(env, name)
}
