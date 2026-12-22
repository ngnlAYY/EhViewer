//! Typed access to the settings the data services read and write.
//!
//! Settings live in the preferences file under fixed keys; an absent key reads
//! as the setting's default and a key holding another value type is
//! [`Error::SettingType`]. [`TypedRead`] reads several settings under one lock.

use ehviewer_domain::settings::catalog::{self, Setting};
use ehviewer_net::gallery::GallerySite;
use ehviewer_preferences::preferences::{Preferences, Value};
use ehviewer_preferences::shared::SharedPreferences;

use crate::error::Error;

mod read;
pub use read::{TypedRead, WrongType};

/// The number of favorite categories the site has.
pub const FAVORITE_CATEGORIES: usize = catalog::FAVORITE_SLOTS;

const GALLERY_SITE: &str = catalog::GALLERY_SITE.key;
const LAST_DAWN_DAYS: &str = catalog::LAST_DAWN_DAYS.key;
const FAVORITE_CLOUD_COUNT: &str = catalog::FAVORITE_CLOUD_COUNT.key;
const SITE_EX: i32 = 1;
const SITE_PUBLIC: i32 = 0;

/// The settings file, shared with every other reader and writer of it.
#[derive(Clone)]
pub struct Settings {
    file: SharedPreferences,
}

impl Settings {
    /// Settings stored in `file`; a handle cloned from the same
    /// [`SharedPreferences`] sees every write at once.
    #[must_use]
    pub fn new(file: impl Into<SharedPreferences>) -> Self {
        Self { file: file.into() }
    }

    /// The gallery site requests go to: `exhentai.org` when the stored site
    /// is 1, `e-hentai.org` otherwise (default 0).
    ///
    /// # Errors
    /// The errors of reading the file and of a value of another type.
    pub fn gallery_site(&self) -> Result<GallerySite, Error> {
        Ok(if self.number(catalog::GALLERY_SITE)? == SITE_EX {
            GallerySite::ExHentai
        } else {
            GallerySite::Public
        })
    }

    /// [`Self::gallery_site`], with `e-hentai.org` when the setting cannot be
    /// read.
    #[must_use]
    pub fn gallery_site_or_default(&self) -> GallerySite {
        self.gallery_site().unwrap_or(GallerySite::Public)
    }

    /// Stores the gallery site requests go to.
    ///
    /// # Errors
    /// The errors of reading and writing the file.
    pub fn set_gallery_site(&self, site: GallerySite) -> Result<(), Error> {
        let stored = match site {
            GallerySite::ExHentai => SITE_EX,
            GallerySite::Public => SITE_PUBLIC,
        };
        self.change(|preferences| preferences.set(GALLERY_SITE.to_owned(), Value::Integer(stored)))
    }

    /// Whether lists show page counts (default `true`).
    ///
    /// # Errors
    /// As [`Self::gallery_site`].
    pub fn show_gallery_pages(&self) -> Result<bool, Error> {
        self.flag(catalog::SHOW_GALLERY_PAGES)
    }

    /// The score at or below which comments are hidden (default -100).
    ///
    /// # Errors
    /// As [`Self::gallery_site`].
    pub fn comment_threshold(&self) -> Result<i32, Error> {
        self.number(catalog::COMMENT_THRESHOLD)
    }

    /// Whether the Hentai@Home monster event is not announced (default
    /// `false`).
    ///
    /// # Errors
    /// As [`Self::gallery_site`].
    pub fn hide_hv_events(&self) -> Result<bool, Error> {
        self.flag(catalog::HIDE_HV_EVENTS)
    }

    /// Whether the account is signed in; `session_signed_in`, the state of
    /// the session, answers while the setting is absent.
    ///
    /// # Errors
    /// As [`Self::gallery_site`].
    pub fn has_signed_in(&self, session_signed_in: bool) -> Result<bool, Error> {
        Ok(self.stored_signed_in()?.unwrap_or(session_signed_in))
    }

    /// The signed-in setting, or `None` while it is absent and the state of
    /// the session answers.
    ///
    /// # Errors
    /// As [`Self::gallery_site`].
    pub fn stored_signed_in(&self) -> Result<Option<bool>, Error> {
        self.read(|preferences| preferences.stored_flag(catalog::HAS_SIGNED_IN))
    }

    /// The UTC day (days since the epoch) of the last event pane shown
    /// (default 0).
    ///
    /// # Errors
    /// As [`Self::gallery_site`].
    pub fn last_dawn_days(&self) -> Result<i32, Error> {
        self.number(catalog::LAST_DAWN_DAYS)
    }

    /// Stores the UTC day of the last event pane shown.
    ///
    /// # Errors
    /// The errors of reading and writing the file.
    pub fn set_last_dawn_days(&self, days: i32) -> Result<(), Error> {
        self.change(|preferences| preferences.set(LAST_DAWN_DAYS.to_owned(), Value::Integer(days)))
    }

    /// The name of favorite category `slot` (`Favorites 0` through
    /// `Favorites 9` until the site's names are stored).
    ///
    /// # Errors
    /// As [`Self::gallery_site`].
    pub fn favorite_category(&self, slot: i32) -> Result<String, Error> {
        self.file
            .with(|preferences| category_name(preferences, slot))?
    }

    /// The names of the ten favorite categories.
    ///
    /// # Errors
    /// As [`Self::gallery_site`].
    pub fn favorite_categories(&self) -> Result<Vec<String>, Error> {
        self.file.with(|preferences| {
            (0..FAVORITE_CATEGORIES)
                .map(|slot| category_name(preferences, i32::try_from(slot).unwrap_or_default()))
                .collect()
        })?
    }

    /// The number of galleries of each favorite category (default 0).
    ///
    /// # Errors
    /// As [`Self::gallery_site`].
    pub fn favorite_counts(&self) -> Result<Vec<i32>, Error> {
        self.file.with(|preferences| {
            (0..FAVORITE_CATEGORIES)
                .map(|slot| category_count(preferences, slot))
                .collect()
        })?
    }

    /// The number of galleries in all cloud favorites (default 0).
    ///
    /// # Errors
    /// As [`Self::gallery_site`].
    pub fn favorite_cloud_count(&self) -> Result<i32, Error> {
        self.number(catalog::FAVORITE_CLOUD_COUNT)
    }

    /// Stores the names of the ten favorite categories of the site's settings
    /// page.
    ///
    /// # Errors
    /// [`Error::FavoriteCategories`] unless there are ten names, and the
    /// errors of reading and writing the file.
    pub fn remember_category_names(&self, names: &[String]) -> Result<(), Error> {
        if names.len() != FAVORITE_CATEGORIES {
            return Err(Error::FavoriteCategories);
        }
        self.change(|preferences| set_names(preferences, names))
    }

    /// Stores the category names and counts of a favorites page, and the sum
    /// of the counts.
    ///
    /// # Errors
    /// [`Error::FavoriteCategories`] unless there are ten names and ten
    /// counts, and the errors of reading and writing the file.
    pub fn remember_favorites(&self, names: &[String], counts: &[i32]) -> Result<(), Error> {
        if names.len() != FAVORITE_CATEGORIES || counts.len() != FAVORITE_CATEGORIES {
            return Err(Error::FavoriteCategories);
        }
        self.change(|preferences| {
            set_names(preferences, names);
            for (slot, count) in counts.iter().enumerate() {
                preferences.set(catalog::favorite_count_key(slot), Value::Integer(*count));
            }
            let total = counts
                .iter()
                .fold(0_i32, |sum, count| sum.wrapping_add(*count));
            preferences.set(FAVORITE_CLOUD_COUNT.to_owned(), Value::Integer(total));
        })
    }

    fn read<T>(&self, pick: impl FnOnce(&Preferences) -> Result<T, WrongType>) -> Result<T, Error> {
        Ok(self.file.with(pick)??)
    }

    fn flag(&self, setting: Setting) -> Result<bool, Error> {
        self.read(|preferences| preferences.try_flag(setting))
    }

    fn number(&self, setting: Setting) -> Result<i32, Error> {
        self.read(|preferences| preferences.try_number(setting))
    }

    /// Reads the file, applies `edit` and writes the result when it differs.
    fn change(&self, edit: impl FnOnce(&mut Preferences)) -> Result<(), Error> {
        self.file.change(edit)?;
        Ok(())
    }
}

/// The name stored for favorite category `slot`, or `Favorites <slot>`.
fn category_name(preferences: &Preferences, slot: i32) -> Result<String, Error> {
    let key = catalog::favorite_title_key(slot);
    match preferences.get(&key) {
        None => Ok(catalog::favorite_title_default(slot)),
        Some(Value::String(name)) => Ok(name.clone()),
        Some(_) => Err(Error::SettingType(key)),
    }
}

/// The count stored for favorite category `slot`, or 0.
fn category_count(preferences: &Preferences, slot: usize) -> Result<i32, Error> {
    let key = catalog::favorite_count_key(slot);
    match preferences.get(&key) {
        None => Ok(0),
        Some(Value::Integer(count)) => Ok(*count),
        Some(_) => Err(Error::SettingType(key)),
    }
}

/// Sets `fav_cat_0` through `fav_cat_9`.
fn set_names(preferences: &mut Preferences, names: &[String]) {
    for (slot, name) in (0..).zip(names) {
        preferences.set(
            catalog::favorite_title_key(slot),
            Value::String(name.clone()),
        );
    }
}

#[cfg(test)]
mod tests;
