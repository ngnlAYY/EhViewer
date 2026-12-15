//! The settings the screens change, with the effects a change has beyond the
//! settings file.

use ehviewer_domain::settings::catalog;
use ehviewer_net::gallery::GallerySite;
use ehviewer_preferences::preferences::Value;

use super::startup::{REQUEST_NEWS, REQUEST_NEWS_TIME};
use super::{Error, Services, crash, daily};

const SAVE_CRASH_LOG: &str = catalog::SAVE_CRASH_LOG.key;

impl Services {
    /// Stores whether the daily event check runs and at which local time of
    /// day (seconds after midnight), and makes the platform's job match: with
    /// `enabled` the unique periodic job is replaced and first runs at the
    /// next `time_of_day`, without it the job is cancelled. The settings screen
    /// calls this when either setting changes.
    ///
    /// # Errors
    /// [`Error::Setting`] for a time outside one day, [`Error::Settings`] when
    /// the settings file cannot be written, [`Error::Platform`] when the
    /// scheduler refuses; the settings are stored then.
    pub fn request_news(&self, enabled: bool, time_of_day: i32) -> Result<(), Error> {
        let schedule = daily::plan(enabled, time_of_day, &*self.clock)?;
        self.settings.change(|preferences| {
            preferences.set(REQUEST_NEWS.to_owned(), Value::Boolean(enabled));
            preferences.set(REQUEST_NEWS_TIME.to_owned(), Value::Integer(time_of_day));
        })?;
        match &self.scheduler {
            Some(scheduler) => scheduler.schedule(schedule.as_ref()),
            None => Ok(()),
        }
    }

    /// Stores the gallery site requests go to. A change while the account is
    /// signed in then reads the new site's settings page, which stores the
    /// favorite category names; a failed read is logged and is not an error of
    /// this call. The settings screen calls this when the setting changes.
    ///
    /// # Errors
    /// [`Error::Data`] when the settings file cannot be read or written, or a
    /// stored value has another type; the site is stored first.
    pub async fn set_gallery_site(&self, site: GallerySite) -> Result<(), Error> {
        let settings = self.data.settings();
        let changed = settings.gallery_site()? != site;
        settings.set_gallery_site(site)?;
        if changed && settings.has_signed_in(false)? && self.data.user_config(site).await.is_err() {
            log::warn!("The settings page could not be read after a site change");
        }
        Ok(())
    }

    /// Stores whether crash reports are written and the log is captured, and
    /// applies it at once.
    ///
    /// # Errors
    /// [`Error::Settings`] when the settings file cannot be written.
    pub fn set_save_crash_log(&self, enabled: bool) -> Result<(), Error> {
        self.settings.change(|preferences| {
            preferences.set(SAVE_CRASH_LOG.to_owned(), Value::Boolean(enabled));
        })?;
        crash::set_enabled(enabled);
        Ok(())
    }
}
