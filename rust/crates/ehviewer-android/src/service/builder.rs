//! A `Notification` as an `androidx.core.app.NotificationCompat.Builder`.

use std::sync::OnceLock;

use ehviewer_download::notification::{
    Action, CHANNEL, Category, Icon, Intent, Notification, Style, Text,
};
use ehviewer_i18n::Catalog;
use jni::objects::{JObject, JString};
use jni::sys::jint;
use jni::{Env, JValue, jni_sig, jni_str};

use super::intent::{
    ACTIVITY_CLASS, CLEAR_EXTRA, GALLERY_ID_EXTRA, OPEN_DOWNLOADS_ACTION, Target, target,
};
use super::system::intent_for;
use super::text::render;
use crate::framework::{catalog, package_name, resource_id};
use crate::runtime::{Error, Runtime};

/// `PendingIntent.FLAG_UPDATE_CURRENT`.
const FLAG_UPDATE_CURRENT: jint = 0x0800_0000;

/// `PendingIntent.FLAG_IMMUTABLE`.
const FLAG_IMMUTABLE: jint = 0x0400_0000;

/// The application drawable of the stop action.
const STOP_ACTION_ICON: &str = "v_pause_x24";

/// The identifier of a drawable of `package`, looked up once per process.
fn drawable(
    env: &mut Env<'_>,
    context: &JObject<'_>,
    found: &OnceLock<jint>,
    name: &str,
    package: &str,
) -> Result<jint, Error> {
    if let Some(id) = found.get() {
        return Ok(*id);
    }
    let id = resource_id(env, context, name, "drawable", package)?;
    Ok(*found.get_or_init(|| id))
}

/// The drawable of `icon`: a system drawable or one of the application.
fn icon_identifier(env: &mut Env<'_>, context: &JObject<'_>, icon: Icon) -> Result<jint, Error> {
    static DOWNLOADING: OnceLock<jint> = OnceLock::new();
    static DOWNLOADED: OnceLock<jint> = OnceLock::new();
    static WARNING: OnceLock<jint> = OnceLock::new();
    match icon {
        Icon::Downloading => drawable(env, context, &DOWNLOADING, "stat_sys_download", "android"),
        Icon::Downloaded => drawable(
            env,
            context,
            &DOWNLOADED,
            "stat_sys_download_done",
            "android",
        ),
        Icon::Warning => {
            let package = package_name(env, context)?;
            drawable(env, context, &WARNING, "ic_baseline_warning_24", package)
        }
    }
}

/// `text` rendered, as a Java string.
fn java_text<'local>(
    env: &mut Env<'local>,
    catalog: Catalog,
    text: &Text,
) -> Result<JString<'local>, Error> {
    Ok(env.new_string(render(text, catalog))?)
}

const fn category_name(category: Category) -> Option<&'static str> {
    match category {
        Category::Progress => Some("progress"),
        Category::Error => Some("err"),
        Category::None => None,
    }
}

/// Builds `notification` for the channel of the application.
pub(super) fn build<'local>(
    env: &mut Env<'local>,
    runtime: &Runtime,
    context: &JObject<'_>,
    notification: &Notification,
) -> Result<JObject<'local>, Error> {
    let catalog = catalog(env, context)?;
    let package = package_name(env, context)?;
    let channel = env.new_string(format!("{package}.{}", CHANNEL.id_suffix))?;
    let class = runtime.load_class(
        env,
        jni_str!("androidx.core.app.NotificationCompat$Builder"),
    )?;
    let builder = env.new_object(
        &class,
        jni_sig!((context: android.content.Context, channel: JString) -> void),
        &[JValue::Object(context), JValue::Object(&channel)],
    )?;
    let icon = icon_identifier(env, context, notification.icon)?;
    env.call_method(
        &builder,
        jni_str!("setSmallIcon"),
        jni_sig!((icon: jint) -> androidx.core.app.NotificationCompat::Builder),
        &[JValue::Int(icon)],
    )?;
    if let Some(title) = &notification.title {
        let title = java_text(env, catalog, title)?;
        set_text(env, &builder, "setContentTitle", &title)?;
    }
    if let Some(text) = &notification.text {
        let text = java_text(env, catalog, text)?;
        set_text(env, &builder, "setContentText", &text)?;
    }
    if let Some(sub_text) = &notification.sub_text {
        let sub_text = env.new_string(sub_text)?;
        set_text(env, &builder, "setSubText", &sub_text)?;
    }
    if let Some(progress) = notification.progress {
        env.call_method(
            &builder,
            jni_str!("setProgress"),
            jni_sig!((max: jint, current: jint, indeterminate: boolean) -> androidx.core.app.NotificationCompat::Builder),
            &[
                JValue::Int(progress.max),
                JValue::Int(progress.current),
                JValue::Bool(progress.indeterminate),
            ],
        )?;
    }
    style(env, runtime, catalog, &builder, &notification.style)?;
    for action in &notification.actions {
        add_action(env, context, catalog, &builder, action)?;
    }
    if let Some(intent) = notification.content {
        let pending = pending_intent(env, context, intent)?;
        set_intent(env, &builder, "setContentIntent", &pending)?;
    }
    if let Some(intent) = notification.delete {
        let pending = pending_intent(env, context, intent)?;
        set_intent(env, &builder, "setDeleteIntent", &pending)?;
    }
    settings(env, &builder, notification)?;
    Ok(env
        .call_method(
            &builder,
            jni_str!("build"),
            jni_sig!(() -> android.app.Notification),
            &[],
        )?
        .l()?)
}

/// The flags, the time, the number and the category of `notification`.
fn settings(
    env: &mut Env<'_>,
    builder: &JObject<'_>,
    notification: &Notification,
) -> Result<(), Error> {
    flag(env, builder, "setOngoing", notification.ongoing)?;
    flag(env, builder, "setAutoCancel", notification.auto_cancel)?;
    flag(env, builder, "setShowWhen", notification.show_time)?;
    if notification.show_time {
        let now = env
            .call_static_method(
                jni_str!("java/lang/System"),
                jni_str!("currentTimeMillis"),
                jni_sig!(() -> jlong),
                &[],
            )?
            .j()?;
        env.call_method(
            builder,
            jni_str!("setWhen"),
            jni_sig!((when: jlong) -> androidx.core.app.NotificationCompat::Builder),
            &[JValue::Long(now)],
        )?;
    }
    if let Some(number) = notification.number {
        env.call_method(
            builder,
            jni_str!("setNumber"),
            jni_sig!((number: jint) -> androidx.core.app.NotificationCompat::Builder),
            &[JValue::Int(i32::try_from(number).unwrap_or(i32::MAX))],
        )?;
    }
    if let Some(category) = category_name(notification.category) {
        let category = env.new_string(category)?;
        env.call_method(
            builder,
            jni_str!("setCategory"),
            jni_sig!((category: JString) -> androidx.core.app.NotificationCompat::Builder),
            &[JValue::Object(&category)],
        )?;
    }
    Ok(())
}

fn set_text(
    env: &mut Env<'_>,
    builder: &JObject<'_>,
    method: &'static str,
    text: &JString<'_>,
) -> Result<(), Error> {
    // The method names are fixed; each is looked up with the CharSequence
    // signature the builder declares.
    let name = jni::strings::JNIString::new(method);
    env.call_method(
        builder,
        &name,
        jni_sig!((text: java.lang.CharSequence) -> androidx.core.app.NotificationCompat::Builder),
        &[JValue::Object(text)],
    )?;
    Ok(())
}

fn set_intent(
    env: &mut Env<'_>,
    builder: &JObject<'_>,
    method: &'static str,
    pending: &JObject<'_>,
) -> Result<(), Error> {
    let name = jni::strings::JNIString::new(method);
    env.call_method(
        builder,
        &name,
        jni_sig!((intent: android.app.PendingIntent) -> androidx.core.app.NotificationCompat::Builder),
        &[JValue::Object(pending)],
    )?;
    Ok(())
}

fn flag(
    env: &mut Env<'_>,
    builder: &JObject<'_>,
    method: &'static str,
    value: bool,
) -> Result<(), Error> {
    let name = jni::strings::JNIString::new(method);
    env.call_method(
        builder,
        &name,
        jni_sig!((value: boolean) -> androidx.core.app.NotificationCompat::Builder),
        &[JValue::Bool(value)],
    )?;
    Ok(())
}

fn style(
    env: &mut Env<'_>,
    runtime: &Runtime,
    catalog: Catalog,
    builder: &JObject<'_>,
    style: &Style,
) -> Result<(), Error> {
    let object = match style {
        Style::Plain => return Ok(()),
        Style::BigText(text) => {
            let class = runtime.load_class(
                env,
                jni_str!("androidx.core.app.NotificationCompat$BigTextStyle"),
            )?;
            let object = env.new_object(&class, jni_sig!(() -> void), &[])?;
            let text = java_text(env, catalog, text)?;
            env.call_method(
                &object,
                jni_str!("bigText"),
                jni_sig!((text: java.lang.CharSequence) -> androidx.core.app.NotificationCompat::BigTextStyle),
                &[JValue::Object(&text)],
            )?;
            object
        }
        Style::Inbox { title, lines } => {
            let class = runtime.load_class(
                env,
                jni_str!("androidx.core.app.NotificationCompat$InboxStyle"),
            )?;
            let object = env.new_object(&class, jni_sig!(() -> void), &[])?;
            let title = java_text(env, catalog, title)?;
            env.call_method(
                &object,
                jni_str!("setBigContentTitle"),
                jni_sig!((title: java.lang.CharSequence) -> androidx.core.app.NotificationCompat::InboxStyle),
                &[JValue::Object(&title)],
            )?;
            for line in lines {
                // One frame for each line: there is a line per ended download.
                env.with_local_frame(4, |env| -> Result<(), Error> {
                    let line = java_text(env, catalog, line)?;
                    env.call_method(
                        &object,
                        jni_str!("addLine"),
                        jni_sig!((line: java.lang.CharSequence) -> androidx.core.app.NotificationCompat::InboxStyle),
                        &[JValue::Object(&line)],
                    )?;
                    Ok(())
                })?;
            }
            object
        }
    };
    env.call_method(
        builder,
        jni_str!("setStyle"),
        jni_sig!((style: androidx.core.app.NotificationCompat::Style) -> androidx.core.app.NotificationCompat::Builder),
        &[JValue::Object(&object)],
    )?;
    Ok(())
}

fn add_action(
    env: &mut Env<'_>,
    context: &JObject<'_>,
    catalog: Catalog,
    builder: &JObject<'_>,
    action: &Action,
) -> Result<(), Error> {
    static STOP: OnceLock<jint> = OnceLock::new();
    let package = package_name(env, context)?;
    let icon = drawable(env, context, &STOP, STOP_ACTION_ICON, package)?;
    let text = java_text(env, catalog, &action.text)?;
    let pending = pending_intent(env, context, action.intent)?;
    env.call_method(
        builder,
        jni_str!("addAction"),
        jni_sig!((icon: jint, title: java.lang.CharSequence, intent: android.app.PendingIntent) -> androidx.core.app.NotificationCompat::Builder),
        &[
            JValue::Int(icon),
            JValue::Object(&text),
            JValue::Object(&pending),
        ],
    )?;
    Ok(())
}

/// The pending intent of a notification intent: a service request or the
/// downloads screen.
fn pending_intent<'local>(
    env: &mut Env<'local>,
    context: &JObject<'_>,
    intent: Intent,
) -> Result<JObject<'local>, Error> {
    match target(intent) {
        Target::Service(request) => {
            let intent = intent_for(env, context, super::intent::SERVICE_CLASS, request.action())?;
            Ok(env
                .call_static_method(
                    jni_str!("android/app/PendingIntent"),
                    jni_str!("getService"),
                    jni_sig!((context: android.content.Context, code: jint, intent: android.content.Intent, flags: jint) -> android.app.PendingIntent),
                    &[
                        JValue::Object(context),
                        JValue::Int(0),
                        JValue::Object(&intent),
                        JValue::Int(FLAG_IMMUTABLE),
                    ],
                )?
                .l()?)
        }
        Target::Activity(screen) => {
            let intent = intent_for(env, context, ACTIVITY_CLASS, OPEN_DOWNLOADS_ACTION)?;
            if let Some(gallery_id) = screen.gallery_id {
                let key = env.new_string(GALLERY_ID_EXTRA)?;
                env.call_method(
                    &intent,
                    jni_str!("putExtra"),
                    jni_sig!((key: JString, value: jlong) -> android.content.Intent),
                    &[JValue::Object(&key), JValue::Long(gallery_id)],
                )?;
            }
            if screen.clear {
                let key = env.new_string(CLEAR_EXTRA)?;
                env.call_method(
                    &intent,
                    jni_str!("putExtra"),
                    jni_sig!((key: JString, value: boolean) -> android.content.Intent),
                    &[JValue::Object(&key), JValue::Bool(true)],
                )?;
            }
            Ok(env
                .call_static_method(
                    jni_str!("android/app/PendingIntent"),
                    jni_str!("getActivity"),
                    jni_sig!((context: android.content.Context, code: jint, intent: android.content.Intent, flags: jint) -> android.app.PendingIntent),
                    &[
                        JValue::Object(context),
                        JValue::Int(0),
                        JValue::Object(&intent),
                        JValue::Int(FLAG_UPDATE_CURRENT | FLAG_IMMUTABLE),
                    ],
                )?
                .l()?)
        }
    }
}
