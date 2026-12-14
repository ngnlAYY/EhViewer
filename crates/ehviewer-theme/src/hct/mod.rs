//! HCT: hue and chroma of CAM16 with L* as tone, in double precision.
//!
//! Colors are packed `0xAARRGGBB` values; only the red, green and blue bytes
//! are read. Every formula keeps the operation order of the reference
//! implementation. The transcendental functions come from the platform's
//! `libm`, which differs from the reference's in the last bits: a hue or chroma
//! is within a few units in the last place of the reference's, and a solved
//! color is the reference's in every recorded case.
//! `test_data/materialkolor-cases.tsv` is replayed against both.

mod cam16;
mod conditions;
mod convert;
mod float;
mod planes;
mod solver;

pub(crate) use convert::{lstar_from_y, y_from_lstar};
pub(crate) use float::{max, round, sanitize_degrees};

/// A color as hue, chroma and tone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hct {
    argb: u32,
    hue: f64,
    chroma: f64,
    tone: f64,
}

impl Hct {
    /// The HCT of an sRGB color: its CAM16 hue (degrees, 0.0..360.0) and
    /// chroma, and its L* as tone (0.0..=100.0).
    #[must_use]
    pub fn from_argb(argb: u32) -> Self {
        let (hue, chroma) = cam16::hue_and_chroma(argb);
        Self {
            argb,
            hue,
            chroma,
            tone: convert::lstar_from_argb(argb),
        }
    }

    /// The opaque sRGB color closest to `hue` (degrees), `chroma` and `tone`:
    /// the exact color when it is in gamut, else the one of the same hue and
    /// tone with the highest chroma. A chroma or tone near 0, or a tone near
    /// 100, gives the gray of that tone.
    #[must_use]
    pub fn solve(hue: f64, chroma: f64, tone: f64) -> u32 {
        solver::solve_to_argb(hue, chroma, tone)
    }

    /// The color this value was made from.
    #[must_use]
    pub const fn argb(self) -> u32 {
        self.argb
    }

    /// The CAM16 hue in degrees, 0.0..360.0.
    #[must_use]
    pub const fn hue(self) -> f64 {
        self.hue
    }

    /// The CAM16 chroma.
    #[must_use]
    pub const fn chroma(self) -> f64 {
        self.chroma
    }

    /// The L* of the color, 0.0..=100.0.
    #[must_use]
    pub const fn tone(self) -> f64 {
        self.tone
    }
}

/// The colors of one hue and chroma at every tone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TonalPalette {
    hue: f64,
    chroma: f64,
}

impl TonalPalette {
    /// The palette of `hue` (degrees) and `chroma`.
    #[must_use]
    pub const fn new(hue: f64, chroma: f64) -> Self {
        Self { hue, chroma }
    }

    /// The palette of the hue and chroma of an sRGB color.
    #[must_use]
    pub fn from_argb(argb: u32) -> Self {
        let hct = Hct::from_argb(argb);
        Self::new(hct.hue, hct.chroma)
    }

    /// The color at `tone`, see [`Hct::solve`].
    #[must_use]
    pub fn argb(self, tone: f64) -> u32 {
        Hct::solve(self.hue, self.chroma, tone)
    }
}

#[cfg(test)]
mod tests;
