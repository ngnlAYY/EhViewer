//! The settings the services read from the preferences at start and when a
//! reader loader opens.

use ehviewer_domain::settings::catalog;
use ehviewer_preferences::preferences::Preferences;
use ehviewer_spider::storage::DEFAULT_READ_CACHE_MIB;

use crate::services::Error;
use crate::services::stored::{boolean, integer, unsigned};

const READ_CACHE_SIZE: &str = catalog::READ_CACHE_SIZE.key;
const DESKTOP_SITE: &str = catalog::DESKTOP_SITE.key;
const PRELOAD_IMAGE: &str = catalog::PRELOAD_IMAGE.key;
const HARDWARE_BITMAP_THRESHOLD: &str = catalog::HARDWARE_BITMAP_THRESHOLD.key;
const CROP_BORDERS: &str = catalog::CROP_BORDER.key;
const SHOW_JAPANESE_TITLE: &str = catalog::SHOW_JPN_TITLE.key;
pub(in crate::services) const REQUEST_NEWS: &str = catalog::REQUEST_NEWS.key;
pub(in crate::services) const REQUEST_NEWS_TIME: &str = catalog::REQUEST_NEWS_TIME.key;
const SAVE_CRASH_LOG: &str = catalog::SAVE_CRASH_LOG.key;
const MEDIA_SCAN: &str = catalog::MEDIA_SCAN.key;

/// The startup settings; an absent key reads as its default.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each flag is an independent stored setting"
)]
pub struct Startup {
    /// The configured size of the read cache in mebibytes (default 640).
    pub read_cache_mib: i32,
    /// Whether requests carry the desktop `User-Agent` (default `true`).
    pub desktop_site: bool,
    /// How many pages ahead of the current one the reader preloads (default 5).
    pub preload_pages: u32,
    /// The longest image side, in pixels, up to which an image may live in
    /// hardware memory (default 16384).
    pub hardware_threshold: u32,
    /// Whether the reader crops uniform borders (default `false`).
    pub crop_borders: bool,
    /// Whether galleries show their Japanese title (default `false`).
    pub japanese_title: bool,
    /// Whether the daily event check runs (default `false`).
    pub request_news: bool,
    /// The local time of day of the daily check, in seconds (default 0).
    pub request_news_time: i32,
    /// Whether crash reports are written and the log is captured (default
    /// `true`).
    pub save_crash_log: bool,
    /// Whether media scanners may index the download directory (default
    /// `false`).
    pub media_scan: bool,
}

impl Startup {
    /// The settings stored in `preferences`.
    ///
    /// # Errors
    /// [`Error::Setting`] for a key that holds a value of another type, or a
    /// negative count or threshold.
    pub fn from_preferences(preferences: &Preferences) -> Result<Self, Error> {
        Ok(Self {
            read_cache_mib: integer(preferences, READ_CACHE_SIZE, DEFAULT_READ_CACHE_MIB)?,
            desktop_site: boolean(preferences, DESKTOP_SITE, true)?,
            preload_pages: unsigned(preferences, PRELOAD_IMAGE, 5)?,
            hardware_threshold: unsigned(preferences, HARDWARE_BITMAP_THRESHOLD, 16384)?,
            crop_borders: boolean(preferences, CROP_BORDERS, false)?,
            japanese_title: boolean(preferences, SHOW_JAPANESE_TITLE, false)?,
            request_news: boolean(preferences, REQUEST_NEWS, false)?,
            request_news_time: integer(preferences, REQUEST_NEWS_TIME, 0)?,
            save_crash_log: boolean(preferences, SAVE_CRASH_LOG, true)?,
            media_scan: boolean(preferences, MEDIA_SCAN, false)?,
        })
    }
}

#[cfg(test)]
mod tests;
