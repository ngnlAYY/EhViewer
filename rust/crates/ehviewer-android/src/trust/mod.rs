//! TLS trust: the platform verifier's start and the certificate store.

mod store;

pub use store::SystemStore;

use crate::runtime::{Error, Runtime};

/// Gives `rustls-platform-verifier` the JVM and the application context, so
/// certificate chains are checked by the Android trust manager. Call it once
/// before the first TLS connection; later calls change nothing.
///
/// # Errors
/// [`Error`] when the JNI calls fail.
pub fn initialize(runtime: &Runtime) -> Result<(), Error> {
    runtime.with_env(|env, context| {
        let context = env.new_local_ref(context)?;
        rustls_platform_verifier::android::init_with_env(env, context)?;
        Ok(())
    })
}
