//! The tone of each role: its starting tone moved until it contrasts with its
//! background and keeps its distance from its partner.

use super::Scheme;
use super::contrast::{darker, foreground_tone, lighter, prefers_light_foreground, ratio_of_tones};
use super::roles::{Backdrop, PAIR_DELTA, Pair, Polarity, Spec, spec};
use crate::color::Role;
use crate::hct::max;

/// The first of the middle tones, which lack contrast with both ends.
const MIDDLE_TONE_LOW: f64 = 50.0;

/// The first tone above the middle tones.
const MIDDLE_TONE_HIGH: f64 = 60.0;

/// The last tone below the middle tones.
const BELOW_MIDDLE_TONE: f64 = 49.0;

impl Scheme {
    /// The tone of `role` in this scheme.
    pub(super) fn tone(&self, role: Role) -> f64 {
        let spec = spec(role);
        match spec.pair {
            Some(pair) => self.paired_tone(role, pair),
            None => self.contrasted_tone(spec),
        }
    }

    fn start_tone(&self, role: Role) -> f64 {
        let spec = spec(role);
        if self.dark { spec.dark } else { spec.light }
    }

    fn backdrop_tone(&self, backdrop: Backdrop) -> f64 {
        self.tone(match backdrop {
            Backdrop::HighestSurface if self.dark => Role::SurfaceBright,
            Backdrop::HighestSurface => Role::SurfaceDim,
            Backdrop::Role(role) => role,
        })
    }

    /// The tone of a role without a partner: the starting tone, or the nearest
    /// one that reaches the contrast ratio with its background (and with its
    /// second background, if it has one).
    fn contrasted_tone(&self, spec: Spec) -> f64 {
        let mut answer = if self.dark { spec.dark } else { spec.light };
        let Some(relation) = spec.relation else {
            return answer;
        };
        let bg_tone = self.backdrop_tone(relation.backdrop);
        if ratio_of_tones(bg_tone, answer) < relation.ratio {
            answer = foreground_tone(bg_tone, relation.ratio);
        }
        match relation.second {
            Some(second) => between_backgrounds(answer, bg_tone, self.tone(second), relation.ratio),
            None => answer,
        }
    }

    /// The tone of a role with a partner, which, like it, contrasts with the
    /// highest surface: both tones reach their contrast ratios, keep
    /// [`PAIR_DELTA`] apart and avoid the middle tones.
    fn paired_tone(&self, role: Role, pair: Pair) -> f64 {
        let near_is_first = match pair.polarity {
            Polarity::Nearer => true,
            Polarity::Lighter => !self.dark,
        };
        let (nearer, farther) = if near_is_first {
            (pair.first, pair.second)
        } else {
            (pair.second, pair.first)
        };
        let bg_tone = self.backdrop_tone(Backdrop::HighestSurface);
        let [n_tone, f_tone] = [nearer, farther].map(|member| {
            let tone = self.start_tone(member);
            let ratio = spec(member).relation.map_or(0.0, |relation| relation.ratio);
            if ratio_of_tones(bg_tone, tone) < ratio {
                foreground_tone(bg_tone, ratio)
            } else {
                tone
            }
        });
        let (n_tone, f_tone) = separate(n_tone, f_tone, self.dark, pair.stay_together);
        if role == nearer { n_tone } else { f_tone }
    }
}

/// The tone of a foreground that must contrast by `ratio` with two
/// backgrounds, starting from `answer`: `answer` when it does, else the lighter
/// or the darker option, by the backgrounds' preference.
pub(super) fn between_backgrounds(answer: f64, bg_tone1: f64, bg_tone2: f64, ratio: f64) -> f64 {
    let upper = max(bg_tone1, bg_tone2);
    let lower = bg_tone1.min(bg_tone2);
    if ratio_of_tones(upper, answer) >= ratio && ratio_of_tones(lower, answer) >= ratio {
        return answer;
    }
    let light_option = lighter(upper, ratio);
    let dark_option = darker(lower, ratio);
    if prefers_light_foreground(bg_tone1) || prefers_light_foreground(bg_tone2) {
        return if is_none(light_option) {
            100.0
        } else {
            light_option
        };
    }
    match (is_none(light_option), is_none(dark_option)) {
        (false, true) => light_option,
        (_, true) => 0.0,
        _ => dark_option,
    }
}

/// The tones of a nearer and a farther role, [`PAIR_DELTA`] apart in the
/// direction away from the background (up in a dark scheme, down in a light
/// one) and out of the middle tones. A middle tone of the nearer role moves
/// both; one of the farther role moves both only if they stay together.
pub(super) fn separate(
    mut n_tone: f64,
    mut f_tone: f64,
    dark: bool,
    stay_together: bool,
) -> (f64, f64) {
    let direction = if dark { 1.0 } else { -1.0 };
    if (f_tone - n_tone) * direction < PAIR_DELTA {
        f_tone = (n_tone + PAIR_DELTA * direction).clamp(0.0, 100.0);
        if (f_tone - n_tone) * direction < PAIR_DELTA {
            n_tone = (f_tone - PAIR_DELTA * direction).clamp(0.0, 100.0);
        }
    }
    let middle = |tone: f64| (MIDDLE_TONE_LOW..MIDDLE_TONE_HIGH).contains(&tone);
    if middle(n_tone) || (middle(f_tone) && stay_together) {
        if dark {
            n_tone = MIDDLE_TONE_HIGH;
            f_tone = max(f_tone, n_tone + PAIR_DELTA * direction);
        } else {
            n_tone = BELOW_MIDDLE_TONE;
            f_tone = f_tone.min(n_tone + PAIR_DELTA * direction);
        }
    } else if middle(f_tone) {
        f_tone = if dark {
            MIDDLE_TONE_HIGH
        } else {
            BELOW_MIDDLE_TONE
        };
    }
    (n_tone, f_tone)
}

/// Whether a contrast search found no tone.
#[allow(
    clippy::float_cmp,
    reason = "-1.0 is the exact marker of a search without a result"
)]
fn is_none(option: f64) -> bool {
    option == -1.0
}
