//! The notice of an event pane through `NotificationManagerCompat`.

use jni::objects::{JObject, JObjectArray};
use jni::refs::Global;
use jni::sys::jint;
use jni::{Env, JValue, jni_sig, jni_str};

use super::notice::{CHANNEL_ID, CHANNEL_IMPORTANCE, NOTIFICATION_ID, Notice};
use super::run::Notifier;
use crate::framework::{
    create_channel, java_string, notification_manager, package_name, resource_id,
};
use crate::runtime::{Error, Runtime};
use crate::saf::parse;

/// The monochrome drawable of the application icon.
const SMALL_ICON: &str = "ic_launcher_monochrome";

/// `Intent.ACTION_VIEW`.
const ACTION_VIEW: &str = "android.intent.action.VIEW";

/// `HtmlCompat.FROM_HTML_MODE_LEGACY`.
const FROM_HTML_MODE_LEGACY: jint = 0;

/// A text with its spans, kept as a Java reference.
pub type Text = Global<JObject<'static>>;

/// The notifications of the application context.
#[derive(Clone, Copy, Debug)]
pub struct Notifications {
    runtime: &'static Runtime,
}

impl Notifications {
    /// The notifications of the installed runtime.
    #[must_use]
    pub const fn new(runtime: &'static Runtime) -> Self {
        Self { runtime }
    }
}

impl Notifier for Notifications {
    type Text = Text;
    type Error = Error;

    fn parse(&self, html: &str) -> Result<Notice<Text>, Error> {
        self.runtime.with_env(|env, _| {
            let source = env.new_string(html)?;
            let class = self
                .runtime
                .load_class(env, jni_str!("androidx.core.text.HtmlCompat"))?;
            let text = env
                .call_static_method(
                    &class,
                    jni_str!("fromHtml"),
                    jni_sig!((source: JString, flags: jint) -> android.text.Spanned),
                    &[JValue::Object(&source), JValue::Int(FROM_HTML_MODE_LEGACY)],
                )?
                .l()?;
            let link = first_link(env, self.runtime, &text)?;
            Ok(Notice {
                text: env.new_global_ref(&text)?,
                link,
            })
        })
    }

    fn post(&self, notice: Notice<Text>) -> Result<(), Error> {
        self.runtime.with_env(|env, context| {
            let manager = notification_manager(env, self.runtime, context)?;
            create_channel(
                env,
                self.runtime,
                &manager,
                CHANNEL_ID,
                CHANNEL_ID,
                CHANNEL_IMPORTANCE,
            )?;
            let built = build(env, self.runtime, context, &notice)?;
            env.call_method(
                &manager,
                jni_str!("notify"),
                jni_sig!((id: jint, notification: android.app.Notification) -> void),
                &[JValue::Int(NOTIFICATION_ID), JValue::Object(&built)],
            )?;
            Ok(())
        })
    }
}

/// The target of the first `URLSpan` of `text`.
fn first_link(
    env: &mut Env<'_>,
    runtime: &Runtime,
    text: &JObject<'_>,
) -> Result<Option<String>, Error> {
    let length = env
        .call_method(text, jni_str!("length"), jni_sig!(() -> jint), &[])?
        .i()?;
    let kind = runtime.load_class(env, jni_str!("android.text.style.URLSpan"))?;
    let spans = env
        .call_method(
            text,
            jni_str!("getSpans"),
            jni_sig!((start: jint, end: jint, kind: java.lang.Class) -> java.lang.Object[]),
            &[JValue::Int(0), JValue::Int(length), JValue::Object(&kind)],
        )?
        .l()?;
    let spans = env.cast_local::<JObjectArray<'_, JObject<'_>>>(spans)?;
    if spans.len(env)? == 0 {
        return Ok(None);
    }
    let span = spans.get_element(env, 0)?;
    let url = env
        .call_method(&span, jni_str!("getURL"), jni_sig!(() -> JString), &[])?
        .l()?;
    Ok(Some(java_string(env, url)?))
}

/// The notification of `notice`.
fn build<'local>(
    env: &mut Env<'local>,
    runtime: &Runtime,
    context: &JObject<'_>,
    notice: &Notice<Text>,
) -> Result<JObject<'local>, Error> {
    let class = runtime.load_class(
        env,
        jni_str!("androidx.core.app.NotificationCompat$Builder"),
    )?;
    let channel = env.new_string(CHANNEL_ID)?;
    let builder = env.new_object(
        &class,
        jni_sig!((context: android.content.Context, channel: JString) -> void),
        &[JValue::Object(context), JValue::Object(&channel)],
    )?;
    env.call_method(
        &builder,
        jni_str!("setAutoCancel"),
        jni_sig!((value: boolean) -> androidx.core.app.NotificationCompat::Builder),
        &[JValue::Bool(true)],
    )?;
    let package = package_name(env, context)?;
    let icon = resource_id(env, context, SMALL_ICON, "drawable", package)?;
    env.call_method(
        &builder,
        jni_str!("setSmallIcon"),
        jni_sig!((icon: jint) -> androidx.core.app.NotificationCompat::Builder),
        &[JValue::Int(icon)],
    )?;
    env.call_method(
        &builder,
        jni_str!("setContentText"),
        jni_sig!((text: java.lang.CharSequence) -> androidx.core.app.NotificationCompat::Builder),
        &[JValue::Object(&notice.text)],
    )?;
    let style = runtime.load_class(
        env,
        jni_str!("androidx.core.app.NotificationCompat$BigTextStyle"),
    )?;
    let style = env.new_object(&style, jni_sig!(() -> void), &[])?;
    env.call_method(
        &builder,
        jni_str!("setStyle"),
        jni_sig!((style: androidx.core.app.NotificationCompat::Style) -> androidx.core.app.NotificationCompat::Builder),
        &[JValue::Object(&style)],
    )?;
    if let Some(link) = &notice.link {
        let pending = view_intent(env, runtime, context, link)?;
        env.call_method(
            &builder,
            jni_str!("setContentIntent"),
            jni_sig!((intent: android.app.PendingIntent) -> androidx.core.app.NotificationCompat::Builder),
            &[JValue::Object(&pending)],
        )?;
    }
    Ok(env
        .call_method(
            &builder,
            jni_str!("build"),
            jni_sig!(() -> android.app.Notification),
            &[],
        )?
        .l()?)
}

/// An immutable pending intent that views `link`.
fn view_intent<'local>(
    env: &mut Env<'local>,
    runtime: &Runtime,
    context: &JObject<'_>,
    link: &str,
) -> Result<JObject<'local>, Error> {
    let uri = parse(env, link)?;
    let action = env.new_string(ACTION_VIEW)?;
    let intent = env.new_object(
        jni_str!("android/content/Intent"),
        jni_sig!((action: JString, uri: android.net.Uri) -> void),
        &[JValue::Object(&action), JValue::Object(&uri)],
    )?;
    let class = runtime.load_class(env, jni_str!("androidx.core.app.PendingIntentCompat"))?;
    Ok(env
        .call_static_method(
            &class,
            jni_str!("getActivity"),
            jni_sig!((context: android.content.Context, code: jint, intent: android.content.Intent, flags: jint, mutable: boolean) -> android.app.PendingIntent),
            &[
                JValue::Object(context),
                JValue::Int(0),
                JValue::Object(&intent),
                JValue::Int(0),
                JValue::Bool(false),
            ],
        )?
        .l()?)
}
