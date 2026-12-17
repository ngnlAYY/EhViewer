//! The settings the download manager reads.
//!
//! Settings live in the preferences file under fixed keys; an absent key reads
//! as the setting's default.

use ehviewer_domain::settings::catalog;
use std::time::Duration;

use ehviewer_net::gallery::GallerySite;
use ehviewer_preferences::preferences::{Preferences, Value};
use ehviewer_spider::Config;

use crate::error::Error;
use crate::filter_mode::FilterMode;
use crate::sort_mode::{self, SortMode};

const THREADS: &str = catalog::MULTI_THREAD_DOWNLOAD.key;
const DELAY: &str = catalog::DOWNLOAD_DELAY.key;
const ORIGINAL: &str = catalog::DOWNLOAD_ORIGIN_IMAGE.key;
const SAVE_AS_CBZ: &str = catalog::SAVE_AS_CBZ.key;
const SORT_MODE: &str = catalog::DOWNLOAD_SORT_MODE.key;
const FILTER_MODE: &str = catalog::DOWNLOAD_FILTER_MODE.key;
const TIMEOUT_SPEED_LEVEL: &str = catalog::TIMEOUT_SPEED.key;
const JAPANESE_TITLE: &str = catalog::SHOW_JPN_TITLE.key;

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
        let delay = integer(preferences, DELAY, 1000)?;
        let filter = integer(preferences, FILTER_MODE, FilterMode::DEFAULT.flag())?;
        Ok(Self {
            threads: integer(preferences, THREADS, 3)?,
            delay: Duration::from_millis(
                u64::try_from(delay).map_err(|_| Error::Setting(DELAY.to_owned()))?,
            ),
            original_images: boolean(preferences, ORIGINAL)?,
            save_as_cbz: boolean(preferences, SAVE_AS_CBZ)?,
            sort_mode: SortMode::decode(integer(preferences, SORT_MODE, sort_mode::DEFAULT_FLAG)?),
            filter_mode: FilterMode::from_flag(filter)
                .ok_or_else(|| Error::Setting(FILTER_MODE.to_owned()))?,
            timeout_speed_level: integer(preferences, TIMEOUT_SPEED_LEVEL, 6)?,
            japanese_title: boolean(preferences, JAPANESE_TITLE)?,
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

fn integer(preferences: &Preferences, key: &str, default: i32) -> Result<i32, Error> {
    match preferences.get(key) {
        None => Ok(default),
        Some(Value::Integer(value)) => Ok(*value),
        Some(_) => Err(Error::Setting(key.to_owned())),
    }
}

fn boolean(preferences: &Preferences, key: &str) -> Result<bool, Error> {
    match preferences.get(key) {
        None => Ok(false),
        Some(Value::Boolean(value)) => Ok(*value),
        Some(_) => Err(Error::Setting(key.to_owned())),
    }
}

#[cfg(test)]
mod tests;
