//! The tonal palette of the API 31 to 33 dynamic schemes.

use super::data::{PALETTE, PaletteKey};
use super::{Color, SystemColors};
use crate::cam::set_luminance;

/// One color per [`PaletteKey`], indexed by the key: the system color it reads,
/// moved to its L* through CAM16 when the palette sets one.
pub(super) fn tonal_palette(system: &SystemColors) -> [Color; PaletteKey::ALL.len()] {
    PaletteKey::ALL.map(|key| {
        let (system_color, lstar) = PALETTE[key as usize];
        let color = system[system_color];
        lstar.map_or(color, |lstar| {
            Color::from_argb(set_luminance(color.argb(), lstar))
        })
    })
}
