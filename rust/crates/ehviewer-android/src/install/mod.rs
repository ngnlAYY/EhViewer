//! The platform calls of the package install: the file provider URI, the
//! installer intent, the install permission and its settings screen.
//!
//! `ehviewer_updater::install::Flow` decides which call comes next; this
//! module only makes them. The intents start from the application context in a
//! new task.

use ehviewer_updater::install::{UnknownSources, View};
use jni::objects::{JObject, JString};
use jni::{Env, JValue, jni_sig, jni_str};

use crate::runtime::{Error, Runtime};

/// The calls of the installer, over the installed runtime.
#[derive(Clone, Copy, Debug)]
pub struct Installer {
    runtime: &'static Runtime,
}

impl Installer {
    /// The installer of the installed runtime.
    #[must_use]
    pub const fn new(runtime: &'static Runtime) -> Self {
        Self { runtime }
    }

    /// The application id, `Context.getPackageName`.
    ///
    /// # Errors
    /// [`Error`] when the call fails.
    pub fn package_name(self) -> Result<String, Error> {
        self.runtime.with_env(|env, context| {
            let name = env
                .call_method(
                    context,
                    jni_str!("getPackageName"),
                    jni_sig!(() -> JString),
                    &[],
                )?
                .l()?;
            let name = env.cast_local::<JString<'_>>(name)?;
            Ok(name.try_to_string(env)?)
        })
    }

    /// Whether the application may request package installs
    /// (`PackageManager.canRequestPackageInstalls`, API 26 and later).
    ///
    /// # Errors
    /// [`Error`] when the call fails.
    pub fn can_request_package_installs(self) -> Result<bool, Error> {
        self.runtime.with_env(|env, context| {
            let manager = env
                .call_method(
                    context,
                    jni_str!("getPackageManager"),
                    jni_sig!(() -> android.content.pm.PackageManager),
                    &[],
                )?
                .l()?;
            Ok(env
                .call_method(
                    &manager,
                    jni_str!("canRequestPackageInstalls"),
                    jni_sig!(() -> boolean),
                    &[],
                )?
                .z()?)
        })
    }

    /// Starts the installer on the package of `view`: the file's content URI
    /// from the application's `FileProvider`, the view action, the type of a
    /// package and the flags of the view.
    ///
    /// # Errors
    /// [`Error`] when a call fails, such as a file outside the provider's
    /// paths or no activity that installs packages.
    pub fn start(self, view: &View) -> Result<(), Error> {
        self.runtime.with_env(|env, context| {
            let path = env.new_string(view.file.to_string_lossy())?;
            let file = env.new_object(
                jni_str!("java/io/File"),
                jni_sig!((path: JString) -> void),
                &[JValue::Object(&path)],
            )?;
            let authority = env.new_string(&view.authority)?;
            let provider = self
                .runtime
                .load_class(env, jni_str!("androidx.core.content.FileProvider"))?;
            let uri = env
                .call_static_method(
                    &provider,
                    jni_str!("getUriForFile"),
                    jni_sig!((context: android.content.Context, authority: JString, file: java.io.File) -> android.net.Uri),
                    &[
                        JValue::Object(context),
                        JValue::Object(&authority),
                        JValue::Object(&file),
                    ],
                )?
                .l()?;
            let action = env.new_string(view.action())?;
            let intent = env.new_object(
                jni_str!("android/content/Intent"),
                jni_sig!((action: JString) -> void),
                &[JValue::Object(&action)],
            )?;
            add_flags(env, &intent, view.flags())?;
            let mime = env.new_string(view.mime_type())?;
            env.call_method(
                &intent,
                jni_str!("setDataAndType"),
                jni_sig!((uri: android.net.Uri, mime: JString) -> android.content.Intent),
                &[JValue::Object(&uri), JValue::Object(&mime)],
            )?;
            start_activity(env, context, &intent)
        })
    }

    /// Opens the settings screen where the user allows the application to
    /// install packages.
    ///
    /// # Errors
    /// [`Error`] when a call fails.
    pub fn open_unknown_sources(self, settings: &UnknownSources) -> Result<(), Error> {
        self.runtime.with_env(|env, context| {
            let data = env.new_string(&settings.data)?;
            let uri = env
                .call_static_method(
                    jni_str!("android/net/Uri"),
                    jni_str!("parse"),
                    jni_sig!((uri: JString) -> android.net.Uri),
                    &[JValue::Object(&data)],
                )?
                .l()?;
            let action = env.new_string(settings.action())?;
            let intent = env.new_object(
                jni_str!("android/content/Intent"),
                jni_sig!((action: JString, uri: android.net.Uri) -> void),
                &[JValue::Object(&action), JValue::Object(&uri)],
            )?;
            add_flags(
                env,
                &intent,
                ehviewer_updater::install::FLAG_ACTIVITY_NEW_TASK,
            )?;
            start_activity(env, context, &intent)
        })
    }
}

/// `Intent.addFlags`.
fn add_flags(env: &mut Env<'_>, intent: &JObject<'_>, flags: u32) -> Result<(), Error> {
    env.call_method(
        intent,
        jni_str!("addFlags"),
        jni_sig!((flags: jint) -> android.content.Intent),
        &[JValue::Int(i32::from_ne_bytes(flags.to_ne_bytes()))],
    )?;
    Ok(())
}

/// `Context.startActivity`.
fn start_activity(
    env: &mut Env<'_>,
    context: &JObject<'_>,
    intent: &JObject<'_>,
) -> Result<(), Error> {
    env.call_method(
        context,
        jni_str!("startActivity"),
        jni_sig!((intent: android.content.Intent) -> void),
        &[JValue::Object(intent)],
    )?;
    Ok(())
}
