//! The CAM16 color appearance model, extended with L* as its lightness axis.
//!
//! Colors are packed `0xAARRGGBB` values. Every formula keeps the single or
//! double precision and the operation order it is specified with, so results
//! are bit-identical to the reference implementation.

mod convert;
mod float;
mod frame;
mod planes;
mod solver;

use std::f32::consts::PI;

pub use convert::argb_from_lstar;
use convert::xyz_from_argb;
use float::{atan2, cos, ln, pow, sign, sin, sqrt};
use frame::{Frame, cone_responses};

/// A color in CAM16 as seen under the standard sRGB viewing conditions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cam {
    /// Hue in degrees, 0.0..360.0.
    pub hue: f32,
    /// Chroma.
    pub chroma: f32,
    /// Lightness.
    pub j: f32,
    /// Colorfulness.
    pub m: f32,
    /// Saturation.
    pub s: f32,
    /// Lightness in CAM16-UCS.
    pub jstar: f32,
    /// The a* coordinate in CAM16-UCS.
    pub astar: f32,
    /// The b* coordinate in CAM16-UCS.
    pub bstar: f32,
}

impl Cam {
    /// The appearance of an sRGB color; the alpha byte is ignored.
    #[must_use]
    #[allow(
        clippy::many_single_char_names,
        reason = "the formulas keep the single-letter names of the CAM16 definition"
    )]
    pub fn from_argb(argb: u32) -> Self {
        let frame = Frame::standard();
        let cone = cone_responses(xyz_from_argb(argb));
        let [r_d, g_d, b_d]: [f32; 3] = std::array::from_fn(|axis| frame.rgb_d[axis] * cone[axis]);
        let [r_a, g_a, b_a] = [r_d, g_d, b_d].map(|discounted: f32| {
            let adapted = pow(frame.fl * discounted.abs() / 100.0, 0.42);
            (sign(discounted) * 400.0 * adapted) / (adapted + 27.13)
        });
        let a = (11.0 * r_a + -12.0 * g_a + b_a) / 11.0;
        let b = (r_a + g_a - 2.0 * b_a) / 9.0;
        let u = (20.0 * r_a + 20.0 * g_a + 21.0 * b_a) / 20.0;
        let p2 = (40.0 * r_a + 20.0 * g_a + b_a) / 20.0;
        let degrees = atan2(b, a) * 180.0 / PI;
        let hue = if degrees < 0.0 {
            degrees + 360.0
        } else if degrees >= 360.0 {
            degrees - 360.0
        } else {
            degrees
        };
        let hue_radians = hue * PI / 180.0;
        let ac = p2 * frame.nbb;
        let j = 100.0 * pow(ac / frame.aw, frame.c * frame.z);
        let hue_prime = if f64::from(hue) < 20.14 {
            hue + 360.0
        } else {
            hue
        };
        let e_hue = 0.25 * (cos(hue_prime * PI / 180.0 + 2.0) + 3.8);
        let p1 = 50000.0 / 13.0 * e_hue * frame.nc * frame.ncb;
        let t = p1 * sqrt(a * a + b * b) / (u + 0.305);
        let alpha = pow(t, 0.9) * pow(1.64 - pow(0.29, frame.n), 0.73);
        let chroma = alpha * sqrt(j / 100.0);
        let m = chroma * frame.fl_root;
        let s = 50.0 * sqrt((alpha * frame.c) / (frame.aw + 4.0));
        let jstar = (1.0 + 100.0 * 0.007) * j / (1.0 + 0.007 * j);
        let mstar = 1.0 / 0.0228 * ln(1.0 + 0.0228 * m);
        Self {
            hue,
            chroma,
            j,
            m,
            s,
            jstar,
            astar: mstar * cos(hue_radians),
            bstar: mstar * sin(hue_radians),
        }
    }
}

/// The sRGB color nearest to a hue (degrees), chroma and L*, under the
/// standard viewing conditions. When the requested chroma is out of gamut at
/// that hue and L*, the result keeps hue and L* and has the highest chroma
/// that fits.
#[must_use]
pub fn argb_from_hue_chroma_lstar(hue: f32, chroma: f32, lstar: f32) -> u32 {
    solver::solve_to_argb(f64::from(hue), f64::from(chroma), f64::from(lstar))
}

/// `argb` with its L* replaced by `lstar` (0.0..=100.0), keeping hue and as
/// much chroma as the gamut allows. Values within 0.0001 of the ends give the
/// black or white gray; the result is always opaque.
#[must_use]
#[allow(
    clippy::manual_range_contains,
    reason = "a NaN L* skips the gray shortcut, which a range test would not"
)]
pub fn set_luminance(argb: u32, lstar: f32) -> u32 {
    let lstar_double = f64::from(lstar);
    if lstar_double < 0.0001 || lstar_double > 99.9999 {
        return argb_from_lstar(lstar_double);
    }
    let cam = Cam::from_argb(argb);
    argb_from_hue_chroma_lstar(cam.hue, cam.chroma, lstar)
}

#[cfg(test)]
mod tests;
