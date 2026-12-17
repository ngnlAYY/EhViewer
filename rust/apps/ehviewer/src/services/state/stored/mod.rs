//! Typed reads of stored settings; an absent key reads as its default.

use ehviewer_preferences::preferences::{Preferences, Value};

use crate::services::Error;

/// The integer stored under `key`.
///
/// # Errors
/// [`Error::Setting`] when the key holds a value of another type.
pub(in crate::services) fn integer(
    preferences: &Preferences,
    key: &'static str,
    default: i32,
) -> Result<i32, Error> {
    match preferences.get(key) {
        None => Ok(default),
        Some(Value::Integer(value)) => Ok(*value),
        Some(_) => Err(Error::Setting(key)),
    }
}

/// The non-negative integer stored under `key`.
///
/// # Errors
/// [`Error::Setting`] when the key holds a value of another type or a
/// negative one.
pub(in crate::services) fn unsigned(
    preferences: &Preferences,
    key: &'static str,
    default: i32,
) -> Result<u32, Error> {
    u32::try_from(integer(preferences, key, default)?).map_err(|_| Error::Setting(key))
}

/// The boolean stored under `key`.
///
/// # Errors
/// [`Error::Setting`] when the key holds a value of another type.
pub(in crate::services) fn boolean(
    preferences: &Preferences,
    key: &'static str,
    default: bool,
) -> Result<bool, Error> {
    match preferences.get(key) {
        None => Ok(default),
        Some(Value::Boolean(value)) => Ok(*value),
        Some(_) => Err(Error::Setting(key)),
    }
}

/// The text stored under `key`, or `None` while the key is absent.
///
/// # Errors
/// [`Error::Setting`] when the key holds a value of another type.
pub(in crate::services) fn optional_text(
    preferences: &Preferences,
    key: &'static str,
) -> Result<Option<String>, Error> {
    match preferences.get(key) {
        None => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        Some(_) => Err(Error::Setting(key)),
    }
}

#[cfg(test)]
mod tests;
