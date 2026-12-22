//! The settings the services read from the preferences at start and when a
//! reader loader opens.

use ehviewer_data::settings::TypedRead;
use ehviewer_domain::settings::catalog::{self, Setting};
use ehviewer_preferences::preferences::Preferences;

use crate::services::Error;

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
            read_cache_mib: preferences.try_number(catalog::READ_CACHE_SIZE)?,
            desktop_site: preferences.try_flag(catalog::DESKTOP_SITE)?,
            preload_pages: unsigned(preferences, catalog::PRELOAD_IMAGE)?,
            hardware_threshold: unsigned(preferences, catalog::HARDWARE_BITMAP_THRESHOLD)?,
            crop_borders: preferences.try_flag(catalog::CROP_BORDER)?,
            japanese_title: preferences.try_flag(catalog::SHOW_JPN_TITLE)?,
            request_news: preferences.try_flag(catalog::REQUEST_NEWS)?,
            request_news_time: preferences.try_number(catalog::REQUEST_NEWS_TIME)?,
            save_crash_log: preferences.try_flag(catalog::SAVE_CRASH_LOG)?,
            media_scan: preferences.try_flag(catalog::MEDIA_SCAN)?,
        })
    }
}

/// The non-negative number stored for `setting`.
fn unsigned(preferences: &Preferences, setting: Setting) -> Result<u32, Error> {
    u32::try_from(preferences.try_number(setting)?).map_err(|_| Error::Setting(setting.key))
}

#[cfg(test)]
mod tests;
