//! The settings the screens change, with the effects a change has beyond the
//! settings file.

use std::sync::Arc;

use ehviewer_data::Data;
use ehviewer_data::clock::Clock;
use ehviewer_domain::settings::catalog;
use ehviewer_net::gallery::GallerySite;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;

use crate::services::startup::{REQUEST_NEWS, REQUEST_NEWS_TIME};
use crate::services::{DailyScheduler, Error, Services, crash, daily};

const SAVE_CRASH_LOG: &str = catalog::SAVE_CRASH_LOG.key;

/// The parts of the services the changes run on.
#[derive(Clone)]
pub(crate) struct Changes {
    pub settings: SharedPreferences,
    pub clock: Arc<dyn Clock>,
    pub scheduler: Option<Arc<dyn DailyScheduler>>,
    pub data: Arc<Data>,
}

impl Changes {
    /// See [`Services::request_news`].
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

    /// See [`Services::set_gallery_site`].
    pub async fn set_gallery_site(&self, site: GallerySite) -> Result<(), Error> {
        let settings = self.data.settings();
        let changed = settings.gallery_site()? != site;
        settings.set_gallery_site(site)?;
        if changed && settings.has_signed_in(false)? && self.data.user_config(site).await.is_err() {
            log::warn!("The settings page could not be read after a site change");
        }
        Ok(())
    }

    /// See [`Services::set_save_crash_log`].
    pub fn set_save_crash_log(&self, enabled: bool) -> Result<(), Error> {
        self.settings.change(|preferences| {
            preferences.set(SAVE_CRASH_LOG.to_owned(), Value::Boolean(enabled));
        })?;
        crash::set_enabled(enabled);
        Ok(())
    }
}

impl Services {
    pub(crate) fn changes(&self) -> Changes {
        Changes {
            settings: self.settings.clone(),
            clock: Arc::clone(&self.clock),
            scheduler: self.scheduler.clone(),
            data: Arc::clone(&self.data),
        }
    }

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
        self.changes().request_news(enabled, time_of_day)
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
        self.changes().set_gallery_site(site).await
    }

    /// Stores whether crash reports are written and the log is captured, and
    /// applies it at once.
    ///
    /// # Errors
    /// [`Error::Settings`] when the settings file cannot be written.
    pub fn set_save_crash_log(&self, enabled: bool) -> Result<(), Error> {
        self.changes().set_save_crash_log(enabled)
    }
}
