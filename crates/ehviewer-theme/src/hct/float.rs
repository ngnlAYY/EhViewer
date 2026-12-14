//! The floating-point operations of the color formulas, with Java's `Math`
//! semantics for NaN and signed zero.

/// The larger double; NaN wins and `0.0` is larger than `-0.0`.
pub(crate) fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a.total_cmp(&b).is_ge() {
        a
    } else {
        b
    }
}

/// The nearest integral double; ties go to the even one.
pub(crate) fn round(x: f64) -> f64 {
    x.round_ties_even()
}

/// -1, 0 or 1 by the sign of `x`; NaN counts as positive.
pub(super) fn signum(x: f64) -> f64 {
    if x < 0.0 {
        -1.0
    } else if x == 0.0 {
        0.0
    } else {
        1.0
    }
}

/// `degrees` in 0.0..360.0 (NaN stays NaN).
pub(crate) fn sanitize_degrees(degrees: f64) -> f64 {
    let sanitized = degrees % 360.0;
    if sanitized < 0.0 {
        sanitized + 360.0
    } else {
        sanitized
    }
}
