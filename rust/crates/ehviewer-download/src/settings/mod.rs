//! The settings the download manager reads.
//!
//! Settings live in the preferences file under fixed keys; an absent key reads
//! as the setting's default.

use ehviewer_domain::settings::catalog::{self, Setting};
use std::time::Duration;

use ehviewer_net::gallery::GallerySite;
use ehviewer_preferences::preferences::{Preferences, Value};
use ehviewer_spider::Config;

use crate::error::Error;
use crate::filter_mode::FilterMode;
use crate::sort_mode::SortMode;

/// The download settings.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Settings {
    /// The most pages fetched at once (default 3).
    pub threads: i32,
    /// The least time between two page requests of a gallery (default one
    /// second).
    pub delay: Duration,
    /// Whether original images are downloaded (default `false`).
    pub original_images: bool,
    /// Whether a finished download is packed into a CBZ file (default
    /// `false`).
    pub save_as_cbz: bool,
    /// The order of the download list (default newest first).
    pub sort_mode: SortMode,
    /// The grouping of the download list (default by artist).
    pub filter_mode: FilterMode,
    /// The speed exponent below which a transfer times out (default 6): the
    /// speed is 2^level KiB/s, and level 3 disables the watchdog.
    pub timeout_speed_level: i32,
    /// Whether the Japanese title is shown where there is one (default
    /// `false`).
    pub japanese_title: bool,
}

impl Settings {
    /// The settings stored in `preferences`.
    ///
    /// # Errors
    /// [`Error::Setting`] for a key that holds a value of another type, a
    /// negative delay or an unknown filter mode.
    pub fn from_preferences(preferences: &Preferences) -> Result<Self, Error> {
        let delay = integer(preferences, catalog::DOWNLOAD_DELAY)?;
        let filter = integer(preferences, catalog::DOWNLOAD_FILTER_MODE)?;
        Ok(Self {
            threads: integer(preferences, catalog::MULTI_THREAD_DOWNLOAD)?,
            delay: Duration::from_millis(
                u64::try_from(delay).map_err(|_| invalid(catalog::DOWNLOAD_DELAY))?,
            ),
            original_images: boolean(preferences, catalog::DOWNLOAD_ORIGIN_IMAGE)?,
            save_as_cbz: boolean(preferences, catalog::SAVE_AS_CBZ)?,
            sort_mode: SortMode::decode(integer(preferences, catalog::DOWNLOAD_SORT_MODE)?),
            filter_mode: FilterMode::from_flag(filter)
                .ok_or_else(|| invalid(catalog::DOWNLOAD_FILTER_MODE))?,
            timeout_speed_level: integer(preferences, catalog::TIMEOUT_SPEED)?,
            japanese_title: boolean(preferences, catalog::SHOW_JPN_TITLE)?,
        })
    }

    /// The spider configuration these settings give for `site`: the worker
    /// limit (at least one), the request delay and the image kind, on top of
    /// `base`.
    #[must_use]
    pub fn spider_config(&self, site: GallerySite, base: &Config) -> Config {
        Config {
            site,
            threads: usize::try_from(self.threads).unwrap_or(0).max(1),
            delay: self.delay,
            download_original: self.original_images,
            timeout_speed_level: self.timeout_speed_level,
            ..base.clone()
        }
    }
}

fn integer(preferences: &Preferences, setting: Setting) -> Result<i32, Error> {
    match preferences.get(setting.key) {
        None => Ok(setting.default_number()),
        Some(Value::Integer(value)) => Ok(*value),
        Some(_) => Err(invalid(setting)),
    }
}

fn boolean(preferences: &Preferences, setting: Setting) -> Result<bool, Error> {
    match preferences.get(setting.key) {
        None => Ok(setting.default_flag()),
        Some(Value::Boolean(value)) => Ok(*value),
        Some(_) => Err(invalid(setting)),
    }
}

fn invalid(setting: Setting) -> Error {
    Error::Setting(setting.key.to_owned())
}

#[cfg(test)]
mod tests;
