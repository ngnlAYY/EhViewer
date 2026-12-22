//! The Android service and its notifications through JNI.

use std::sync::Mutex;

use ehviewer_download::notification::{Channel, Importance, Notification, Slot};
use ehviewer_locks::Locked;
use jni::objects::JObject;
use jni::refs::Global;
use jni::sys::jint;
use jni::{Env, JValue, jni_sig, jni_str};

use super::adapter::Platform;
use super::builder;
use super::intent::{Request, SERVICE_CLASS};
use super::text::render;
use crate::framework::{
    catalog, create_channel, notification_manager, package_name, permission_granted,
};
use crate::runtime::{Error, Runtime};

/// `NotificationManager.IMPORTANCE_LOW`.
const IMPORTANCE_LOW: jint = 2;

/// The runtime permission to post notifications.
const POST_NOTIFICATIONS: &str = "android.permission.POST_NOTIFICATIONS";

type Reference = Global<JObject<'static>>;

/// The platform of the download service: the notification manager and the
/// `Service` instance the Java class reports.
#[derive(Debug)]
pub struct System {
    runtime: &'static Runtime,
    service: Mutex<Option<Reference>>,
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
        }
    }

    /// Remembers the `Service` instance that was created.
    pub(super) fn bind(&self, service: Reference) {
        *self.service.locked() = Some(service);
    }

    /// Forgets the destroyed `Service` instance.
    pub(super) fn unbind(&self) {
        *self.service.locked() = None;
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
}

impl Platform for System {
    fn create_channel(&self, channel: &Channel) {
        self.call("channel", |env, context| {
            let catalog = catalog(env, context)?;
            let package = package_name(env, context)?;
            let id = format!("{package}.{}", channel.id_suffix);
            let importance = match channel.importance {
                Importance::Low => IMPORTANCE_LOW,
            };
            let manager = notification_manager(env, self.runtime, context)?;
            create_channel(
                env,
                self.runtime,
                &manager,
                &id,
                &render(&channel.name, catalog),
                importance,
            )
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
            let service = self.service.locked();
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
            permission_granted(env, self.runtime, context, POST_NOTIFICATIONS)
        })
        .unwrap_or(false)
    }

    fn start_service(&self, request: Request) -> bool {
        self.call("start", |env, context| {
            let intent = intent_for(env, context, SERVICE_CLASS, request.action())?;
            let class = self
                .runtime
                .load_class(env, jni_str!("androidx.core.content.ContextCompat"))?;
            env.call_static_method(
                &class,
                jni_str!("startForegroundService"),
                jni_sig!((context: android.content.Context, intent: android.content.Intent) -> void),
                &[JValue::Object(context), JValue::Object(&intent)],
            )?;
            Ok(())
        })
        .is_some()
    }

    fn stop_self(&self) {
        let service = self.service.locked();
        let Some(service) = service.as_ref() else {
            return;
        };
        self.call("stop self", |env, _| {
            env.call_method(service, jni_str!("stopSelf"), jni_sig!(() -> void), &[])?;
            Ok(())
        });
    }
}
