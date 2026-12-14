//! The closest sRGB color to a hue, chroma and L*, found geometrically.
//!
//! The solver intersects the plane of constant luminance with the sRGB cube in
//! linear coordinates and refines along the cube's edges in CAM16.

use std::f64::consts::PI;

use super::convert::{argb_from_linrgb_components, argb_from_lstar, signum, y_from_lstar};
use super::float::max;
use super::frame::Frame;
use super::planes::CRITICAL_PLANES;

/// Linear sRGB to the discounted cone responses of CAM16, scaled.
pub(super) const SCALED_DISCOUNT_FROM_LINRGB: [[f64; 3]; 3] = [
    [
        0.001_200_833_568_784_504,
        0.002_389_694_492_170_889,
        0.000_279_574_288_586_112_4,
    ],
    [
        0.000_589_108_665_137_599_9,
        0.002_978_550_257_343_875_8,
        0.000_327_066_610_400_839_8,
    ],
    [
        0.000_101_466_924_916_405_72,
        0.000_536_421_435_918_669_4,
        0.003_297_940_177_071_207_6,
    ],
];

/// The inverse of [`SCALED_DISCOUNT_FROM_LINRGB`].
pub(super) const LINRGB_FROM_SCALED_DISCOUNT: [[f64; 3]; 3] = [
    [
        1_373.219_870_959_423_1,
        -1_100.425_119_075_482_1,
        -7.278_681_089_101_213,
    ],
    [
        -271.815_969_077_903,
        559.658_046_594_073_3,
        -32.460_474_827_911_94,
    ],
    [
        1.962_289_959_966_566_6,
        -57.173_814_538_844_006,
        308.723_319_781_238_5,
    ],
];

/// The weights of linear sRGB in Y.
const Y_FROM_LINRGB: [f64; 3] = [0.2126, 0.7152, 0.0722];

/// A point in linear sRGB, 0.0..=100.0 per axis.
type Point = [f64; 3];

/// The marker of a polygon vertex outside the cube.
const OUTSIDE: Point = [-1.0; 3];

/// An sRGB color with hue `hue_degrees`, chroma `chroma` and L* `lstar`; when
/// that color is not in gamut, the one with the same hue and L* and the
/// highest chroma.
#[allow(
    clippy::manual_range_contains,
    reason = "a NaN L* passes the test and is solved, which a range test would reject"
)]
pub(super) fn solve_to_argb(hue_degrees: f64, chroma: f64, lstar: f64) -> u32 {
    if chroma < 0.0001 || lstar < 0.0001 || lstar > 99.9999 {
        return argb_from_lstar(lstar);
    }
    let hue_radians = sanitize_degrees(hue_degrees).to_radians();
    let y = y_from_lstar(lstar);
    match find_result_by_j(hue_radians, chroma, y) {
        Some(exact) => exact,
        None => bisect_to_limit(y, hue_radians),
    }
}

/// `degrees` in 0.0..360.0.
fn sanitize_degrees(degrees: f64) -> f64 {
    let degrees = degrees % 360.0;
    if degrees < 0.0 {
        degrees + 360.0
    } else {
        degrees
    }
}

/// An angle in radians that deviates little from 0, as 0..2pi.
fn sanitize_radians(angle: f64) -> f64 {
    (angle + PI * 8.0) % (PI * 2.0)
}

/// A linear component, 0.0..=100.0, as a gamma-encoded one, 0.0..=255.0.
fn true_delinearized(component: f64) -> f64 {
    let normalized = component / 100.0;
    let delinearized = if normalized <= 0.003_130_8 {
        normalized * 12.92
    } else {
        1.055 * normalized.powf(1.0 / 2.4) - 0.055
    };
    delinearized * 255.0
}

fn chromatic_adaptation(component: f64) -> f64 {
    let adapted = component.abs().powf(0.42);
    f64::from(signum(component)) * 400.0 * adapted / (adapted + 27.13)
}

/// The CAM16 hue of a linear sRGB color, in radians.
fn hue_of(linrgb: Point) -> f64 {
    let m = &SCALED_DISCOUNT_FROM_LINRGB;
    let [r_d, g_d, b_d] = m.map(|row| linrgb[0] * row[0] + linrgb[1] * row[1] + linrgb[2] * row[2]);
    let r_a = chromatic_adaptation(r_d);
    let g_a = chromatic_adaptation(g_d);
    let b_a = chromatic_adaptation(b_d);
    let a = (11.0 * r_a + -12.0 * g_a + b_a) / 11.0;
    let b = (r_a + g_a - 2.0 * b_a) / 9.0;
    b.atan2(a)
}

/// Whether `b` lies between `a` and `c` going counter-clockwise.
fn are_in_cyclic_order(a: f64, b: f64, c: f64) -> bool {
    sanitize_radians(b - a) < sanitize_radians(c - a)
}

/// The `t` with `lerp(source, target, t) == mid`.
fn intercept(source: f64, mid: f64, target: f64) -> f64 {
    #[allow(clippy::float_cmp, reason = "equal endpoints have no intercept")]
    if target == source {
        return target;
    }
    (mid - source) / (target - source)
}

fn lerp_point(source: Point, t: f64, target: Point) -> Point {
    [
        source[0] + (target[0] - source[0]) * t,
        source[1] + (target[1] - source[1]) * t,
        source[2] + (target[2] - source[2]) * t,
    ]
}

/// Where the segment from `source` to `target` meets the plane
/// `axis == coordinate`.
fn set_coordinate(source: Point, coordinate: f64, target: Point, axis: usize) -> Point {
    lerp_point(
        source,
        intercept(source[axis], coordinate, target[axis]),
        target,
    )
}

fn is_bounded(x: f64) -> bool {
    (0.0..=100.0).contains(&x)
}

/// The `n`th (0..=11) possible vertex of the polygon where the plane of
/// luminance `y` meets the cube; [`OUTSIDE`] when it is outside.
fn nth_vertex(y: f64, n: usize) -> Point {
    let [k_r, k_g, k_b] = Y_FROM_LINRGB;
    let coord_a = if n % 4 <= 1 { 0.0 } else { 100.0 };
    let coord_b = if n.is_multiple_of(2) { 0.0 } else { 100.0 };
    if n < 4 {
        let r = (y - coord_a * k_g - coord_b * k_b) / k_r;
        if is_bounded(r) {
            [r, coord_a, coord_b]
        } else {
            OUTSIDE
        }
    } else if n < 8 {
        let g = (y - coord_b * k_r - coord_a * k_b) / k_g;
        if is_bounded(g) {
            [coord_b, g, coord_a]
        } else {
            OUTSIDE
        }
    } else {
        let b = (y - coord_a * k_r - coord_b * k_g) / k_b;
        if is_bounded(b) {
            [coord_a, coord_b, b]
        } else {
            OUTSIDE
        }
    }
}

/// The two polygon vertices whose hues enclose `target_hue`.
fn bisect_to_segment(y: f64, target_hue: f64) -> [Point; 2] {
    let mut left = OUTSIDE;
    let mut right = left;
    let mut left_hue = 0.0;
    let mut right_hue = 0.0;
    let mut initialized = false;
    let mut uncut = true;
    for n in 0..12 {
        let mid = nth_vertex(y, n);
        if mid[0] < 0.0 {
            continue;
        }
        let mid_hue = hue_of(mid);
        if !initialized {
            left = mid;
            right = mid;
            left_hue = mid_hue;
            right_hue = mid_hue;
            initialized = true;
            continue;
        }
        if uncut || are_in_cyclic_order(left_hue, mid_hue, right_hue) {
            uncut = false;
            if are_in_cyclic_order(left_hue, target_hue, mid_hue) {
                right = mid;
                right_hue = mid_hue;
            } else {
                left = mid;
                left_hue = mid_hue;
            }
        }
    }
    [left, right]
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "the plane index is in -1..=255, far inside i32"
)]
fn critical_plane_below(x: f64) -> i32 {
    (x - 0.5).floor() as i32
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "the plane index is in -1..=255, far inside i32"
)]
fn critical_plane_above(x: f64) -> i32 {
    (x - 0.5).ceil() as i32
}

/// The color of hue `target_hue` and luminance `y` on the cube's boundary.
fn bisect_to_limit(y: f64, target_hue: f64) -> u32 {
    let [mut left, mut right] = bisect_to_segment(y, target_hue);
    let mut left_hue = hue_of(left);
    for axis in 0..3 {
        #[allow(
            clippy::float_cmp,
            reason = "the axis is cut only where the ends differ"
        )]
        if left[axis] == right[axis] {
            continue;
        }
        let (mut l_plane, mut r_plane) = if left[axis] < right[axis] {
            (
                critical_plane_below(true_delinearized(left[axis])),
                critical_plane_above(true_delinearized(right[axis])),
            )
        } else {
            (
                critical_plane_above(true_delinearized(left[axis])),
                critical_plane_below(true_delinearized(right[axis])),
            )
        };
        for _ in 0..8 {
            if (r_plane - l_plane).abs() <= 1 {
                break;
            }
            let m_plane = (l_plane + r_plane).div_euclid(2);
            let mid_plane_coordinate =
                CRITICAL_PLANES[usize::try_from(m_plane).unwrap_or(usize::MAX)];
            let mid = set_coordinate(left, mid_plane_coordinate, right, axis);
            let mid_hue = hue_of(mid);
            if are_in_cyclic_order(left_hue, target_hue, mid_hue) {
                right = mid;
                r_plane = m_plane;
            } else {
                left = mid;
                left_hue = mid_hue;
                l_plane = m_plane;
            }
        }
    }
    argb_from_linrgb_components(
        f64::midpoint(left[0], right[0]),
        f64::midpoint(left[1], right[1]),
        f64::midpoint(left[2], right[2]),
    )
}

/// Undoes the chromatic adaptation of a cone response.
fn inverse_chromatic_adaptation(adapted: f64) -> f64 {
    let adapted_abs = adapted.abs();
    let base = max(0.0, 27.13 * adapted_abs / (400.0 - adapted_abs));
    f64::from(signum(adapted)) * base.powf(1.0 / 0.42)
}

/// The color with the exact hue, chroma and Y, found by Newton iteration on
/// CAM16 lightness; `None` when it is outside the cube.
#[allow(
    clippy::float_cmp,
    clippy::many_single_char_names,
    reason = "zero chroma and zero J select the gray branch; the formulas keep the single-letter names of CAM16"
)]
fn find_result_by_j(hue_radians: f64, chroma: f64, y: f64) -> Option<u32> {
    let mut j = y.sqrt() * 11.0;
    let frame = Frame::standard();
    let t_inner_coeff = 1.0 / (1.64 - 0.29_f64.powf(f64::from(frame.n))).powf(0.73);
    let e_hue = 0.25 * ((hue_radians + 2.0).cos() + 3.8);
    let p1 = e_hue * (50000.0 / 13.0) * f64::from(frame.nc) * f64::from(frame.ncb);
    let h_sin = hue_radians.sin();
    let h_cos = hue_radians.cos();
    for round in 0..5 {
        let j_normalized = j / 100.0;
        let alpha = if chroma == 0.0 || j == 0.0 {
            0.0
        } else {
            chroma / j_normalized.sqrt()
        };
        let t = (alpha * t_inner_coeff).powf(1.0 / 0.9);
        let ac_exponent = 1.0 / f64::from(frame.c) / f64::from(frame.z);
        let ac = f64::from(frame.aw) * j_normalized.powf(ac_exponent);
        let p2 = ac / f64::from(frame.nbb);
        let gamma = 23.0 * (p2 + 0.305) * t / (23.0 * p1 + 11.0 * t * h_cos + 108.0 * t * h_sin);
        let a = gamma * h_cos;
        let b = gamma * h_sin;
        let r_a = (460.0 * p2 + 451.0 * a + 288.0 * b) / 1403.0;
        let g_a = (460.0 * p2 - 891.0 * a - 261.0 * b) / 1403.0;
        let b_a = (460.0 * p2 - 220.0 * a - 6300.0 * b) / 1403.0;
        let scaled = [r_a, g_a, b_a].map(inverse_chromatic_adaptation);
        let m = &LINRGB_FROM_SCALED_DISCOUNT;
        let [lin_r, lin_g, lin_b] =
            m.map(|row| scaled[0] * row[0] + scaled[1] * row[1] + scaled[2] * row[2]);
        if lin_r < 0.0 || lin_g < 0.0 || lin_b < 0.0 {
            return None;
        }
        let [k_r, k_g, k_b] = Y_FROM_LINRGB;
        let fnj = k_r * lin_r + k_g * lin_g + k_b * lin_b;
        if fnj <= 0.0 {
            return None;
        }
        if round == 4 || (fnj - y).abs() < 0.002 {
            if lin_r > 100.01 || lin_g > 100.01 || lin_b > 100.01 {
                return None;
            }
            return Some(argb_from_linrgb_components(lin_r, lin_g, lin_b));
        }
        j -= (fnj - y) * j / (2.0 * fnj);
    }
    None
}
