//! WCAG contrast between tones.

use crate::hct::{lstar_from_y, max, round, y_from_lstar};

/// The margin that keeps a found tone on the requested side after rounding to
/// an sRGB color.
const TONE_TOLERANCE: f64 = 0.4;

/// The contrast ratio of two luminances, Y in 0.0..=100.0.
fn ratio_of_ys(y1: f64, y2: f64) -> f64 {
    let lighter = max(y1, y2);
    #[allow(
        clippy::float_cmp,
        reason = "the lighter value is one of the two inputs"
    )]
    let darker = if lighter == y2 { y1 } else { y2 };
    (lighter + 5.0) / (darker + 5.0)
}

/// The contrast ratio of two tones, 1.0..=21.0.
pub(super) fn ratio_of_tones(tone1: f64, tone2: f64) -> f64 {
    ratio_of_ys(y_from_lstar(tone1), y_from_lstar(tone2))
}

/// The lightest tone that contrasts with `tone` by `ratio`, or -1.0 when none
/// does. The luminance found has that ratio by construction, up to rounding.
pub(super) fn lighter(tone: f64, ratio: f64) -> f64 {
    if !(0.0..=100.0).contains(&tone) {
        return -1.0;
    }
    let dark_y = y_from_lstar(tone);
    let light_y = ratio * (dark_y + 5.0) - 5.0;
    if !(0.0..=100.0).contains(&light_y) {
        return -1.0;
    }
    let tone = lstar_from_y(light_y) + TONE_TOLERANCE;
    if (0.0..=100.0).contains(&tone) {
        tone
    } else {
        -1.0
    }
}

/// The darkest tone that contrasts with `tone` by `ratio`, or -1.0 when none
/// does. The luminance found has that ratio by construction, up to rounding.
pub(super) fn darker(tone: f64, ratio: f64) -> f64 {
    if !(0.0..=100.0).contains(&tone) {
        return -1.0;
    }
    let light_y = y_from_lstar(tone);
    let dark_y = (light_y + 5.0) / ratio - 5.0;
    if !(0.0..=100.0).contains(&dark_y) {
        return -1.0;
    }
    let tone = lstar_from_y(dark_y) - TONE_TOLERANCE;
    if (0.0..=100.0).contains(&tone) {
        tone
    } else {
        -1.0
    }
}

/// `lighter`, or 100.0 when no tone is.
fn lighter_unsafe(tone: f64, ratio: f64) -> f64 {
    let safe = lighter(tone, ratio);
    if safe < 0.0 { 100.0 } else { safe }
}

/// `darker`, or 0.0 when no tone is.
fn darker_unsafe(tone: f64, ratio: f64) -> f64 {
    max(0.0, darker(tone, ratio))
}

/// Whether a foreground on `tone` is better light than dark.
pub(super) fn prefers_light_foreground(tone: f64) -> bool {
    round(tone) < 60.0
}

/// The tone of a foreground that reaches `ratio` on a background of `bg_tone`:
/// the lighter or the darker one, by the background's preference and the
/// ratios each reaches.
pub(super) fn foreground_tone(bg_tone: f64, ratio: f64) -> f64 {
    let lighter_tone = lighter_unsafe(bg_tone, ratio);
    let darker_tone = darker_unsafe(bg_tone, ratio);
    let lighter_ratio = ratio_of_tones(lighter_tone, bg_tone);
    let darker_ratio = ratio_of_tones(darker_tone, bg_tone);
    if prefers_light_foreground(bg_tone) {
        let negligible_difference = (lighter_ratio - darker_ratio).abs() < 0.1
            && lighter_ratio < ratio
            && darker_ratio < ratio;
        if lighter_ratio >= ratio || lighter_ratio >= darker_ratio || negligible_difference {
            lighter_tone
        } else {
            darker_tone
        }
    } else if darker_ratio >= ratio || darker_ratio >= lighter_ratio {
        darker_tone
    } else {
        lighter_tone
    }
}
