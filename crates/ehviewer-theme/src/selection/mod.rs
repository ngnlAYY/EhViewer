//! Which source supplies the application's colors.
//!
//! The source depends on the Android API level, the dark mode and whether the
//! wallpaper provides colors: system dynamic colors from API 31, wallpaper
//! colors from API 27, the baseline dark scheme or the expressive light scheme
//! otherwise. AMOLED black replaces the dark surfaces of the dynamic and
//! baseline dark schemes; the light schemes never use it.

use crate::color::{Color, ColorScheme, SystemColors};

/// The first API level with system dynamic colors.
const SYSTEM_DYNAMIC_API: u32 = 31;

/// The first API level whose wallpaper colors are used.
const WALLPAPER_COLORS_API: u32 = 27;

/// The colors the wallpaper provides.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WallpaperColors {
    /// The primary color.
    pub primary: Color,
    /// The secondary color, when the wallpaper has one.
    pub secondary: Option<Color>,
    /// The tertiary color, when the wallpaper has one.
    pub tertiary: Option<Color>,
}

/// Where the application's colors come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThemeSource {
    /// The system's dynamic colors (API 31 and later) of `api_level`.
    SystemDynamic {
        /// The device's API level.
        api_level: u32,
        /// Whether the dark scheme is wanted.
        dark: bool,
    },
    /// A scheme generated from the wallpaper colors (API 27 to 30).
    Wallpaper {
        /// The wallpaper colors to generate it from.
        colors: WallpaperColors,
        /// Whether the dark scheme is wanted.
        dark: bool,
    },
    /// The baseline dark scheme.
    BaselineDark,
    /// The expressive light scheme.
    ExpressiveLight,
}

/// What a source resolves to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThemeColors {
    /// The final color scheme.
    Scheme(ColorScheme),
    /// The inputs of a wallpaper scheme: this crate has no generator for it, so
    /// the caller derives the scheme from them.
    Wallpaper(WallpaperScheme),
}

/// The inputs of a scheme generated from the wallpaper colors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WallpaperScheme {
    /// The wallpaper colors.
    pub colors: WallpaperColors,
    /// Whether the dark scheme is wanted.
    pub dark: bool,
    /// Whether AMOLED black replaces the dark surfaces.
    pub amoled: bool,
}

impl ThemeSource {
    /// The source for a device: system dynamic colors from API 31, else the
    /// wallpaper colors when the device is at API 27 or later and has them, else
    /// the baseline dark or expressive light scheme.
    #[must_use]
    pub fn select(api_level: u32, dark: bool, wallpaper: Option<WallpaperColors>) -> Self {
        if api_level >= SYSTEM_DYNAMIC_API {
            return Self::SystemDynamic { api_level, dark };
        }
        match wallpaper {
            Some(colors) if api_level >= WALLPAPER_COLORS_API => Self::Wallpaper { colors, dark },
            _ if dark => Self::BaselineDark,
            _ => Self::ExpressiveLight,
        }
    }

    /// The colors of this source. `system` reads the system colors and runs only
    /// for [`SystemDynamic`](Self::SystemDynamic); `amoled` is the AMOLED black
    /// setting.
    #[must_use]
    pub fn resolve(self, amoled: bool, system: &mut dyn FnMut() -> SystemColors) -> ThemeColors {
        match self {
            Self::SystemDynamic { api_level, dark } => ThemeColors::Scheme(
                ColorScheme::dynamic(api_level, dark, &system()).amoled(dark && amoled),
            ),
            Self::Wallpaper { colors, dark } => ThemeColors::Wallpaper(WallpaperScheme {
                colors,
                dark,
                amoled,
            }),
            Self::BaselineDark => ThemeColors::Scheme(ColorScheme::dark().amoled(amoled)),
            Self::ExpressiveLight => ThemeColors::Scheme(ColorScheme::expressive_light()),
        }
    }
}

#[cfg(test)]
mod tests;
