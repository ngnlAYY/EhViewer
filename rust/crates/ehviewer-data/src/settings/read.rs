//! Typed reads of catalog settings from loaded preferences, so one lock of the
//! settings file answers any number of them and each default is the catalog's.
//!
//! The strict reads refuse a key that holds a value of another type; the
//! lenient ones read it as the default, like an absent key. A setting whose
//! catalog default is of another kind, derived or unset has no default here:
//! it reads as `false`, `0` or `None`.

use ehviewer_domain::settings::catalog::{Default as Fallback, Setting};
use ehviewer_preferences::preferences::{Preferences, Value};

/// A setting that holds a value of another type than the one it is read as;
/// names its key.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WrongType(pub &'static str);

/// Reads of catalog settings.
pub trait TypedRead {
    /// The stored flag, or `None` while the key is absent.
    ///
    /// # Errors
    /// [`WrongType`] when the key holds a value of another type.
    fn stored_flag(&self, setting: Setting) -> Result<Option<bool>, WrongType>;

    /// The stored number, or `None` while the key is absent.
    ///
    /// # Errors
    /// As [`Self::stored_flag`].
    fn stored_number(&self, setting: Setting) -> Result<Option<i32>, WrongType>;

    /// The stored text, or `None` while the key is absent.
    ///
    /// # Errors
    /// As [`Self::stored_flag`].
    fn stored_text(&self, setting: Setting) -> Result<Option<&str>, WrongType>;

    /// The flag; an absent key reads as the default.
    ///
    /// # Errors
    /// As [`Self::stored_flag`].
    fn try_flag(&self, setting: Setting) -> Result<bool, WrongType> {
        Ok(self
            .stored_flag(setting)?
            .unwrap_or_else(|| default_flag(setting)))
    }

    /// The number; an absent key reads as the default.
    ///
    /// # Errors
    /// As [`Self::stored_flag`].
    fn try_number(&self, setting: Setting) -> Result<i32, WrongType> {
        Ok(self
            .stored_number(setting)?
            .unwrap_or_else(|| default_number(setting)))
    }

    /// The flag; the default while the key is absent or unusable.
    #[must_use]
    fn flag(&self, setting: Setting) -> bool {
        self.try_flag(setting)
            .unwrap_or_else(|_| default_flag(setting))
    }

    /// The number; the default while the key is absent or unusable.
    #[must_use]
    fn number(&self, setting: Setting) -> i32 {
        self.try_number(setting)
            .unwrap_or_else(|_| default_number(setting))
    }

    /// The text; the default, if the setting has one, while the key is absent
    /// or unusable.
    #[must_use]
    fn text(&self, setting: Setting) -> Option<&str> {
        let default = match setting.default {
            Fallback::Text(text) => Some(text),
            _ => None,
        };
        self.stored_text(setting).ok().flatten().or(default)
    }
}

impl TypedRead for Preferences {
    fn stored_flag(&self, setting: Setting) -> Result<Option<bool>, WrongType> {
        match self.get(setting.key) {
            None => Ok(None),
            Some(Value::Boolean(value)) => Ok(Some(*value)),
            Some(_) => Err(WrongType(setting.key)),
        }
    }

    fn stored_number(&self, setting: Setting) -> Result<Option<i32>, WrongType> {
        match self.get(setting.key) {
            None => Ok(None),
            Some(Value::Integer(value)) => Ok(Some(*value)),
            Some(_) => Err(WrongType(setting.key)),
        }
    }

    fn stored_text(&self, setting: Setting) -> Result<Option<&str>, WrongType> {
        match self.get(setting.key) {
            None => Ok(None),
            Some(Value::String(value)) => Ok(Some(value)),
            Some(_) => Err(WrongType(setting.key)),
        }
    }
}

fn default_flag(setting: Setting) -> bool {
    matches!(setting.default, Fallback::Boolean(true))
}

fn default_number(setting: Setting) -> i32 {
    match setting.default {
        Fallback::Integer(value) => value,
        _ => 0,
    }
}
