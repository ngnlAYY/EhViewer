//! The update settings in the preferences file.
//!
//! An absent key reads as the setting's default; a key holding a value of
//! another type is [`Error::SettingType`].

use ehviewer_domain::settings::catalog;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;

use crate::{Error, Installed};

const CI_CHANNEL: &str = catalog::CI_UPDATE_CHANNEL.key;
const INTERVAL_DAYS: &str = catalog::UPDATE_INTERVAL_DAYS.key;
const LAST_UPDATE_TIME: &str = catalog::LAST_UPDATE_TIME.key;
const TIMEOUT_SPEED_LEVEL: &str = catalog::TIMEOUT_SPEED.key;

/// The days between two checks unless the setting says otherwise.
pub const DEFAULT_INTERVAL_DAYS: i32 = catalog::UPDATE_INTERVAL_DAYS.default_number();
/// The transfer speed level unless the setting says otherwise.
pub const DEFAULT_TIMEOUT_SPEED_LEVEL: i32 = catalog::TIMEOUT_SPEED.default_number();

/// The update settings of one preferences file.
#[derive(Clone)]
pub struct Settings {
    file: SharedPreferences,
    snapshot: bool,
    commit_time: i64,
}

impl Settings {
    /// The settings of `file` for the build `installed`, whose snapshot flag
    /// and commit time are the defaults of the CI channel and of the last check.
    #[must_use]
    pub fn new(file: SharedPreferences, installed: &Installed) -> Self {
        Self {
            file,
            snapshot: installed.snapshot,
            commit_time: installed.commit_time,
        }
    }

    /// Whether the check follows the CI builds instead of the releases
    /// (default: whether the build is a snapshot).
    ///
    /// # Errors
    /// The errors of reading the file and of a value of another type.
    pub fn ci_channel(&self) -> Result<bool, Error> {
        self.read(CI_CHANNEL, self.snapshot, |value| match value {
            Value::Boolean(flag) => Some(*flag),
            _ => None,
        })
    }

    /// Stores the channel.
    ///
    /// # Errors
    /// The errors of reading and writing the file.
    pub fn set_ci_channel(&self, ci: bool) -> Result<(), Error> {
        self.write(CI_CHANNEL, Value::Boolean(ci))
    }

    /// The days between two checks; zero never checks unless forced (default
    /// [`DEFAULT_INTERVAL_DAYS`]). A negative value is kept as stored.
    ///
    /// # Errors
    /// As [`Self::ci_channel`].
    pub fn interval_days(&self) -> Result<i32, Error> {
        self.read(INTERVAL_DAYS, DEFAULT_INTERVAL_DAYS, integer)
    }

    /// Stores the days between two checks.
    ///
    /// # Errors
    /// As [`Self::set_ci_channel`].
    #[cfg(test)]
    pub fn set_interval_days(&self, days: i32) -> Result<(), Error> {
        self.write(INTERVAL_DAYS, Value::Integer(days))
    }

    /// The epoch second of the last check (default: the build's commit time).
    ///
    /// # Errors
    /// As [`Self::ci_channel`].
    pub fn last_update_time(&self) -> Result<i64, Error> {
        self.read(LAST_UPDATE_TIME, self.commit_time, |value| match value {
            Value::Long(seconds) => Some(*seconds),
            _ => None,
        })
    }

    /// Stores the epoch second of the last check.
    ///
    /// # Errors
    /// As [`Self::set_ci_channel`].
    pub fn set_last_update_time(&self, seconds: i64) -> Result<(), Error> {
        self.write(LAST_UPDATE_TIME, Value::Long(seconds))
    }

    /// The speed exponent of the slowest acceptable transfer, as
    /// [`ehviewer_http::pace::min_speed`] reads it (default
    /// [`DEFAULT_TIMEOUT_SPEED_LEVEL`]); the download settings own it.
    ///
    /// # Errors
    /// As [`Self::ci_channel`].
    pub fn timeout_speed_level(&self) -> Result<i32, Error> {
        self.read(TIMEOUT_SPEED_LEVEL, DEFAULT_TIMEOUT_SPEED_LEVEL, integer)
    }

    fn read<T>(
        &self,
        key: &'static str,
        default: T,
        pick: impl FnOnce(&Value) -> Option<T>,
    ) -> Result<T, Error> {
        self.file.with(|preferences| match preferences.get(key) {
            None => Ok(default),
            Some(value) => pick(value).ok_or(Error::SettingType(key)),
        })?
    }

    fn write(&self, key: &str, value: Value) -> Result<(), Error> {
        self.file
            .change(|preferences| preferences.set(key.to_owned(), value))?;
        Ok(())
    }
}

fn integer(value: &Value) -> Option<i32> {
    match value {
        Value::Integer(integer) => Some(*integer),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
