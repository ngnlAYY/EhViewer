//! The settings the download manager reads.
//!
//! Settings live in the preferences file under fixed keys; an absent key reads
//! as the setting's default.

use std::time::Duration;

use ehviewer_net::gallery::GallerySite;
use ehviewer_preferences::preferences::{Preferences, Value};
use ehviewer_spider::Config;

use crate::error::Error;
use crate::filter_mode::FilterMode;
use crate::sort_mode::{self, SortMode};

const THREADS: &str = "download_thread_2";
const DELAY: &str = "download_delay_3";
const ORIGINAL: &str = "download_origin_image";
const SAVE_AS_CBZ: &str = "save_as_cbz";
const SORT_MODE: &str = "download_sort_mode";
const FILTER_MODE: &str = "download_filter_mode";
const JAPANESE_TITLE: &str = "show_jpn_title";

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
