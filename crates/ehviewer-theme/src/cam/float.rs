//! The floating-point operations of the CAM16 formulas.
//!
//! Single-precision functions are evaluated in double precision and rounded
//! once, as the formulas are specified; `max`, `signum` and `round` follow
//! Java's `Math` for NaN, signed zero and ties.

/// A double rounded to the nearest single.
#[allow(
    clippy::cast_possible_truncation,
    reason = "rounding to the nearest single is the conversion"
)]
pub(super) fn single(value: f64) -> f32 {
    value as f32
}

/// `x.pow(y)` on singles.
pub(super) fn pow(x: f32, y: f32) -> f32 {
    single(f64::from(x).powf(f64::from(y)))
}

/// `cos(x)` on a single.
pub(super) fn cos(x: f32) -> f32 {
    single(f64::from(x).cos())
}

/// `sin(x)` on a single.
pub(super) fn sin(x: f32) -> f32 {
    single(f64::from(x).sin())
}

/// `sqrt(x)` on a single.
pub(super) fn sqrt(x: f32) -> f32 {
    single(f64::from(x).sqrt())
}

/// `atan2(y, x)` on singles.
pub(super) fn atan2(y: f32, x: f32) -> f32 {
    single(f64::from(y).atan2(f64::from(x)))
}

/// `ln(x)` on a single.
pub(super) fn ln(x: f32) -> f32 {
    single(f64::from(x).ln())
}

/// The sign of a single: NaN and both zeros are returned unchanged.
pub(super) fn sign(x: f32) -> f32 {
    if x.is_nan() || x == 0.0 {
        x
    } else {
        x.signum()
    }
}

/// The larger double; NaN wins and `0.0` is larger than `-0.0`.
pub(super) fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a.total_cmp(&b).is_ge() {
        a
    } else {
        b
    }
}

/// The nearest integer, ties toward positive infinity, saturating, NaN as 0.
pub(super) fn round(x: f64) -> i64 {
    let floor = x.floor();
    let rounded = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    #[allow(
        clippy::cast_possible_truncation,
        reason = "the cast saturates and maps NaN to 0, which is the contract"
    )]
    let integer = rounded as i64;
    integer
}
