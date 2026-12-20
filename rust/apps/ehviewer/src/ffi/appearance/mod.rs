//! The values the Compose theme, the category badges and the list rows take
//! from the settings.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ehviewer_domain::gallery_rules::{
    CATEGORY_ARTIST_CG, CATEGORY_ASIAN_PORN, CATEGORY_COSPLAY, CATEGORY_DOUJINSHI,
    CATEGORY_GAME_CG, CATEGORY_IMAGE_SET, CATEGORY_MANGA, CATEGORY_MISC, CATEGORY_NON_H,
    CATEGORY_PRIVATE, CATEGORY_UNKNOWN, CATEGORY_WESTERN, category_color,
};
use ehviewer_domain::settings::catalog;
use ehviewer_preferences::preferences::{Preferences, Value};
use ehviewer_preferences::shared::SharedPreferences;

/// The dark mode setting.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum DarkMode {
    /// The theme follows the system.
    FollowSystem,
    /// The light theme.
    Light,
    /// The dark theme.
    Dark,
}

/// The settings the theme reads.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Record)]
pub struct ThemeSnapshot {
    /// Whether the theme is light, dark or the system's.
    pub dark_mode: DarkMode,
    /// Whether the dark scheme uses black surfaces.
    pub black_dark_theme: bool,
    /// Whether the category colors take the hue of the theme's primary
    /// container.
    pub harmonize_category_color: bool,
    /// Whether the rows of the lists animate when they appear, move or leave.
    pub animate_items: bool,
}

impl Default for ThemeSnapshot {
    fn default() -> Self {
        Self {
            dark_mode: DarkMode::FollowSystem,
            black_dark_theme: false,
            harmonize_category_color: true,
            animate_items: true,
        }
    }
}

/// The badge of one gallery category.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct CategoryColor {
    /// The category's bit.
    pub category: i32,
    /// The category's upper-case label.
    pub label: String,
    /// The badge color, `0xAARRGGBB`.
    pub argb: u32,
}

const fn category_upper(category: i32) -> &'static str {
    match category {
        CATEGORY_MISC => "MISC",
        CATEGORY_DOUJINSHI => "DOUJINSHI",
        CATEGORY_MANGA => "MANGA",
        CATEGORY_ARTIST_CG => "ARTISTCG",
        CATEGORY_GAME_CG => "GAMECG",
        CATEGORY_IMAGE_SET => "IMAGESET",
        CATEGORY_COSPLAY => "COSPLAY",
        CATEGORY_ASIAN_PORN => "ASIANPORN",
        CATEGORY_NON_H => "NON-H",
        CATEGORY_WESTERN => "WESTERN",
        CATEGORY_PRIVATE => "PRIVATE",
        _ => "UNKNOWN",
    }
}

impl CategoryColor {
    /// The badge of `category`.
    pub(super) fn of(category: i32) -> Self {
        Self {
            category,
            label: category_upper(category).to_owned(),
            argb: category_color(category),
        }
    }
}

/// The badge of every selectable category, then the unknown category's.
#[uniffi::export]
#[must_use]
pub fn category_colors() -> Vec<CategoryColor> {
    (0..10)
        .map(|bit| 1 << bit)
        .chain([CATEGORY_UNKNOWN])
        .map(CategoryColor::of)
        .collect()
}

/// The receiver of change notifications; it is called on an arbitrary thread
/// without any lock held.
#[uniffi::export(callback_interface)]
pub trait AppearanceListener: Send + Sync {
    /// The theme settings changed: the UI reads a new snapshot.
    fn changed(&self);
}

/// The settings that style the UI.
#[derive(uniffi::Object)]
pub struct Appearance {
    settings: Box<dyn Fn() -> Option<SharedPreferences> + Send + Sync>,
    listener: Box<dyn AppearanceListener>,
    last: Mutex<ThemeSnapshot>,
}

impl Appearance {
    /// An appearance reading the settings file `settings` returns; none yet
    /// reads the defaults.
    pub(super) fn with_settings(
        settings: impl Fn() -> Option<SharedPreferences> + Send + Sync + 'static,
        listener: Box<dyn AppearanceListener>,
    ) -> Arc<Self> {
        let appearance = Self {
            settings: Box::new(settings),
            listener,
            last: Mutex::new(ThemeSnapshot::default()),
        };
        *appearance.last() = appearance.read();
        Arc::new(appearance)
    }

    fn last(&self) -> MutexGuard<'_, ThemeSnapshot> {
        self.last.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The stored values; a missing file, an unreadable one or a value of
    /// another type reads as the setting's default.
    fn read(&self) -> ThemeSnapshot {
        let Some(file) = (self.settings)() else {
            return ThemeSnapshot::default();
        };
        file.with(Self::snapshot_of).unwrap_or_default()
    }

    /// The appearance `preferences` hold.
    fn snapshot_of(preferences: &Preferences) -> ThemeSnapshot {
        let flag = |setting: catalog::Setting, default: bool| match preferences.get(setting.key) {
            Some(Value::Boolean(value)) => *value,
            _ => default,
        };
        let dark_mode = match preferences.get(catalog::THEME.key) {
            Some(Value::Integer(1)) => DarkMode::Light,
            Some(Value::Integer(2)) => DarkMode::Dark,
            _ => DarkMode::FollowSystem,
        };
        ThemeSnapshot {
            dark_mode,
            black_dark_theme: flag(catalog::BLACK_DARK_THEME, false),
            harmonize_category_color: flag(catalog::HARMONIZE_CATEGORY_COLOR, true),
            animate_items: flag(catalog::ANIMATE_ITEMS, true),
        }
    }
}

#[uniffi::export]
impl Appearance {
    /// The appearance of the running process: it reads the settings file of
    /// the services once they run and the defaults before.
    #[uniffi::constructor]
    #[must_use]
    pub fn open(listener: Box<dyn AppearanceListener>) -> Arc<Self> {
        Self::with_settings(
            || match crate::services::process().started() {
                Some(Ok(services)) => Some(services.settings.clone()),
                _ => None,
            },
            listener,
        )
    }

    /// The settings as they were when last read.
    #[must_use]
    pub fn snapshot(&self) -> ThemeSnapshot {
        *self.last()
    }

    /// Reads the settings again and tells the listener when they differ.
    pub fn reload(&self) {
        let next = self.read();
        let changed = std::mem::replace(&mut *self.last(), next) != next;
        if changed {
            self.listener.changed();
        }
    }
}

#[cfg(test)]
mod tests;
