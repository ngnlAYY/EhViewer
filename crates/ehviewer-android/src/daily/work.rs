//! The unique periodic job through `WorkManager`.

use ehviewer_data::dawn::Schedule;
use jni::objects::JObject;
use jni::sys::jlong;
use jni::{Env, JValue, jni_sig, jni_str};

use crate::runtime::{Error, Runtime};

/// The name of the unique periodic job.
pub const WORK_NAME: &str = "DailyCheckWork";

/// The Java class of the worker, which calls the native method the
/// application exports.
pub const WORKER_CLASS: &str = "moe.tarsin.ehviewer.rust.prototype.DailyCheckWorker";

/// Makes the scheduler's job match `schedule`: with a schedule, the unique
/// periodic job named [`WORK_NAME`] replaces any existing one, runs while the
/// network is connected, first after the schedule's initial delay and then
/// every period; without one, the job is cancelled.
///
/// # Errors
/// [`Error`] for a failed platform call; the existing job stays then.
pub fn update(runtime: &Runtime, schedule: Option<&Schedule>) -> Result<(), Error> {
    runtime.with_env(|env, context| {
        let class = runtime.load_class(env, jni_str!("androidx.work.WorkManager"))?;
        let manager = env
            .call_static_method(
                &class,
                jni_str!("getInstance"),
                jni_sig!((context: android.content.Context) -> androidx.work.WorkManager),
                &[JValue::Object(context)],
            )?
            .l()?;
        let name = env.new_string(WORK_NAME)?;
        if let Some(schedule) = schedule {
            let request = request(env, runtime, schedule)?;
            let class =
                runtime.load_class(env, jni_str!("androidx.work.ExistingPeriodicWorkPolicy"))?;
            let policy = env
                .get_static_field(
                    &class,
                    jni_str!("CANCEL_AND_REENQUEUE"),
                    jni_sig!(androidx.work.ExistingPeriodicWorkPolicy),
                )?
                .l()?;
            env.call_method(
                &manager,
                jni_str!("enqueueUniquePeriodicWork"),
                jni_sig!((name: JString, policy: androidx.work.ExistingPeriodicWorkPolicy, request: androidx.work.PeriodicWorkRequest) -> androidx.work.Operation),
                &[
                    JValue::Object(&name),
                    JValue::Object(&policy),
                    JValue::Object(&request),
                ],
            )?;
        } else {
            env.call_method(
                &manager,
                jni_str!("cancelUniqueWork"),
                jni_sig!((name: JString) -> androidx.work.Operation),
                &[JValue::Object(&name)],
            )?;
        }
        Ok(())
    })
}

/// The periodic work request of `schedule`: the worker class, the period, the
/// initial delay and the requirement of a connected network.
fn request<'local>(
    env: &mut Env<'local>,
    runtime: &Runtime,
    schedule: &Schedule,
) -> Result<JObject<'local>, Error> {
    let seconds = env
        .get_static_field(
            jni_str!("java/util/concurrent/TimeUnit"),
            jni_str!("SECONDS"),
            jni_sig!(java.util.concurrent.TimeUnit),
        )?
        .l()?;
    let class = runtime.load_class(env, jni_str!("androidx.work.NetworkType"))?;
    let connected = env
        .get_static_field(
            &class,
            jni_str!("CONNECTED"),
            jni_sig!(androidx.work.NetworkType),
        )?
        .l()?;
    let class = runtime.load_class(env, jni_str!("androidx.work.Constraints$Builder"))?;
    let constraints = env.new_object(&class, jni_sig!(() -> void), &[])?;
    env.call_method(
        &constraints,
        jni_str!("setRequiredNetworkType"),
        jni_sig!((kind: androidx.work.NetworkType) -> androidx.work.Constraints::Builder),
        &[JValue::Object(&connected)],
    )?;
    let constraints = env
        .call_method(
            &constraints,
            jni_str!("build"),
            jni_sig!(() -> androidx.work.Constraints),
            &[],
        )?
        .l()?;
    let worker = runtime.load_class(
        env,
        jni_str!("moe.tarsin.ehviewer.rust.prototype.DailyCheckWorker"),
    )?;
    let class = runtime.load_class(env, jni_str!("androidx.work.PeriodicWorkRequest$Builder"))?;
    let builder = env.new_object(
        &class,
        jni_sig!((worker: java.lang.Class, interval: jlong, unit: java.util.concurrent.TimeUnit) -> void),
        &[
            JValue::Object(&worker),
            JValue::Long(jlong::try_from(schedule.period.as_secs()).unwrap_or(jlong::MAX)),
            JValue::Object(&seconds),
        ],
    )?;
    env.call_method(
        &builder,
        jni_str!("setConstraints"),
        jni_sig!((constraints: androidx.work.Constraints) -> androidx.work.WorkRequest::Builder),
        &[JValue::Object(&constraints)],
    )?;
    env.call_method(
        &builder,
        jni_str!("setInitialDelay"),
        jni_sig!((delay: jlong, unit: java.util.concurrent.TimeUnit) -> androidx.work.WorkRequest::Builder),
        &[
            JValue::Long(
                jlong::try_from(schedule.initial_delay.as_secs()).unwrap_or(jlong::MAX),
            ),
            JValue::Object(&seconds),
        ],
    )?;
    Ok(env
        .call_method(
            &builder,
            jni_str!("build"),
            jni_sig!(() -> androidx.work.WorkRequest),
            &[],
        )?
        .l()?)
}
