//! The biometric prompt: weak biometrics or the device credential.

use ehviewer_effects::event::Ticket;
use ehviewer_effects::port::Outcome;
use jni::objects::{JObject, JString};
use jni::{Env, JValue, jni_sig, jni_str};

use super::Android;
use crate::biometric;
use crate::runtime::{Error, Runtime};

/// `BiometricManager.Authenticators.BIOMETRIC_WEAK`.
const BIOMETRIC_WEAK: i32 = 255;

/// `BiometricManager.Authenticators.DEVICE_CREDENTIAL`.
const DEVICE_CREDENTIAL: i32 = 32768;

const ALLOWED: i32 = BIOMETRIC_WEAK | DEVICE_CREDENTIAL;

/// Whether `BiometricManager.canAuthenticate` accepts weak biometrics or the
/// device credential; `None` when the query fails or does not decide it.
pub(super) fn supported(android: &Android) -> Option<bool> {
    android
        .runtime
        .with_env(|env, context| {
            let class = android
                .runtime
                .load_class(env, jni_str!("androidx.biometric.BiometricManager"))?;
            let manager = env
                .call_static_method(
                    &class,
                    jni_str!("from"),
                    jni_sig!((context: android.content.Context) -> androidx.biometric.BiometricManager),
                    &[JValue::Object(context)],
                )?
                .l()?;
            let status = env
                .call_method(
                    &manager,
                    jni_str!("canAuthenticate"),
                    jni_sig!((authenticators: jint) -> jint),
                    &[JValue::Int(ALLOWED)],
                )?
                .i()?;
            Ok::<_, Error>(biometric::support(status))
        })
        .unwrap_or_else(|error| {
            log::warn!("biometric support: {error}");
            None
        })
}

/// Shows the prompt titled `title`; the answer is an `Authenticated` event,
/// `Unavailable` when the prompt cannot start.
pub(super) fn start(android: &Android, title: String) -> Outcome {
    let runtime = android.runtime;
    android.started("authenticate", move |env, activity, ticket| {
        prompt(env, runtime, activity, ticket, &title)
    })
}

fn prompt(
    env: &mut Env<'_>,
    runtime: &Runtime,
    activity: &JObject<'_>,
    ticket: Ticket,
    title: &str,
) -> Result<(), Error> {
    let callback_class = runtime.load_class(
        env,
        jni_str!("moe.tarsin.ehviewer.rust.AuthenticationResult"),
    )?;
    let callback = env.new_object(
        &callback_class,
        jni_sig!((ticket: jlong) -> void),
        &[JValue::Long(
            i64::try_from(ticket.number()).unwrap_or_default(),
        )],
    )?;
    let compat = runtime.load_class(env, jni_str!("androidx.core.content.ContextCompat"))?;
    let executor = env
        .call_static_method(
            &compat,
            jni_str!("getMainExecutor"),
            jni_sig!((context: android.content.Context) -> java.util.concurrent.Executor),
            &[JValue::Object(activity)],
        )?
        .l()?;
    let prompt_class = runtime.load_class(env, jni_str!("androidx.biometric.BiometricPrompt"))?;
    let prompt = env.new_object(
        &prompt_class,
        jni_sig!((fragment_activity: androidx.fragment.app.FragmentActivity, executor: java.util.concurrent.Executor, authentication_callback: androidx.biometric.BiometricPrompt::AuthenticationCallback) -> void),
        &[
            JValue::Object(activity),
            JValue::Object(&executor),
            JValue::Object(&callback),
        ],
    )?;
    let builder_class = runtime.load_class(
        env,
        jni_str!("androidx.biometric.BiometricPrompt$PromptInfo$Builder"),
    )?;
    let builder = env.new_object(&builder_class, jni_sig!(() -> void), &[])?;
    let title: JString<'_> = env.new_string(title)?;
    env.call_method(
        &builder,
        jni_str!("setTitle"),
        jni_sig!((char_sequence: java.lang.CharSequence) -> androidx.biometric.BiometricPrompt::PromptInfo::Builder),
        &[JValue::Object(&title)],
    )?;
    env.call_method(
        &builder,
        jni_str!("setAllowedAuthenticators"),
        jni_sig!((value: jint) -> androidx.biometric.BiometricPrompt::PromptInfo::Builder),
        &[JValue::Int(ALLOWED)],
    )?;
    let info = env
        .call_method(
            &builder,
            jni_str!("build"),
            jni_sig!(() -> androidx.biometric.BiometricPrompt::PromptInfo),
            &[],
        )?
        .l()?;
    env.call_method(
        &prompt,
        jni_str!("authenticate"),
        jni_sig!((prompt_info: androidx.biometric.BiometricPrompt::PromptInfo) -> void),
        &[JValue::Object(&info)],
    )?;
    Ok(())
}
