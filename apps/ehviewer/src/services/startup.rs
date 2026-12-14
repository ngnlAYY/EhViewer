//! The settings the services read once while they start.

use ehviewer_preferences::preferences::Preferences;
use ehviewer_spider::storage::DEFAULT_READ_CACHE_MIB;

use super::Error;
use super::stored::{boolean, integer, unsigned};

const READ_CACHE_SIZE: &str = "read_cache_size_2";
const DESKTOP_SITE: &str = "desktop_site";
const PRELOAD_IMAGE: &str = "preload_image_2";
const HARDWARE_BITMAP_THRESHOLD: &str = "hardware_bitmap_threshold";
const CROP_BORDERS: &str = "crop_borders";
const SHOW_JAPANESE_TITLE: &str = "show_jpn_title";
pub(super) const REQUEST_NEWS: &str = "request_news";
pub(super) const REQUEST_NEWS_TIME: &str = "request_news_time";
const SAVE_CRASH_LOG: &str = "save_crash_log";
const MEDIA_SCAN: &str = "media_scan";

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
