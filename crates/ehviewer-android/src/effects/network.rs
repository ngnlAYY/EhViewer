//! The active network.

use jni::{JValue, jni_sig, jni_str};

use super::Android;

/// `ConnectivityManager.isActiveNetworkMetered`; a network that cannot be
/// read is not metered.
pub(super) fn metered(android: &Android) -> bool {
    android
        .runtime
        .with_env(|env, context| {
            let name = env.new_string("connectivity")?;
            let manager = env
                .call_method(
                    context,
                    jni_str!("getSystemService"),
                    jni_sig!((name: JString) -> java.lang.Object),
                    &[JValue::Object(&name)],
                )?
                .l()?;
            Ok::<_, crate::runtime::Error>(
                env.call_method(
                    &manager,
                    jni_str!("isActiveNetworkMetered"),
                    jni_sig!(() -> boolean),
                    &[],
                )?
                .z()?,
            )
        })
        .unwrap_or_else(|error| {
            log::warn!("metered network: {error}");
            false
        })
}
