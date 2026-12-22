//! The updater: the check, the download and the install of one application.

use std::fs::File;
use std::path::Path;
use std::time::SystemTime;

use ehviewer_archive::update_package::MAX_PACKAGE_BYTES;
use ehviewer_domain::update_policy::Instant;
use ehviewer_engine::Engine;
use ehviewer_http::pace;
use ehviewer_preferences::shared::SharedPreferences;

use crate::check;
use crate::download::{self, Progress, Request, Timing};
use crate::install::ensure_package;
use crate::source::{Endpoint, Server};
use crate::{Error, Installed, Release, Settings};

/// The updater of the installed build.
pub struct Updater {
    engine: Engine,
    endpoint: Endpoint,
    installed: Installed,
    settings: Settings,
    timing: Timing,
}

impl Updater {
    /// The updater of `installed` that asks `endpoint` through `engine` and
    /// keeps its settings in `preferences`.
    #[must_use]
    pub fn new(
        engine: Engine,
        endpoint: Endpoint,
        installed: Installed,
        preferences: SharedPreferences,
    ) -> Self {
        Self {
            settings: Settings::new(preferences, &installed),
            engine,
            endpoint,
            installed,
            timing: Timing::default(),
        }
    }

    /// The clocks of the downloads, replaced for tests of timing.
    #[cfg(test)]
    #[must_use]
    pub fn with_timing(mut self, timing: Timing) -> Self {
        self.timing = timing;
        self
    }

    /// The installed build.
    #[must_use]
    pub fn installed(&self) -> &Installed {
        &self.installed
    }

    /// The update settings.
    #[must_use]
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Checks for a newer release now, or when the interval since the last
    /// check has passed. `force` checks whatever the interval. Returns
    /// `None` when no check was due or the installed build is the latest.
    ///
    /// # Errors
    /// The [`Error`] of the first step that fails; a check that failed after
    /// it began has stored its time.
    pub async fn check(&self, force: bool) -> Result<Option<Release>, Error> {
        self.check_at(now(), force).await
    }

    /// As [`Self::check`] with the clock reading `now`.
    ///
    /// # Errors
    /// As [`Self::check`], and [`Error::Policy`] for a reading outside the
    /// supported instants.
    pub async fn check_at(&self, now: Instant, force: bool) -> Result<Option<Release>, Error> {
        let server = Server {
            engine: &self.engine,
            endpoint: &self.endpoint,
        };
        check::run(&server, &self.settings, &self.installed, now, force).await
    }

    /// Downloads the package of `release` to `target` (see [`download::fetch`]),
    /// calling `progress` after every chunk. The APK must declare the
    /// installed application id. Dropping the future cancels the download.
    ///
    /// # Errors
    /// The errors of [`download::fetch`] and of the stored speed setting.
    pub async fn download(
        &self,
        release: &Release,
        target: &Path,
        progress: impl FnMut(Progress),
    ) -> Result<(), Error> {
        let credentials = self.endpoint.credentials();
        let request = Request {
            url: &release.download_link,
            target,
            package: &self.installed.package,
            limit: MAX_PACKAGE_BYTES,
            min_speed: pace::min_speed(self.settings.timeout_speed_level()?),
            timing: self.timing,
        };
        download::fetch(
            self.engine.transport(),
            credentials.as_ref(),
            request,
            progress,
        )
        .await
    }

    /// Checks that the downloaded `package` is an APK of the installed
    /// application, which the platform then installs; see [`crate::install`].
    ///
    /// # Errors
    /// [`Error::Io`] and [`Error::Package`] when the file cannot be read as
    /// an APK, and [`Error::WrongPackage`] when it declares another
    /// application id.
    pub fn install(&self, package: &Path) -> Result<(), Error> {
        ensure_package(&mut File::open(package)?, &self.installed.package)
    }
}

/// The system clock as an update instant.
fn now() -> Instant {
    let elapsed = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    Instant {
        seconds: i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX),
        nanos: elapsed.subsec_nanos(),
    }
}

#[cfg(test)]
mod tests;
