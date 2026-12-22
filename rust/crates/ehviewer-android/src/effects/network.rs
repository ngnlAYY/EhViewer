//! The active network.

use jni::{jni_sig, jni_str};

use super::Android;
use crate::framework::system_service;

/// `ConnectivityManager.isActiveNetworkMetered`; a network that cannot be
/// read is not metered.
pub(super) fn metered(android: &Android) -> bool {
    android
        .runtime
        .with_env(|env, context| {
            let manager = system_service(env, context, "connectivity")?;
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
