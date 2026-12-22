//! Small display rules: rating buckets and archive option labels.

use std::fmt;

/// A rating that is not a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotANumber;

impl fmt::Display for NotANumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the rating is not a number")
    }
}

impl std::error::Error for NotANumber {}

/// Rounds halves toward positive infinity, as `floor(value + 1/2)` without
/// intermediate float rounding, saturating at the integer range.
#[allow(
    clippy::cast_possible_truncation,
    reason = "the saturating float-to-int cast is the rule"
)]
fn round_half_up(value: f32) -> i32 {
    let bits = value.to_bits();
    let biased_exponent = ((bits >> 23) & 0xff).cast_signed();
    let shift = 149 - biased_exponent;
    if (0..32).contains(&shift) {
        let magnitude = i64::from((bits & 0x007f_ffff) | 0x0080_0000);
        let signed = if bits >> 31 == 1 {
            -magnitude
        } else {
            magnitude
        };
        i32::try_from(((signed >> shift) + 1) >> 1).unwrap_or(0)
    } else {
        value as i32
    }
}

/// The rating text bucket for `rating * 2` rounded half up: 1 to 10, or
/// `None` for the text shown when there is no rating.
///
/// # Errors
/// `NaN` has no bucket.
pub fn rating_bucket(rating: f32) -> Result<Option<u8>, NotANumber> {
    let doubled = rating * 2.0;
    if doubled.is_nan() {
        return Err(NotANumber);
    }
    Ok(u8::try_from(round_half_up(doubled))
        .ok()
        .filter(|bucket| (1..=10).contains(bucket)))
}

/// The lowest selectable rating: values below one half become one half;
/// `NaN` and larger values keep their bits.
#[must_use]
pub fn rating_at_least_half(rating: f32) -> f32 {
    if rating < 0.5 { 0.5 } else { rating }
}

/// One archive option's facts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArchiveFacts<'a> {
    /// The option downloads through H@H.
    pub hath: bool,
    /// The resolution code.
    pub res: &'a str,
    /// The cost text.
    pub cost: &'a str,
}

/// How an archive option is named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveName {
    /// The original-resolution label.
    Original,
    /// The resample label.
    Resample,
    /// The name the server gave an H@H option.
    Server,
}

/// How an archive option's cost is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveCost {
    /// The localized free label.
    Free,
    /// The cost text the server gave.
    Server,
}

/// One displayed archive option.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArchiveChoice {
    /// The option's index in the source list.
    pub source: usize,
    /// How it is named.
    pub name: ArchiveName,
    /// How its cost is shown.
    pub cost: ArchiveCost,
}

/// The displayed archive options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveList {
    /// How many leading choices are regular (not H@H).
    pub regular: usize,
    /// Regular options first, then H@H, each in source order.
    pub choices: Vec<ArchiveChoice>,
}

/// Lays out the archive options: an option whose resolution is `org` is
/// original, else H@H options use the server's name and regular ones are
/// resamples; a regular option costing `Free!` and an H@H option costing
/// `Free` show the free label.
#[must_use]
pub fn archive_options(items: &[ArchiveFacts<'_>]) -> ArchiveList {
    let mut choices = Vec::with_capacity(items.len());
    for hath in [false, true] {
        for (source, item) in items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.hath == hath)
        {
            let name = if item.res == "org" {
                ArchiveName::Original
            } else if hath {
                ArchiveName::Server
            } else {
                ArchiveName::Resample
            };
            let free = if hath { "Free" } else { "Free!" };
            let cost = if item.cost == free {
                ArchiveCost::Free
            } else {
                ArchiveCost::Server
            };
            choices.push(ArchiveChoice { source, name, cost });
        }
    }
    ArchiveList {
        regular: items.iter().filter(|item| !item.hath).count(),
        choices,
    }
}

#[cfg(test)]
mod tests;
