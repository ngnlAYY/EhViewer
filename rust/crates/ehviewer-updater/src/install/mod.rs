//! The install of a downloaded APK, as data the platform executes.
//!
//! The package is handed to the system installer as a `VIEW` intent over a
//! content URI of the application's file provider. From API 26 the user must
//! allow the application to install packages first; [`Flow`] holds the steps
//! of that request. Each [`Step`] names one platform call or screen, and the
//! platform's answer is the next [`Answer`]:
//!
//! 1. the platform tells whether the application may request package
//!    installs; if it may, the intent is the next step;
//! 2. otherwise the permission is requested; if it is granted the platform is
//!    asked once more whether the application may install;
//! 3. if it is not granted, the settings screen "install unknown apps" of the
//!    application opens, the permission is requested again whatever the
//!    screen returns, and the platform is asked again;
//! 4. a last "may not" ends in [`Step::Denied`].

use std::fs::File;
use std::io::{Seek, SeekFrom};
use std::path::{Path, PathBuf};

use ehviewer_archive::update_package;

use crate::Error;

/// The first API level that asks the user before an application installs
/// packages.
pub const FIRST_API_WITH_PERMISSION: u32 = 26;
/// The permission the manifest declares and the user grants.
pub const INSTALL_PERMISSION: &str = "android.permission.REQUEST_INSTALL_PACKAGES";
/// The action of the intent that installs the package.
pub const VIEW_ACTION: &str = "android.intent.action.VIEW";
/// The type of the package the installer opens.
pub const PACKAGE_MIME_TYPE: &str = "application/vnd.android.package-archive";
/// `Intent.FLAG_GRANT_READ_URI_PERMISSION`.
pub const FLAG_GRANT_READ_URI_PERMISSION: u32 = 0x1;
/// `Intent.FLAG_ACTIVITY_NEW_TASK`.
pub const FLAG_ACTIVITY_NEW_TASK: u32 = 0x1000_0000;
/// The action of the settings screen of the applications that may install
/// packages.
pub const UNKNOWN_SOURCES_ACTION: &str = "android.settings.MANAGE_UNKNOWN_APP_SOURCES";

/// The intent that opens the package in the installer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct View {
    /// The authority of the file provider: the application id and
    /// `.fileprovider`.
    pub authority: String,
    /// The package file; the provider turns it into a content URI.
    pub file: PathBuf,
}

impl View {
    /// The action, [`VIEW_ACTION`].
    #[must_use]
    pub const fn action(&self) -> &'static str {
        VIEW_ACTION
    }

    /// The type of the data, [`PACKAGE_MIME_TYPE`].
    #[must_use]
    pub const fn mime_type(&self) -> &'static str {
        PACKAGE_MIME_TYPE
    }

    /// The flags: a new task and read access to the content URI.
    #[must_use]
    pub const fn flags(&self) -> u32 {
        FLAG_ACTIVITY_NEW_TASK | FLAG_GRANT_READ_URI_PERMISSION
    }
}

/// The settings screen where the user allows the application to install
/// packages.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnknownSources {
    /// The data URI: `package:` and the application id.
    pub data: String,
}

impl UnknownSources {
    /// The action, [`UNKNOWN_SOURCES_ACTION`].
    #[must_use]
    pub const fn action(&self) -> &'static str {
        UNKNOWN_SOURCES_ACTION
    }
}

/// What the platform does next.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Step {
    /// Ask whether the application may request package installs
    /// (`PackageManager.canRequestPackageInstalls`); answer
    /// [`Answer::CanInstall`].
    CanInstall,
    /// Request [`INSTALL_PERMISSION`], answered at once when it is already
    /// granted; answer [`Answer::Permission`].
    RequestPermission,
    /// Open the settings screen and wait until it closes; answer
    /// [`Answer::SettingsClosed`].
    OpenSettings(UnknownSources),
    /// Start the installer; the flow ends.
    Install(View),
    /// Installing is not allowed; the flow ends.
    Denied,
}

/// What the platform reports.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Answer {
    /// Whether the application may request package installs.
    CanInstall(bool),
    /// Whether the permission is granted.
    Permission(bool),
    /// The settings screen was closed.
    SettingsClosed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Stage {
    Checking,
    Requesting,
    Settings,
    Requesting2,
    Rechecking,
    Ended,
}

/// The steps that install one package.
#[derive(Clone, Debug)]
pub struct Flow {
    stage: Stage,
    view: View,
    settings: UnknownSources,
}

impl Flow {
    /// Starts the install of `file` for the application `package` on API
    /// level `sdk`, with the first step. The APK must declare `package`.
    ///
    /// # Errors
    /// [`Error::Io`] and [`Error::Package`] when the file cannot be read as
    /// an APK, and [`Error::WrongPackage`] when it declares another
    /// application id.
    pub fn start(package: &str, file: &Path, sdk: u32) -> Result<(Self, Step), Error> {
        ensure_package(&mut File::open(file)?, package)?;
        let mut flow = Self {
            stage: Stage::Checking,
            view: View {
                authority: format!("{package}.fileprovider"),
                file: file.to_owned(),
            },
            settings: UnknownSources {
                data: format!("package:{package}"),
            },
        };
        let step = if sdk < FIRST_API_WITH_PERMISSION {
            flow.stage = Stage::Ended;
            Step::Install(flow.view.clone())
        } else {
            Step::CanInstall
        };
        Ok((flow, step))
    }

    /// The step that follows `answer`. An answer that does not belong to the
    /// current step ends the flow denied.
    pub fn answer(&mut self, answer: Answer) -> Step {
        let (stage, step) = match (self.stage, answer) {
            (Stage::Checking | Stage::Rechecking, Answer::CanInstall(true)) => {
                (Stage::Ended, Step::Install(self.view.clone()))
            }
            (Stage::Checking, Answer::CanInstall(false)) => {
                (Stage::Requesting, Step::RequestPermission)
            }
            (Stage::Requesting, Answer::Permission(true))
            | (Stage::Requesting2, Answer::Permission(_)) => (Stage::Rechecking, Step::CanInstall),
            (Stage::Requesting, Answer::Permission(false)) => {
                (Stage::Settings, Step::OpenSettings(self.settings.clone()))
            }
            (Stage::Settings, Answer::SettingsClosed) => {
                (Stage::Requesting2, Step::RequestPermission)
            }
            _ => (Stage::Ended, Step::Denied),
        };
        self.stage = stage;
        step
    }
}

/// Checks that the APK `source` declares the application id `package`.
///
/// # Errors
/// [`Error::Package`] for a file that is not an APK with a readable manifest
/// and [`Error::WrongPackage`] for another application id.
pub(crate) fn ensure_package(source: &mut File, package: &str) -> Result<(), Error> {
    source.seek(SeekFrom::Start(0))?;
    if update_package::package_name(source)? == package {
        Ok(())
    } else {
        Err(Error::WrongPackage)
    }
}

#[cfg(test)]
mod tests;
