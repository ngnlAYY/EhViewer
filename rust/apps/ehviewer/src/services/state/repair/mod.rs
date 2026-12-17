//! The repairs of the stored settings, which run before any setting is read.

use ehviewer_domain::reader_options::Orientation;
use ehviewer_domain::settings::catalog;
use ehviewer_domain::settings::{RepairFacts, plan_repair};
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;

use crate::services::Error;
use crate::services::stored::{integer, optional_text};

const SHOW_TAG_TRANSLATIONS: &str = catalog::SHOW_TAG_TRANSLATIONS.key;
const DOWNLOAD_FILTER_MODE: &str = catalog::DOWNLOAD_FILTER_MODE.key;
const RECENT_DOWNLOAD_LABEL: &str = catalog::RECENT_DOWNLOAD_LABEL.key;
const ORIENTATION_MODE: &str = catalog::ORIENTATION_MODE.key;

/// The orientation mode a setting that was never stored reads as.
const DEFAULT_ORIENTATION_MODE: i32 = Orientation::Default.preference();
/// The download filter mode a setting that was never stored reads as.
const DEFAULT_FILTER_MODE: i32 = 1;

/// The country whose locale turns tag translations on until the user chooses.
const TRANSLATION_COUNTRY: &str = "CN";

/// The switches the application no longer has; each is removed when stored.
const RETIRED: [&str; 33] = [
    "use_rust_core",
    "use_rust_core_auth",
    "use_rust_core_user_config",
    "use_rust_core_session_policy",
    "use_rust_core_session_lifecycle",
    "use_rust_core_gallery_comments",
    "use_rust_core_gallery_detail",
    "use_rust_core_gallery_navigation",
    "use_rust_core_gallery_list",
    "use_rust_core_gallery_list_url",
    "use_rust_core_gallery_list_url_parser",
    "use_rust_core_gallery_preview",
    "use_rust_core_gallery_token",
    "use_rust_core_gallery_metadata",
    "use_rust_core_gallery_archive",
    "use_rust_core_news",
    "use_rust_core_gallery_comment_vote",
    "use_rust_core_favorites_url",
    "use_rust_core_gallery_favorites",
    "use_rust_core_favorite_mutation",
    "use_rust_core_gallery_tag_vote",
    "use_rust_core_gallery_rate",
    "use_rust_core_gallery_archive_request",
    "use_rust_core_image_limits",
    "use_rust_core_torrent",
    "use_rust_core_reader_page",
    "use_rust_core_reader_mpv",
    "use_rust_core_reader_schedule",
    "use_rust_core_reader_fetch",
    "use_rust_core_download_queue",
    "use_rust_core_archive_validation",
    "use_rust_core_archive_reader",
    "use_rust_core_archive_writer",
];

/// Prepares the settings file for its first reader: removes the retired
/// switches, turns tag translations on for a locale of `CN` that never chose,
/// resets a missing recent download label when downloads are grouped by artist,
/// and removes an orientation mode the reader does not know.
///
/// # Errors
/// [`Error::Settings`] when the file cannot be read or written;
/// [`Error::Setting`] when a setting the repairs read holds a value of
/// another type.
pub fn initialize(settings: &SharedPreferences, country: &str) -> Result<(), Error> {
    let preferences = settings.read()?;
    let plan = plan_repair(&RepairFacts {
        chinese_locale: country == TRANSLATION_COUNTRY,
        show_tag_translations_absent: preferences.get(SHOW_TAG_TRANSLATIONS).is_none(),
        download_filter_mode: integer(&preferences, DOWNLOAD_FILTER_MODE, DEFAULT_FILTER_MODE)?,
        recent_download_label: optional_text(&preferences, RECENT_DOWNLOAD_LABEL)?,
        orientation_mode: integer(&preferences, ORIENTATION_MODE, DEFAULT_ORIENTATION_MODE)?,
        valid_orientation_modes: Orientation::ALL.map(Orientation::preference).to_vec(),
    });
    settings.change(|preferences| {
        for key in RETIRED {
            preferences.remove(key);
        }
        if plan.enable_tag_translations {
            preferences.set(SHOW_TAG_TRANSLATIONS.to_owned(), Value::Boolean(true));
        }
        if plan.reset_recent_download_label {
            preferences.set(
                RECENT_DOWNLOAD_LABEL.to_owned(),
                Value::String(String::new()),
            );
        }
        if plan.remove_orientation_mode {
            preferences.remove(ORIENTATION_MODE);
        }
    })?;
    Ok(())
}

#[cfg(test)]
mod tests;
