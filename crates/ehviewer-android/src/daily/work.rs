//! The unique periodic job through `WorkManager`.

use std::fmt;
use std::time::SystemTime;

use jni::errors::Error as JniError;
use jni::objects::JObject;
use jni::sys::jlong;
use jni::{Env, JValue, jni_sig, jni_str};

use super::schedule::{OutOfDay, Schedule, WORK_NAME};
use crate::runtime::{Error, Runtime};

/// The Java class of the worker, which calls the native method the
/// application exports.
pub const WORKER_CLASS: &str = "moe.tarsin.ehviewer.rust.prototype.DailyCheckWorker";

/// Why the job could not be updated.
#[derive(Debug)]
pub enum UpdateError {
    /// The configured time of day is outside one day.
    Time(OutOfDay),
    /// A platform call failed.
    Platform(Error),
}

impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Time(error) => write!(f, "daily check time: {error}"),
            Self::Platform(error) => write!(f, "daily check job: {error}"),
        }
    }
}

impl std::error::Error for UpdateError {}

impl From<JniError> for UpdateError {
    fn from(error: JniError) -> Self {
        Self::Platform(Error::from(error))
    }
}

impl From<Error> for UpdateError {
    fn from(error: Error) -> Self {
        Self::Platform(error)
    }
}

/// Makes the scheduler's job match the settings: with `enabled`, the unique
/// periodic job named [`WORK_NAME`] replaces any existing one, runs while the
/// network is connected and first runs at the next `time_of_day` (seconds
/// after local midnight); without it, the job is cancelled.
///
/// # Errors
/// [`UpdateError`] for a time outside one day or a failed platform call; the
/// existing job stays then.
pub fn update(runtime: &Runtime, enabled: bool, time_of_day: i32) -> Result<(), UpdateError> {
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
        if enabled {
            let schedule = plan(env, time_of_day)?;
            let request = request(env, runtime, &schedule)?;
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

/// The schedule for `time_of_day` now, in the default time zone.
fn plan(env: &mut Env<'_>, time_of_day: i32) -> Result<Schedule, UpdateError> {
    let now = i64::try_from(
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_millis()),
    )
    .unwrap_or(i64::MAX);
    let zone = env
        .call_static_method(
            jni_str!("java/util/TimeZone"),
            jni_str!("getDefault"),
            jni_sig!(() -> java.util.TimeZone),
            &[],
        )?
        .l()?;
    let mut failure = None;
    let schedule = Schedule::plan(time_of_day, now, |instant| {
        let offset = env
            .call_method(
                &zone,
                jni_str!("getOffset"),
                jni_sig!((instant: jlong) -> jint),
                &[JValue::Long(instant)],
            )
            .and_then(jni::JValueOwned::i);
        offset.map_or_else(
            |error| {
                failure = Some(error);
                0
            },
            |millis| millis / 1000,
        )
    })
    .map_err(UpdateError::Time)?;
    failure.map_or(Ok(schedule), |error| Err(error.into()))
}

/// The periodic work request of `schedule`: the worker class, the period, the
/// initial delay and the requirement of a connected network.
fn request<'local>(
    env: &mut Env<'local>,
    runtime: &Runtime,
    schedule: &Schedule,
) -> Result<JObject<'local>, UpdateError> {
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
