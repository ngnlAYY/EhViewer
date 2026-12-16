//! The package install: the installer intent once the application may install
//! packages, the screen where the user allows it otherwise.

use std::path::Path;

use ehviewer_effects::port::{Error as EffectError, Outcome};
use ehviewer_updater::install::{FIRST_API_WITH_PERMISSION, UnknownSources, View};

use super::{Android, failure};
use crate::install::Installer;

/// Whether the application may install packages: always before the API level
/// that asks for it, else as the package manager says.
pub(super) fn allowed(android: &Android) -> bool {
    android.sdk.level() < FIRST_API_WITH_PERMISSION
        || Installer::new(android.runtime)
            .can_request_package_installs()
            .unwrap_or_else(|error| {
                log::warn!("can install packages: {error}");
                false
            })
}

/// Starts the installer on `file`. Where the application may not install
/// packages yet, the settings screen that allows it opens and the answer is
/// [`EffectError::Denied`].
pub(super) fn install(android: &Android, file: &Path) -> Result<Outcome, EffectError> {
    let installer = Installer::new(android.runtime);
    let package = installer
        .package_name()
        .map_err(|error| failure("package name", &error))?;
    if android.sdk.level() >= FIRST_API_WITH_PERMISSION
        && !installer
            .can_request_package_installs()
            .map_err(|error| failure("can install packages", &error))?
    {
        installer
            .open_unknown_sources(&UnknownSources {
                data: format!("package:{package}"),
            })
            .map_err(|error| failure("open install settings", &error))?;
        return Err(EffectError::Denied);
    }
    installer
        .start(&View {
            authority: format!("{package}.fileprovider"),
            file: file.to_owned(),
        })
        .map_err(|error| failure("install", &error))?;
    Ok(Outcome::Done)
}
