//! The start of the process's services for the shell.

/// The services of the running process, started with the Android platform
/// when no one started them.
#[cfg(target_os = "android")]
pub(super) fn services() -> Result<(), String> {
    use crate::services::android::Android;
    use crate::services::{Services, process};

    process()
        .services(|| {
            let host = Android::installed()?;
            Services::start(&host)
        })
        .map(|_| ())
        .map_err(ToString::to_string)
}

/// A host without a platform has no services to start.
#[cfg(not(target_os = "android"))]
pub(super) fn services() -> Result<(), String> {
    Err("the application's platform services exist on Android only".to_owned())
}
