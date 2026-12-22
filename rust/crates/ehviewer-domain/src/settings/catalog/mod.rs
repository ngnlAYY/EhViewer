//! The settings the application stores: each key with the value it reads as
//! while none is stored.
//!
//! A setting whose default depends on the running build or the stored session
//! is [`Default::Derived`]; its reader states the rule. The favorites
//! category titles and counts are one setting per slot ([`favorite_title_key`],
//! [`favorite_count_key`]).

/// The value a setting reads as while none is stored.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Default {
    /// A flag.
    Boolean(bool),
    /// A 32-bit integer.
    Integer(i32),
    /// Text.
    Text(&'static str),
    /// Nothing: the setting has no value until one is stored.
    Unset,
    /// A value the reader works out (the build's channel and commit time, the
    /// cookies' sign-in state).
    Derived,
}

/// One stored setting.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Setting {
    /// The key in the preferences file.
    pub key: &'static str,
    /// The value it reads as while none is stored.
    pub default: Default,
}

impl Setting {
    /// The flag it reads as while none is stored: `false` unless the default
    /// is a flag.
    #[must_use]
    pub const fn default_flag(self) -> bool {
        matches!(self.default, Default::Boolean(true))
    }

    /// The number it reads as while none is stored: 0 unless the default is a
    /// number.
    #[must_use]
    pub const fn default_number(self) -> i32 {
        match self.default {
            Default::Integer(value) => value,
            _ => 0,
        }
    }
}

/// How many favorites categories the site has.
pub const FAVORITE_SLOTS: usize = 10;

/// The key of the title of favorites category `slot`.
#[must_use]
pub fn favorite_title_key(slot: i32) -> String {
    format!("fav_cat_{slot}")
}

/// The title favorites category `slot` reads as while none is stored.
#[must_use]
pub fn favorite_title_default(slot: i32) -> String {
    format!("Favorites {slot}")
}

/// The key of the number of galleries in favorites category `slot` (0 while
/// none is stored).
#[must_use]
pub fn favorite_count_key(slot: usize) -> String {
    format!("fav_count_{slot}")
}

macro_rules! default {
    (boolean, $value:expr) => {
        Default::Boolean($value)
    };
    (integer, $value:expr) => {
        Default::Integer($value)
    };
    (text, $value:expr) => {
        Default::Text($value)
    };
    (unset) => {
        Default::Unset
    };
    (derived) => {
        Default::Derived
    };
}

macro_rules! settings {
    ($($(#[$doc:meta])* $name:ident = $kind:ident($key:literal $(, $value:expr)?);)*) => {
        $($(#[$doc])* pub const $name: Setting = Setting {
            key: $key,
            default: default!($kind $(, $value)?),
        };)*

        /// Every setting but the per-slot favorites titles and counts.
        pub const ALL: &[Setting] = &[$($name),*];
    };
}

settings! {
    /// `fav_cloud`: default 0.
    FAVORITE_CLOUD_COUNT = integer("fav_cloud", 0);
    /// `gallery_site_2`: default 0.
    GALLERY_SITE = integer("gallery_site_2", 0);
    /// `default_favorite_slot`: default -2.
    DEFAULT_FAVORITE_SLOT = integer("default_favorite_slot", -2);
    /// `theme_2`: default -1.
    THEME = integer("theme_2", -1);
    /// `black_dark_theme`: default false.
    BLACK_DARK_THEME = boolean("black_dark_theme", false);
    /// `harmonize_category_color`: default true.
    HARMONIZE_CATEGORY_COLOR = boolean("harmonize_category_color", true);
    /// `launch_page_2`: default 0.
    LAUNCH_PAGE = integer("launch_page_2", 0);
    /// `list_mode_2`: default 0.
    LIST_MODE = integer("list_mode_2", 0);
    /// `list_tile_size`: default 40.
    LIST_THUMB_SIZE = integer("list_tile_size", 40);
    /// `detail_size_2`: default 0.
    DETAIL_SIZE = integer("detail_size_2", 0);
    /// `thumb_columns`: default 3.
    THUMB_COLUMNS = integer("thumb_columns", 3);
    /// `show_gallery_pages`: default true.
    SHOW_GALLERY_PAGES = boolean("show_gallery_pages", true);
    /// `show_reading_progress`: default false.
    SHOW_READING_PROGRESS = boolean("show_reading_progress", false);
    /// `show_vote_status`: default false.
    SHOW_VOTE_STATUS = boolean("show_vote_status", false);
    /// `show_gallery_comments`: default true.
    SHOW_COMMENTS = boolean("show_gallery_comments", true);
    /// `comment_threshold`: default -100.
    COMMENT_THRESHOLD = integer("comment_threshold", -100);
    /// `show_tag_translations`: default false.
    SHOW_TAG_TRANSLATIONS = boolean("show_tag_translations", false);
    /// `cellular_network_warning`: default false.
    METERED_NETWORK_WARNING = boolean("cellular_network_warning", false);
    /// `show_jpn_title`: default false.
    SHOW_JPN_TITLE = boolean("show_jpn_title", false);
    /// `request_news`: default false.
    REQUEST_NEWS = boolean("request_news", false);
    /// `hide_hv_events`: default false.
    HIDE_HV_EVENTS = boolean("hide_hv_events", false);
    /// `media_scan`: default false.
    MEDIA_SCAN = boolean("media_scan", false);
    /// `download_thread_2`: default 3.
    MULTI_THREAD_DOWNLOAD = integer("download_thread_2", 3);
    /// `download_delay_3`: default 1000.
    DOWNLOAD_DELAY = integer("download_delay_3", 1000);
    /// `timeout_speed_level`: default 6.
    TIMEOUT_SPEED = integer("timeout_speed_level", 6);
    /// `preload_image_2`: default 5.
    PRELOAD_IMAGE = integer("preload_image_2", 5);
    /// `download_origin_image`: default false.
    DOWNLOAD_ORIGIN_IMAGE = boolean("download_origin_image", false);
    /// `save_as_cbz`: default false.
    SAVE_AS_CBZ = boolean("save_as_cbz", false);
    /// `archive_metadata`: default true.
    ARCHIVE_METADATA = boolean("archive_metadata", true);
    /// `require_unlock`: default false.
    SECURITY = boolean("require_unlock", false);
    /// `require_unlock_delay`: default 0.
    SECURITY_DELAY = integer("require_unlock_delay", 0);
    /// `enable_secure`: default false.
    ENABLED_SECURITY = boolean("enable_secure", false);
    /// `save_parse_error_body`: default true.
    SAVE_PARSE_ERROR_BODY = boolean("save_parse_error_body", true);
    /// `save_crash_log`: default true.
    SAVE_CRASH_LOG = boolean("save_crash_log", true);
    /// `read_cache_size_2`: default 640.
    READ_CACHE_SIZE = integer("read_cache_size_2", 640);
    /// `hardware_bitmap_threshold`: default 16384.
    HARDWARE_BITMAP_THRESHOLD = integer("hardware_bitmap_threshold", 16384);
    /// `preload_thumb_aggressively`: default false.
    PRELOAD_THUMB_AGGRESSIVELY = boolean("preload_thumb_aggressively", false);
    /// `animate_items`: default true.
    ANIMATE_ITEMS = boolean("animate_items", true);
    /// `desktop_site`: default true.
    DESKTOP_SITE = boolean("desktop_site", true);
    /// `backup_before_update`: default false.
    BACKUP_BEFORE_UPDATE = boolean("backup_before_update", false);
    /// `ci_update_channel`: its default is derived when it is read.
    CI_UPDATE_CHANNEL = derived("ci_update_channel");
    /// `update_interval_days`: default 7.
    UPDATE_INTERVAL_DAYS = integer("update_interval_days", 7);
    /// `language_filter`: default -1.
    LANGUAGE_FILTER = integer("language_filter", -1);
    /// `download_sort_mode`: default 5.
    DOWNLOAD_SORT_MODE = integer("download_sort_mode", 5);
    /// `download_filter_mode`: default 1.
    DOWNLOAD_FILTER_MODE = integer("download_filter_mode", 1);
    /// `has_signed_in`: its default is derived when it is read.
    HAS_SIGNED_IN = derived("has_signed_in");
    /// `need_sign_in`: default true.
    NEED_SIGN_IN = boolean("need_sign_in", true);
    /// `grid_view`: default false.
    GRID_VIEW = boolean("grid_view", false);
    /// `qs_save_progress`: default true.
    QS_SAVE_PROGRESS = boolean("qs_save_progress", true);
    /// `display_name`: unset by default.
    DISPLAY_NAME = unset("display_name");
    /// `avatar`: unset by default.
    AVATAR = unset("avatar");
    /// `recent_download_label`: unset by default.
    RECENT_DOWNLOAD_LABEL = unset("recent_download_label");
    /// `image_scheme`: unset by default.
    DOWNLOAD_SCHEME = unset("image_scheme");
    /// `image_authority`: unset by default.
    DOWNLOAD_AUTHORITY = unset("image_authority");
    /// `image_path`: unset by default.
    DOWNLOAD_PATH = unset("image_path");
    /// `image_query`: unset by default.
    DOWNLOAD_QUERY = unset("image_query");
    /// `image_fragment`: unset by default.
    DOWNLOAD_FRAGMENT = unset("image_fragment");
    /// `archive_passwds`: unset by default.
    ARCHIVE_PASSWDS = unset("archive_passwds");
    /// `app_link_verify_tip`: default false.
    APP_LINK_VERIFY_TIP = boolean("app_link_verify_tip", false);
    /// `has_default_download_label`: default false.
    HAS_DEFAULT_DOWNLOAD_LABEL = boolean("has_default_download_label", false);
    /// `include_pic`: default true.
    REMOVE_IMAGE_FILES = boolean("include_pic", true);
    /// `recent_fav_cat`: default -2.
    RECENT_FAVORITE_CATEGORY = integer("recent_fav_cat", -2);
    /// `clipboard_text_hash_code`: default 0.
    CLIPBOARD_TEXT_HASH_CODE = integer("clipboard_text_hash_code", 0);
    /// `request_news_time`: default 0.
    REQUEST_NEWS_TIME = integer("request_news_time", 0);
    /// `last_dawn_days`: default 0.
    LAST_DAWN_DAYS = integer("last_dawn_days", 0);
    /// `recent_toplist`: default "11".
    RECENT_TOPLIST = text("recent_toplist", "11");
    /// `default_download_label`: unset by default.
    DEFAULT_DOWNLOAD_LABEL = unset("default_download_label");
    /// `last_update_time`: its default is derived when it is read.
    LAST_UPDATE_TIME = derived("last_update_time");
    /// `crop_borders`: default false.
    CROP_BORDER = boolean("crop_borders", false);
    /// `pref_color_filter_key`: default false.
    COLOR_FILTER = boolean("pref_color_filter_key", false);
    /// `color_filter_value`: default 0.
    COLOR_FILTER_VALUE = integer("color_filter_value", 0);
    /// `color_filter_mode`: default 0.
    COLOR_FILTER_MODE = integer("color_filter_mode", 0);
    /// `pref_custom_brightness_key`: default false.
    CUSTOM_BRIGHTNESS = boolean("pref_custom_brightness_key", false);
    /// `custom_brightness_value`: default 0.
    CUSTOM_BRIGHTNESS_VALUE = integer("custom_brightness_value", 0);
    /// `pref_default_reading_mode_key`: default 0.
    READING_MODE = integer("pref_default_reading_mode_key", 0);
    /// `pref_default_orientation_type_key`: default 0.
    ORIENTATION_MODE = integer("pref_default_orientation_type_key", 0);
    /// `pref_show_reader_seekbar`: default true.
    SHOW_READER_SEEKBAR = boolean("pref_show_reader_seekbar", true);
    /// `pref_show_page_number_key`: default true.
    SHOW_PAGE_NUMBER = boolean("pref_show_page_number_key", true);
    /// `pref_reader_theme_key`: default 1.
    READER_THEME = integer("pref_reader_theme_key", 1);
    /// `pref_double_tap_to_zoom`: default true.
    DOUBLE_TAP_TO_ZOOM = boolean("pref_double_tap_to_zoom", true);
    /// `fullscreen`: default true.
    FULLSCREEN = boolean("fullscreen", true);
    /// `cutout_short`: default true.
    CUTOUT_SHORT = boolean("cutout_short", true);
    /// `pref_keep_screen_on_key`: default true.
    KEEP_SCREEN_ON = boolean("pref_keep_screen_on_key", true);
    /// `reader_long_tap`: default true.
    READER_LONG_TAP_ACTION = boolean("reader_long_tap", true);
    /// `pref_enable_transitions_key`: default true.
    PAGE_TRANSITIONS = boolean("pref_enable_transitions_key", true);
    /// `reader_volume_keys`: default false.
    READ_WITH_VOLUME_KEYS = boolean("reader_volume_keys", false);
    /// `reader_volume_keys_inverted`: default false.
    READ_WITH_VOLUME_KEYS_INVERTED = boolean("reader_volume_keys_inverted", false);
    /// `pref_grayscale`: default false.
    GRAY_SCALE = boolean("pref_grayscale", false);
    /// `pref_inverted_colors`: default false.
    INVERTED_COLORS = boolean("pref_inverted_colors", false);
    /// `reader_navigation_mode_webtoon`: default 0.
    READER_WEBTOON_NAV = integer("reader_navigation_mode_webtoon", 0);
    /// `reader_navigation_mode_pager`: default 0.
    READER_PAGER_NAV = integer("reader_navigation_mode_pager", 0);
    /// `reader_tapping_inverted_2`: default 0.
    READER_PAGER_NAV_INVERTED = integer("reader_tapping_inverted_2", 0);
    /// `reader_tapping_inverted_webtoon_2`: default 0.
    READER_WEBTOON_NAV_INVERTED = integer("reader_tapping_inverted_webtoon_2", 0);
    /// `webtoon_side_padding`: default 0.
    WEBTOON_SIDE_PADDING = integer("webtoon_side_padding", 0);
    /// `navigate_pan`: default true.
    NAVIGATE_TO_PAN = boolean("navigate_pan", true);
    /// `pref_image_scale_type_key`: default 1.
    IMAGE_SCALE_TYPE = integer("pref_image_scale_type_key", 1);
    /// `landscape_zoom`: default false.
    LANDSCAPE_ZOOM = boolean("landscape_zoom", false);
    /// `pref_zoom_start_key`: default 1.
    ZOOM_START = integer("pref_zoom_start_key", 1);
    /// `reader_navigation_overlay_new_user`: default true.
    SHOW_NAVIGATION_OVERLAY_NEW_USER = boolean("reader_navigation_overlay_new_user", true);
    /// `reader_navigation_overlay_on_start`: default false.
    SHOW_NAVIGATION_OVERLAY_ON_START = boolean("reader_navigation_overlay_on_start", false);
}

#[cfg(test)]
mod tests;
