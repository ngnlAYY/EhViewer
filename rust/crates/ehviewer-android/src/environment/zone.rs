//! The device's default time zone.

use jni::{JValue, jni_sig, jni_str};

use crate::runtime::{Error, Runtime};

/// The offset of the default time zone from UTC at the instant
/// `epoch_seconds`, in seconds, daylight saving time included
/// (`TimeZone.getDefault().getOffset`).
///
/// # Errors
/// [`Error`] when a platform call fails.
pub fn offset_seconds(runtime: &Runtime, epoch_seconds: i64) -> Result<i32, Error> {
    runtime.with_env(|env, _| {
        let zone = env
            .call_static_method(
                jni_str!("java/util/TimeZone"),
                jni_str!("getDefault"),
                jni_sig!(() -> java.util.TimeZone),
                &[],
            )?
            .l()?;
        let millis = env
            .call_method(
                &zone,
                jni_str!("getOffset"),
                jni_sig!((date: jlong) -> jint),
                &[JValue::Long(epoch_seconds.saturating_mul(1000))],
            )?
            .i()?;
        Ok(millis / 1000)
    })
}
