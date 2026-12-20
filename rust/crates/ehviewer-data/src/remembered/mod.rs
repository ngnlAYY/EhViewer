//! The state screens keep across launches, in the `Remembered` preferences
//! file.
//!
//! Each value is stored as a byte array under its name, encoded as CBOR: the
//! search category as an integer and the advanced search options as a map of
//! their fields.

use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;
use serde::{Deserialize, Serialize};

use crate::error::Error;

const SEARCH_CATEGORY: &str = "SearchCategory";
const ADVANCED_SEARCH_OPTION: &str = "AdvancedSearchOption";

/// The advanced search options that outlive the process: the search-in flags
/// are not among them.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AdvancedSearch {
    /// The minimum rating, 0 for none.
    pub min_rating: i32,
    /// The minimum page count, 0 for none.
    pub from_page: i32,
    /// The maximum page count, 0 for none.
    pub to_page: i32,
}

/// The `Remembered` file, shared with every other reader and writer of it.
pub struct Remembered {
    file: SharedPreferences,
}

impl Remembered {
    /// The state stored in `file`.
    #[must_use]
    pub fn new(file: impl Into<SharedPreferences>) -> Self {
        Self { file: file.into() }
    }

    /// The category mask a search starts with, when one is stored.
    ///
    /// # Errors
    /// The errors of reading the file and of a stored value that is not an
    /// integer.
    pub fn search_category(&self) -> Result<Option<i32>, Error> {
        self.decode(SEARCH_CATEGORY)
    }

    /// Stores the category mask a search starts with.
    ///
    /// # Errors
    /// The errors of reading and writing the file.
    pub fn set_search_category(&self, category: i32) -> Result<(), Error> {
        self.encode(SEARCH_CATEGORY, &category)
    }

    /// The advanced search options, when they are stored.
    ///
    /// # Errors
    /// The errors of reading the file and of a stored value that is not the
    /// options.
    pub fn advanced_search(&self) -> Result<Option<AdvancedSearch>, Error> {
        self.decode(ADVANCED_SEARCH_OPTION)
    }

    /// Stores the advanced search options.
    ///
    /// # Errors
    /// The errors of reading and writing the file.
    pub fn set_advanced_search(&self, options: AdvancedSearch) -> Result<(), Error> {
        self.encode(ADVANCED_SEARCH_OPTION, &options)
    }

    fn decode<T: for<'a> Deserialize<'a>>(&self, key: &str) -> Result<Option<T>, Error> {
        self.file.with(|preferences| match preferences.get(key) {
            None => Ok(None),
            Some(Value::Bytes(bytes)) => {
                let mut slice = bytes.as_slice();
                ciborium::from_reader(&mut slice)
                    .ok()
                    .filter(|_| slice.is_empty())
                    .map(Some)
                    .ok_or_else(|| Error::SettingType(key.to_owned()))
            }
            Some(_) => Err(Error::SettingType(key.to_owned())),
        })?
    }

    fn encode<T: Serialize>(&self, key: &str, value: &T) -> Result<(), Error> {
        let mut bytes = Vec::new();
        ciborium::into_writer(value, &mut bytes)
            .expect("integers and structs of integers serialize");
        self.file
            .change(|preferences| preferences.set(key.to_owned(), Value::Bytes(bytes)))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
