//! sRGB, linear sRGB, Y and L*.

use super::float::round;

/// The linear sRGB weights of Y.
const Y_FROM_LINRGB: [f64; 3] = [0.2126, 0.7152, 0.0722];

/// The CIE epsilon, 216/24389.
const EPSILON: f64 = 216.0 / 24389.0;

/// The CIE kappa, 24389/27.
const KAPPA: f64 = 24389.0 / 27.0;

/// A gamma-encoded byte as a linear component, 0.0..=100.0.
pub(super) fn linearized(component: u8) -> f64 {
    let normalized = f64::from(component) / 255.0;
    if normalized <= 0.040_449_936 {
        normalized / 12.92 * 100.0
    } else {
        ((normalized + 0.055) / 1.055).powf(2.4) * 100.0
    }
}

/// A linear component, 0.0..=100.0, as a gamma-encoded byte; out of range and
/// NaN values saturate or become 0.
pub(super) fn delinearized(component: f64) -> u8 {
    let normalized = component / 100.0;
    let encoded = if normalized <= 0.003_130_8 {
        normalized * 12.92
    } else {
        1.055 * normalized.powf(1.0 / 2.4) - 0.055
    };
    let clamped = round(encoded * 255.0).clamp(0.0, 255.0);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the value is NaN or an integer in 0..=255; the cast maps NaN to 0"
    )]
    let byte = clamped as u8;
    byte
}

/// An opaque color from its bytes.
pub(super) fn argb_from_rgb(red: u8, green: u8, blue: u8) -> u32 {
    0xFF00_0000 | u32::from(red) << 16 | u32::from(green) << 8 | u32::from(blue)
}

/// An opaque color from linear components, 0.0..=100.0.
pub(super) fn argb_from_linrgb(linrgb: [f64; 3]) -> u32 {
    argb_from_rgb(
        delinearized(linrgb[0]),
        delinearized(linrgb[1]),
        delinearized(linrgb[2]),
    )
}

/// The gray with L* `lstar`.
pub(super) fn argb_from_lstar(lstar: f64) -> u32 {
    let component = delinearized(y_from_lstar(lstar));
    argb_from_rgb(component, component, component)
}

/// The L* of a color.
pub(super) fn lstar_from_argb(argb: u32) -> f64 {
    let [_, red, green, blue] = argb.to_be_bytes();
    let y = linearized(red) * Y_FROM_LINRGB[0]
        + linearized(green) * Y_FROM_LINRGB[1]
        + linearized(blue) * Y_FROM_LINRGB[2];
    116.0 * lab_f(y / 100.0) - 16.0
}

/// Y, 0.0..=100.0, of L*.
pub(crate) fn y_from_lstar(lstar: f64) -> f64 {
    100.0 * lab_inv_f((lstar + 16.0) / 116.0)
}

/// L* of Y, 0.0..=100.0.
pub(crate) fn lstar_from_y(y: f64) -> f64 {
    lab_f(y / 100.0) * 116.0 - 16.0
}

fn lab_f(t: f64) -> f64 {
    if t > EPSILON {
        t.powf(1.0 / 3.0)
    } else {
        (KAPPA * t + 16.0) / 116.0
    }
}

fn lab_inv_f(ft: f64) -> f64 {
    let ft3 = ft * ft * ft;
    if ft3 > EPSILON {
        ft3
    } else {
        (116.0 * ft - 16.0) / KAPPA
    }
}
