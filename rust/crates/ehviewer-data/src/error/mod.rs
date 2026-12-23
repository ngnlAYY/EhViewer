//! The error of the data services.

use std::fmt;

use crate::settings::WrongType;

/// Why a data operation produced no result.
///
/// Texts never carry stored or remote values; a setting is named by its key.
#[derive(Debug)]
pub enum Error {
    /// The site engine failed.
    Engine(ehviewer_engine::Error),
    /// The database failed.
    Storage(ehviewer_storage::query::Error),
    /// The preferences file could not be read or written.
    Preferences(ehviewer_preferences::store::Error),
    /// A stored setting holds a value of another type than the setting's.
    SettingType(String),
    /// A page of the site gives other than ten favorite categories or counts.
    FavoriteCategories,
    /// The arguments violate a rule of the operation, such as a favorite slot
    /// outside `-2`, `-1` and `0..=9`.
    InvalidInput,
    /// A comment filter is not a valid regular expression.
    Pattern,
    /// The account has no identity cookies where the session change needs them.
    NeedLogin,
    /// A task did not finish: the runtime ended first, or a blocking task
    /// panicked.
    Interrupted,
}

impl From<ehviewer_engine::Error> for Error {
    fn from(error: ehviewer_engine::Error) -> Self {
        Self::Engine(error)
    }
}

impl From<ehviewer_storage::query::Error> for Error {
    fn from(error: ehviewer_storage::query::Error) -> Self {
        Self::Storage(error)
    }
}

impl From<WrongType> for Error {
    fn from(error: WrongType) -> Self {
        Self::SettingType(error.0.to_owned())
    }
}

impl From<ehviewer_preferences::store::Error> for Error {
    fn from(error: ehviewer_preferences::store::Error) -> Self {
        Self::Preferences(error)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Engine(error) => error.fmt(f),
            Self::Storage(error) => error.fmt(f),
            Self::Preferences(error) => error.fmt(f),
            Self::SettingType(key) => write!(f, "setting {key} holds a value of another type"),
            Self::FavoriteCategories => {
                f.write_str("a page of the site does not give ten favorite categories or counts")
            }
            Self::InvalidInput => f.write_str("invalid input"),
            Self::Pattern => f.write_str("a comment filter is not a valid regular expression"),
            Self::NeedLogin => f.write_str("sign-in required"),
            Self::Interrupted => f.write_str("a task did not finish"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Engine(error) => Some(error),
            Self::Storage(error) => Some(error),
            Self::Preferences(error) => Some(error),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
