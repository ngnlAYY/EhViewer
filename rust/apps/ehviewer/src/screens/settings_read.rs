//! The screen hosts' reads and writes of the settings. A read takes the
//! settings lock once however many settings it picks, and clones no map.

use ehviewer_preferences::preferences::{Preferences, Value};
use ehviewer_preferences::shared::SharedPreferences;

/// Runs `pick` over the stored settings, or over empty ones, where every
/// setting is absent, when the file cannot be read.
pub(super) fn read<T>(settings: &SharedPreferences, pick: impl Fn(&Preferences) -> T) -> T {
    settings
        .with(&pick)
        .unwrap_or_else(|_| pick(&Preferences::default()))
}

/// Writes `value` under `key`, or removes the key for `None`; a failure to read
/// the settings file is only logged.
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
