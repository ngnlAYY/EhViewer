//! The viewing conditions CAM16 is evaluated in: sRGB's, with a background of
//! L* 50.

use std::f64::consts::PI;
use std::sync::OnceLock;

use super::convert::y_from_lstar;

/// The D65 white point.
const WHITE_POINT: [f64; 3] = [95.047, 100.0, 108.883];

/// XYZ to the cone responses of CAM16.
pub(super) const XYZ_TO_CONES: [[f64; 3]; 3] = [
    [0.401_288, 0.650_173, -0.051_461],
    [-0.250_268, 1.204_414, 0.045_854],
    [-0.002_079, 0.048_952, 0.953_127],
];

/// The factors CAM16 derives from the viewing conditions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Conditions {
    pub(super) n: f64,
    pub(super) aw: f64,
    pub(super) nbb: f64,
    pub(super) ncb: f64,
    pub(super) c: f64,
    pub(super) nc: f64,
    pub(super) rgb_d: [f64; 3],
    pub(super) fl: f64,
    pub(super) fl_root: f64,
    pub(super) z: f64,
}

impl Conditions {
    /// The conditions of a surround of 2.0 (average), an adapting luminance
    /// of 50% L* in a 200 lux field and a background of L* 50, without
    /// discounting the illuminant.
    pub(super) fn standard() -> &'static Self {
        static STANDARD: OnceLock<Conditions> = OnceLock::new();
        STANDARD.get_or_init(|| Self::make(200.0 / PI * y_from_lstar(50.0) / 100.0, 50.0, 2.0))
    }

    #[allow(
        clippy::many_single_char_names,
        reason = "the formulas keep the single-letter names of CAM16"
    )]
    fn make(adapting_luminance: f64, background_lstar: f64, surround: f64) -> Self {
        let lstar = background_lstar.max(0.1);
        let m = &XYZ_TO_CONES;
        let [r_w, g_w, b_w] = m
            .map(|row| WHITE_POINT[0] * row[0] + WHITE_POINT[1] * row[1] + WHITE_POINT[2] * row[2]);
        let f = 0.8 + surround / 10.0;
        let c = if f >= 0.9 {
            lerp(0.59, 0.69, (f - 0.9) * 10.0)
        } else {
            lerp(0.525, 0.59, (f - 0.8) * 10.0)
        };
        let d =
            (f * (1.0 - 1.0 / 3.6 * ((-adapting_luminance - 42.0) / 92.0).exp())).clamp(0.0, 1.0);
        let rgb_d = [
            d * (100.0 / r_w) + 1.0 - d,
            d * (100.0 / g_w) + 1.0 - d,
            d * (100.0 / b_w) + 1.0 - d,
        ];
        let k = 1.0 / (5.0 * adapting_luminance + 1.0);
        let k4 = k * k * k * k;
        let k4_f = 1.0 - k4;
        let fl = k4 * adapting_luminance + 0.1 * k4_f * k4_f * (5.0 * adapting_luminance).cbrt();
        let n = y_from_lstar(lstar) / WHITE_POINT[1];
        let z = 1.48 + n.sqrt();
        let nbb = 0.725 / n.powf(0.2);
        let factors = [
            (fl * rgb_d[0] * r_w / 100.0).powf(0.42),
            (fl * rgb_d[1] * g_w / 100.0).powf(0.42),
            (fl * rgb_d[2] * b_w / 100.0).powf(0.42),
        ];
        let adapted = factors.map(|factor| 400.0 * factor / (factor + 27.13));
        let aw = (2.0 * adapted[0] + adapted[1] + 0.05 * adapted[2]) * nbb;
        Self {
            n,
            aw,
            nbb,
            ncb: nbb,
            c,
            nc: f,
            rgb_d,
            fl,
            fl_root: fl.powf(0.25),
            z,
        }
    }
}

fn lerp(start: f64, stop: f64, amount: f64) -> f64 {
    (1.0 - amount) * start + amount * stop
}
