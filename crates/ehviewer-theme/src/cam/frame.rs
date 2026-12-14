//! The viewing conditions of a color.

use std::f64::consts::PI;
use std::sync::OnceLock;

use super::convert::{WHITE_POINT_D65, y_from_lstar};
use super::float::{pow, single, sqrt};

/// Transforms XYZ to the cone responses of CAM16.
const XYZ_TO_CAM16RGB: [[f32; 3]; 3] = [
    [0.401_288, 0.650_173, -0.051_461],
    [-0.250_268, 1.204_414, 0.045_854],
    [-0.002_079, 0.048_952, 0.953_127],
];

/// The conditions a color is viewed in, with the factors derived from them.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Frame {
    pub(super) n: f32,
    pub(super) aw: f32,
    pub(super) nbb: f32,
    pub(super) ncb: f32,
    pub(super) c: f32,
    pub(super) nc: f32,
    pub(super) rgb_d: [f32; 3],
    pub(super) fl: f32,
    pub(super) fl_root: f32,
    pub(super) z: f32,
}

impl Frame {
    /// The standard sRGB conditions: D65 white, a 200 lux adapting field,
    /// a mid-gray background (L* 50) and an average surround.
    pub(super) fn standard() -> &'static Self {
        static STANDARD: OnceLock<Frame> = OnceLock::new();
        STANDARD.get_or_init(|| {
            Self::make(
                WHITE_POINT_D65,
                single(200.0 / PI * y_from_lstar(50.0) / 100.0),
                50.0,
                2.0,
                false,
            )
        })
    }

    /// Derives the factors of custom viewing conditions.
    #[allow(
        clippy::many_single_char_names,
        reason = "the formulas keep the single-letter names of the CAM16 definition"
    )]
    pub(super) fn make(
        white_point: [f32; 3],
        adapting_luminance: f32,
        background_lstar: f32,
        surround: f32,
        discounting_illuminant: bool,
    ) -> Self {
        let [r_w, g_w, b_w] = cone_responses(white_point);
        let f = 0.8 + (surround / 10.0);
        let c = if f64::from(f) >= 0.9 {
            lerp(0.59, 0.69, (f - 0.9) * 10.0)
        } else {
            lerp(0.525, 0.59, (f - 0.8) * 10.0)
        };
        let d = if discounting_illuminant {
            1.0
        } else {
            f * (1.0 - ((1.0 / 3.6) * single(f64::from((-adapting_luminance - 42.0) / 92.0).exp())))
        };
        let d = d.clamp(0.0, 1.0);
        let rgb_d = [r_w, g_w, b_w].map(|w| d * (100.0 / w) + 1.0 - d);
        let k = 1.0 / (5.0 * adapting_luminance + 1.0);
        let k4 = k * k * k * k;
        let k4_f = 1.0 - k4;
        let fl = (k4 * adapting_luminance)
            + (0.1 * k4_f * k4_f * single((5.0 * f64::from(adapting_luminance)).cbrt()));
        let n = single(y_from_lstar(f64::from(background_lstar))) / white_point[1];
        let z = 1.48 + sqrt(n);
        let nbb = 0.725 / pow(n, 0.2);
        let adapted = |w: f32, d: f32| {
            let factor = pow(fl * d * w / 100.0, 0.42);
            (400.0 * factor) / (factor + 27.13)
        };
        let aw = ((2.0 * adapted(r_w, rgb_d[0]))
            + adapted(g_w, rgb_d[1])
            + (0.05 * adapted(b_w, rgb_d[2])))
            * nbb;
        Self {
            n,
            aw,
            nbb,
            ncb: nbb,
            c,
            nc: f,
            rgb_d,
            fl,
            fl_root: pow(fl, 0.25),
            z,
        }
    }
}

/// `start` at 0 and `stop` at 1.
fn lerp(start: f32, stop: f32, amount: f32) -> f32 {
    (1.0 - amount) * start + amount * stop
}

/// The cone responses CAM16 starts from, for an XYZ color.
pub(super) fn cone_responses(xyz: [f32; 3]) -> [f32; 3] {
    XYZ_TO_CAM16RGB.map(|row| (xyz[0] * row[0]) + (xyz[1] * row[1]) + (xyz[2] * row[2]))
}
