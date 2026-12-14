//! The Android service, its notifications and its wake lock through JNI.

use std::sync::{Mutex, MutexGuard, PoisonError};

use ehviewer_download::notification::{Channel, Importance, Notification, Slot};
use jni::objects::{JClass, JObject};
use jni::refs::{Global, LoaderContext};
use jni::strings::JNIStr;
use jni::sys::jint;
use jni::{Env, JValue, jni_sig, jni_str};

use super::adapter::Platform;
use super::builder;
use super::intent::{Request, SERVICE_CLASS};
use super::permission::POST_NOTIFICATIONS;
use super::resources::Strings;
use crate::runtime::{Error, Runtime};

/// `NotificationManager.IMPORTANCE_LOW`.
const IMPORTANCE_LOW: jint = 2;

/// `PowerManager.PARTIAL_WAKE_LOCK`.
const PARTIAL_WAKE_LOCK: jint = 1;

/// `PackageManager.PERMISSION_GRANTED`.
const PERMISSION_GRANTED: jint = 0;

const WAKE_LOCK_TAG: &str = "ehviewer:download";

type Reference = Global<JObject<'static>>;

/// The platform of the download service: the notification manager, the power
/// manager and the `Service` instance the Java class reports.
#[derive(Debug)]
pub struct System {
    runtime: &'static Runtime,
    service: Mutex<Option<Reference>>,
    wake_lock: Mutex<Option<Reference>>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Loads an application class: threads that Java did not create find only
/// framework classes by name.
pub(super) fn application_class<'local>(
    env: &mut Env<'local>,
    runtime: &Runtime,
    name: &JNIStr,
) -> Result<JClass<'local>, Error> {
    Ok(LoaderContext::Loader(runtime.class_loader()).load_class(env, name, true)?)
}

/// `NotificationManagerCompat.from(context)`.
fn notification_manager<'local>(
    env: &mut Env<'local>,
    runtime: &Runtime,
    context: &JObject<'_>,
) -> Result<JObject<'local>, Error> {
    let class = application_class(
        env,
        runtime,
        jni_str!("androidx.core.app.NotificationManagerCompat"),
    )?;
    Ok(env
        .call_static_method(
            &class,
            jni_str!("from"),
            jni_sig!((context: android.content.Context) -> androidx.core.app.NotificationManagerCompat),
            &[JValue::Object(context)],
        )?
        .l()?)
}

/// An intent for `class` in this application.
pub(super) fn intent_for<'local>(
    env: &mut Env<'local>,
    context: &JObject<'_>,
    class: &str,
    action: &str,
) -> Result<JObject<'local>, Error> {
    let intent = env.new_object(
        jni_str!("android/content/Intent"),
        jni_sig!(() -> void),
        &[],
    )?;
    let class = env.new_string(class)?;
    env.call_method(
        &intent,
        jni_str!("setClassName"),
        jni_sig!((context: android.content.Context, class: JString) -> android.content.Intent),
        &[JValue::Object(context), JValue::Object(&class)],
    )?;
    let action = env.new_string(action)?;
    env.call_method(
        &intent,
        jni_str!("setAction"),
        jni_sig!((action: JString) -> android.content.Intent),
        &[JValue::Object(&action)],
    )?;
    Ok(intent)
}

impl System {
    /// The platform of the installed runtime.
    #[must_use]
    pub const fn new(runtime: &'static Runtime) -> Self {
        Self {
            runtime,
            service: Mutex::new(None),
            wake_lock: Mutex::new(None),
        }
    }

    /// Remembers the `Service` instance that was created.
    pub(super) fn bind(&self, service: Reference) {
        *locked(&self.service) = Some(service);
    }

    /// Forgets the destroyed `Service` instance.
    pub(super) fn unbind(&self) {
        *locked(&self.service) = None;
    }

    fn call<T>(
        &self,
        operation: &str,
        call: impl FnOnce(&mut Env<'_>, &JObject<'_>) -> Result<T, Error>,
    ) -> Option<T> {
        self.runtime
            .with_env(|env, context| call(env, context))
            .inspect_err(|error| log::error!("download service {operation}: {error}"))
            .ok()
    }

    fn service_intent<'local>(
        env: &mut Env<'local>,
        context: &JObject<'_>,
        request: Request,
    ) -> Result<JObject<'local>, Error> {
        intent_for(env, context, SERVICE_CLASS, request.action())
    }
}

impl Platform for System {
    fn create_channel(&self, channel: &Channel) {
        self.call("channel", |env, context| {
            let strings = Strings::new(env, context)?;
            let id = env.new_string(format!("{}.{}", strings.package(), channel.id_suffix))?;
            let name = strings.java_text(env, &channel.name)?;
            let importance = match channel.importance {
                Importance::Low => IMPORTANCE_LOW,
            };
            let class = application_class(
                env,
                self.runtime,
                jni_str!("androidx.core.app.NotificationChannelCompat$Builder"),
            )?;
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
            let manager = notification_manager(env, self.runtime, context)?;
            env.call_method(
                &manager,
                jni_str!("createNotificationChannel"),
                jni_sig!((channel: androidx.core.app.NotificationChannelCompat) -> void),
                &[JValue::Object(&channel)],
            )?;
            Ok(())
        });
    }

    fn notify(&self, notification: &Notification) {
        self.call("notify", |env, context| {
            let built = builder::build(env, self.runtime, context, notification)?;
            let manager = notification_manager(env, self.runtime, context)?;
            env.call_method(
                &manager,
                jni_str!("notify"),
                jni_sig!((id: jint, notification: android.app.Notification) -> void),
                &[JValue::Int(notification.slot.id()), JValue::Object(&built)],
            )?;
            Ok(())
        });
    }

    fn foreground(&self, notification: &Notification) {
        self.call("foreground", |env, context| {
            let built = builder::build(env, self.runtime, context, notification)?;
            let service = locked(&self.service);
            let Some(service) = service.as_ref() else {
                return Ok(());
            };
            env.call_method(
                service,
                jni_str!("startForeground"),
                jni_sig!((id: jint, notification: android.app.Notification) -> void),
                &[JValue::Int(notification.slot.id()), JValue::Object(&built)],
            )?;
            Ok(())
        });
    }

    fn cancel(&self, slot: Slot) {
        self.call("cancel", |env, context| {
            let manager = notification_manager(env, self.runtime, context)?;
            env.call_method(
                &manager,
                jni_str!("cancel"),
                jni_sig!((id: jint) -> void),
                &[JValue::Int(slot.id())],
            )?;
            Ok(())
        });
    }

    fn notifications_allowed(&self) -> bool {
        self.call("permission", |env, context| {
            let class = application_class(
                env,
                self.runtime,
                jni_str!("androidx.core.content.ContextCompat"),
            )?;
            let permission = env.new_string(POST_NOTIFICATIONS)?;
            let state = env
                .call_static_method(
                    &class,
                    jni_str!("checkSelfPermission"),
                    jni_sig!((context: android.content.Context, permission: JString) -> jint),
                    &[JValue::Object(context), JValue::Object(&permission)],
                )?
                .i()?;
            Ok(state == PERMISSION_GRANTED)
        })
        .unwrap_or(false)
    }

    fn sdk_level(&self) -> u32 {
        self.call("sdk level", |env, _| {
            Ok(env
                .get_static_field(
                    jni_str!("android/os/Build$VERSION"),
                    jni_str!("SDK_INT"),
                    jni_sig!(jint),
                )?
                .i()?)
        })
        .and_then(|level| u32::try_from(level).ok())
        .unwrap_or(0)
    }

    fn hold_wake_lock(&self) {
        let mut held = locked(&self.wake_lock);
        if held.is_some() {
            return;
        }
        *held = self.call("wake lock", |env, context| {
            let name = env.new_string("power")?;
            let power = env
                .call_method(
                    context,
                    jni_str!("getSystemService"),
                    jni_sig!((name: JString) -> java.lang.Object),
                    &[JValue::Object(&name)],
                )?
                .l()?;
            let tag = env.new_string(WAKE_LOCK_TAG)?;
            let lock = env
                .call_method(
                    &power,
                    jni_str!("newWakeLock"),
                    jni_sig!((level: jint, tag: JString) -> android.os.PowerManager::WakeLock),
                    &[JValue::Int(PARTIAL_WAKE_LOCK), JValue::Object(&tag)],
                )?
                .l()?;
            env.call_method(
                &lock,
                jni_str!("setReferenceCounted"),
                jni_sig!((counted: boolean) -> void),
                &[JValue::Bool(false)],
            )?;
            env.call_method(&lock, jni_str!("acquire"), jni_sig!(() -> void), &[])?;
            Ok(env.new_global_ref(&lock)?)
        });
    }

    fn release_wake_lock(&self) {
        let Some(lock) = locked(&self.wake_lock).take() else {
            return;
        };
        self.call("wake lock release", |env, _| {
            env.call_method(&lock, jni_str!("release"), jni_sig!(() -> void), &[])?;
            Ok(())
        });
    }

    fn start_service(&self, request: Request) {
        self.call("start", |env, context| {
            let intent = Self::service_intent(env, context, request)?;
            let class = application_class(
                env,
                self.runtime,
                jni_str!("androidx.core.content.ContextCompat"),
            )?;
            env.call_static_method(
                &class,
                jni_str!("startForegroundService"),
                jni_sig!((context: android.content.Context, intent: android.content.Intent) -> void),
                &[JValue::Object(context), JValue::Object(&intent)],
            )?;
            Ok(())
        });
    }

    fn stop_service(&self) {
        self.call("stop", |env, context| {
            let intent = Self::service_intent(env, context, Request::Queued)?;
            env.call_method(
                context,
                jni_str!("stopService"),
                jni_sig!((intent: android.content.Intent) -> boolean),
                &[JValue::Object(&intent)],
            )?;
            Ok(())
        });
    }

    fn stop_self(&self) {
        let service = locked(&self.service);
        let Some(service) = service.as_ref() else {
            return;
        };
        self.call("stop self", |env, _| {
            env.call_method(service, jni_str!("stopSelf"), jni_sig!(() -> void), &[])?;
            Ok(())
        });
    }
}
