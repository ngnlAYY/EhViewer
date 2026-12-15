//! Colors derived from a source color and the scheme around it.

use crate::hct::Hct;

/// The lightness above which a badge color reads as light.
const LIGHT_TONE: f64 = 70.0;

/// `source` moved toward `container`: the hue of `source` with the chroma and
/// tone of `container`, both `0xAARRGGBB`.
#[must_use]
pub fn harmonize(container: u32, source: u32) -> u32 {
    let from = Hct::from_argb(source);
    let to = Hct::from_argb(container);
    Hct::solve(from.hue(), to.chroma(), to.tone())
}

/// Whether text on a badge of `color` takes the surface color rather than
/// the content color: in a dark scheme on a light badge, and in a light scheme
/// on a dark one.
#[must_use]
pub fn text_takes_surface(dark_scheme: bool, color: u32) -> bool {
    dark_scheme == (Hct::from_argb(color).tone() > LIGHT_TONE)
}

#[cfg(test)]
mod tests;
