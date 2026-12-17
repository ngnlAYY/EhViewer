//! Shared helpers for reading and writing [`SharedPreferences`] from screen
//! hosts without cloning the underlying preference map.

use ehviewer_preferences::preferences::{Preferences, Value};
use ehviewer_preferences::shared::SharedPreferences;

/// Runs `pick` against the current in-memory [`Preferences`] snapshot without
/// cloning the map.
pub(super) fn read_with<T>(
    settings: &SharedPreferences,
    pick: impl FnOnce(&Preferences) -> T,
) -> Option<T> {
    settings.with(pick).ok()
}

/// Runs `pick` against the current in-memory [`Preferences`] snapshot and
/// flattens an optional result.
pub(super) fn read_option<T>(
    settings: &SharedPreferences,
    pick: impl FnOnce(&Preferences) -> Option<T>,
) -> Option<T> {
    settings.with(pick).ok().flatten()
}

/// Writes or clears `key` in `settings`, logging any persistence failure.
pub(super) fn write_value(settings: &SharedPreferences, key: &str, value: Option<Value>) {
    let stored = settings.change(|preferences| match value {
        Some(value) => preferences.set(key.to_owned(), value),
        None => {
            preferences.remove(key);
        }
    });
    if let Err(error) = stored {
        log::error!("setting {key}: {error}");
    }
}
