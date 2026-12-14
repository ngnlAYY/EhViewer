//! Conversions between sRGB, XYZ and L*.

use super::float::{pow, round, single};

/// The sRGB D65 white point, scaled so that Y is 100.
pub(super) const WHITE_POINT_D65: [f32; 3] = [95.047, 100.0, 108.883];

/// Linear sRGB to XYZ; the primaries are corrected so that white maps to D65.
const SRGB_TO_XYZ: [[f64; 3]; 3] = [
    [0.412_338_95, 0.357_620_64, 0.180_510_42],
    [0.2126, 0.7152, 0.0722],
    [0.019_321_41, 0.119_163_82, 0.950_344_78],
];

/// XYZ to linear sRGB.
const XYZ_TO_SRGB: [[f64; 3]; 3] = [
    [
        3.241_377_479_238_868_5,
        -1.537_665_240_285_185_1,
        -0.498_853_668_462_680_53,
    ],
    [
        -0.969_145_251_300_532_1,
        1.875_885_345_106_732,
        0.041_565_856_169_120_61,
    ],
    [
        0.055_620_936_896_913_05,
        -0.203_955_245_647_421_03,
        1.057_179_911_122_033_5,
    ],
];

/// The signum of a double as `-1`, `0` or `1`; NaN gives `1`.
pub(super) fn signum(num: f64) -> i32 {
    if num < 0.0 { -1 } else { i32::from(num != 0.0) }
}

/// The opaque gray whose L* is `lstar`.
#[must_use]
pub fn argb_from_lstar(lstar: f64) -> u32 {
    let fy = (lstar + 16.0) / 116.0;
    let kappa = 24389.0 / 27.0;
    let epsilon = 216.0 / 24389.0;
    let y = if lstar > 8.0 {
        fy * fy * fy
    } else {
        lstar / kappa
    };
    let cube_exceeds_epsilon = fy * fy * fy > epsilon;
    let x = if cube_exceeds_epsilon {
        fy * fy * fy
    } else {
        lstar / kappa
    };
    let z = if cube_exceeds_epsilon {
        fy * fy * fy
    } else {
        lstar / kappa
    };
    let white = WHITE_POINT_D65.map(f64::from);
    argb_from_xyz(x * white[0], y * white[1], z * white[2])
}

fn argb_from_xyz(x: f64, y: f64, z: f64) -> u32 {
    let m = &XYZ_TO_SRGB;
    argb_from_linrgb_components(
        m[0][0] * x + m[0][1] * y + m[0][2] * z,
        m[1][0] * x + m[1][1] * y + m[1][2] * z,
        m[2][0] * x + m[2][1] * y + m[2][2] * z,
    )
}

/// The opaque color of linear components in 0.0..=100.0.
pub(super) fn argb_from_linrgb_components(r: f64, g: f64, b: f64) -> u32 {
    0xFF00_0000 | delinearized(r) << 16 | delinearized(g) << 8 | delinearized(b)
}

/// A linear component in 0.0..=100.0 as a byte.
fn delinearized(component: f64) -> u32 {
    let normalized = component / 100.0;
    let delinearized = if normalized <= 0.003_130_8 {
        normalized * 12.92
    } else {
        1.055 * normalized.powf(1.0 / 2.4) - 0.055
    };
    // The rounded value goes through a 32-bit integer before it is clamped.
    #[allow(
        clippy::cast_possible_truncation,
        reason = "the narrowing wraps like the 32-bit conversion it reproduces"
    )]
    let wrapped = round(delinearized * 255.0) as i32;
    wrapped.clamp(0, 255).cast_unsigned()
}

/// The CIE XYZ coordinates (Y of white is 100) of an sRGB color.
pub(super) fn xyz_from_argb(argb: u32) -> [f32; 3] {
    let [_, red, green, blue] = argb.to_be_bytes();
    let [r, g, b] = [red, green, blue].map(|channel| f64::from(linearized(channel)));
    SRGB_TO_XYZ.map(|row| single(r * row[0] + g * row[1] + b * row[2]))
}

/// Y for an L*, in 0.0..=100.0.
pub(super) fn y_from_lstar(lstar: f64) -> f64 {
    if lstar > 8.0 {
        ((lstar + 16.0) / 116.0).powf(3.0) * 100.0
    } else {
        lstar / (24389.0 / 27.0) * 100.0
    }
}

fn linearized(component: u8) -> f32 {
    let normalized = f32::from(component) / 255.0;
    if normalized <= 0.04045 {
        normalized / 12.92 * 100.0
    } else {
        pow((normalized + 0.055) / 1.055, 2.4) * 100.0
    }
}
