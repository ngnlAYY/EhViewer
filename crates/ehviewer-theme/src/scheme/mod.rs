//! The color scheme generated from three wallpaper colors: a tonal spot scheme
//! whose primary, secondary and tertiary palettes are the wallpaper colors'
//! own hue and chroma where the wallpaper has them.
//!
//! Every role has a tone in each of the light and dark schemes; roles that must
//! contrast with a background or keep a distance from a partner role move to
//! the tone that does, at the standard contrast level.

mod contrast;
mod roles;
mod tone;

use crate::color::{Color, Role, WallpaperColors};
use crate::hct::{Hct, TonalPalette, sanitize_degrees};
use roles::Palette;

/// The six tonal palettes and the brightness of a scheme.
struct Scheme {
    dark: bool,
    primary: TonalPalette,
    secondary: TonalPalette,
    tertiary: TonalPalette,
    neutral: TonalPalette,
    neutral_variant: TonalPalette,
    error: TonalPalette,
}

impl Scheme {
    /// The scheme of the wallpaper colors; the hue of the primary color is the
    /// source of every palette the wallpaper does not provide.
    fn new(colors: WallpaperColors, dark: bool) -> Self {
        let source = Hct::from_argb(colors.primary.argb());
        let hue = source.hue();
        let from_wallpaper = |color: Color| TonalPalette::from_argb(color.argb());
        Self {
            dark,
            primary: TonalPalette::new(hue, source.chroma()),
            secondary: colors
                .secondary
                .map_or(TonalPalette::new(hue, 16.0), from_wallpaper),
            tertiary: colors.tertiary.map_or(
                TonalPalette::new(sanitize_degrees(hue + 60.0), 24.0),
                from_wallpaper,
            ),
            neutral: TonalPalette::new(hue, 6.0),
            neutral_variant: TonalPalette::new(hue, 8.0),
            error: TonalPalette::new(25.0, 84.0),
        }
    }

    fn palette(&self, palette: Palette) -> TonalPalette {
        match palette {
            Palette::Primary => self.primary,
            Palette::Secondary => self.secondary,
            Palette::Tertiary => self.tertiary,
            Palette::Neutral => self.neutral,
            Palette::NeutralVariant => self.neutral_variant,
            Palette::Error => self.error,
        }
    }

    /// The opaque color of `role`.
    fn argb(&self, role: Role) -> u32 {
        self.palette(roles::spec(role).palette)
            .argb(self.tone(role))
    }
}

/// The colors of the scheme for `colors`, in [`Role::ALL`] order.
pub(crate) fn generate(colors: WallpaperColors, dark: bool) -> [u32; Role::ALL.len()] {
    let scheme = Scheme::new(colors, dark);
    Role::ALL.map(|role| scheme.argb(role))
}

#[cfg(test)]
mod tests;
