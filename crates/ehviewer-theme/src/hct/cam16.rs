//! The hue and chroma of CAM16.

use super::conditions::{Conditions, XYZ_TO_CONES};
use super::convert::linearized;
use super::float::{sanitize_degrees, signum};

/// Radians to degrees.
const DEGREES_PER_RADIAN: f64 = 57.295_779_513_082_32;

/// Degrees to radians.
const RADIANS_PER_DEGREE: f64 = 0.017_453_292_519_943_295;

/// The CAM16 hue in degrees, 0.0..360.0, and chroma of an sRGB color under the
/// standard viewing conditions.
pub(super) fn hue_and_chroma(argb: u32) -> (f64, f64) {
    let [_, red, green, blue] = argb.to_be_bytes();
    let red = linearized(red);
    let green = linearized(green);
    let blue = linearized(blue);
    let x = 0.412_338_95 * red + 0.357_620_64 * green + 0.180_510_42 * blue;
    let y = 0.2126 * red + 0.7152 * green + 0.0722 * blue;
    let z = 0.019_321_41 * red + 0.119_163_82 * green + 0.950_344_78 * blue;
    hue_and_chroma_of_xyz(x, y, z, Conditions::standard())
}

#[allow(
    clippy::many_single_char_names,
    reason = "the formulas keep the single-letter names of CAM16"
)]
fn hue_and_chroma_of_xyz(x: f64, y: f64, z: f64, conditions: &Conditions) -> (f64, f64) {
    let m = &XYZ_TO_CONES;
    let [r_t, g_t, b_t] = m.map(|row| x * row[0] + y * row[1] + z * row[2]);
    let r_a = adapted(r_t, conditions.rgb_d[0], conditions.fl);
    let g_a = adapted(g_t, conditions.rgb_d[1], conditions.fl);
    let b_a = adapted(b_t, conditions.rgb_d[2], conditions.fl);
    let a = (11.0 * r_a + -12.0 * g_a + b_a) / 11.0;
    let b = (r_a + g_a - 2.0 * b_a) / 9.0;
    let u = (20.0 * r_a + 20.0 * g_a + 21.0 * b_a) / 20.0;
    let p2 = (40.0 * r_a + 20.0 * g_a + b_a) / 20.0;
    let hue = sanitize_degrees(b.atan2(a) * DEGREES_PER_RADIAN);
    let ac = p2 * conditions.nbb;
    let j = 100.0 * (ac / conditions.aw).powf(conditions.c * conditions.z);
    let hue_prime = if hue < 20.14 { hue + 360.0 } else { hue };
    let e_hue = 0.25 * ((hue_prime * RADIANS_PER_DEGREE + 2.0).cos() + 3.8);
    let p1 = 50000.0 / 13.0 * e_hue * conditions.nc * conditions.ncb;
    let t = p1 * a.hypot(b) / (u + 0.305);
    let alpha = (1.64 - 0.29_f64.powf(conditions.n)).powf(0.73) * t.powf(0.9);
    (hue, alpha * (j / 100.0).sqrt())
}

/// A cone response after discounting the illuminant and adapting to the field.
fn adapted(tristimulus: f64, discount: f64, fl: f64) -> f64 {
    let discounted = discount * tristimulus;
    let factor = (fl * discounted.abs() / 100.0).powf(0.42);
    signum(discounted) * 400.0 * factor / (factor + 27.13)
}
