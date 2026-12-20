//! The scheduling priority of the application's native threads.
//!
//! A native thread starts with the priority of the thread that created it.
//! The platform boosts the UI thread of the application in front, so a thread
//! the UI thread creates, such as a decoder of the reader, would compete with
//! it for the processor. [`reset_priority`] gives the calling thread the
//! priority of an ordinary application thread.

use jni::{JValue, jni_sig, jni_str};

use crate::runtime::{Error, Runtime};

/// `android.os.Process.THREAD_PRIORITY_DEFAULT`.
const DEFAULT: i32 = 0;

/// Gives the calling thread the default priority of an application thread.
///
/// # Errors
/// [`Error`] when the platform refuses.
pub fn reset_priority(runtime: &Runtime) -> Result<(), Error> {
    runtime.with_env(|env, _| {
        env.call_static_method(
            jni_str!("android/os/Process"),
            jni_str!("setThreadPriority"),
            jni_sig!((priority: jint) -> void),
            &[JValue::Int(DEFAULT)],
        )?;
        Ok(())
    })
}
