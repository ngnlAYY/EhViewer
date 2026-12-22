//! The time a comment's header names, such as `3 August 2026, 13:45`, in
//! UTC.

use crate::cookie::date::{civil_from_days, days_from_civil};

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
/// The years a time may name.
const YEARS: std::ops::RangeInclusive<i64> = -262_143..=262_142;

/// The milliseconds since 1970 of the day, month name, year, hour and minute
/// `text` starts with; whatever follows the minute is ignored.
///
/// Whitespace may lead each field and is optional between them. A month is its
/// name or the name's first three letters, in any case. The year has at most
/// four digits unless it is signed. The date is proleptic Gregorian.
pub(super) fn millis(text: &str) -> Option<i64> {
    let (day, text) = number(text.trim_start(), 2)?;
    let (month, text) = month(text.trim_start())?;
    let (year, text) = year(text.trim_start())?;
    let text = text.strip_prefix(',')?;
    let (hour, text) = number(text.trim_start(), 2)?;
    let text = text.strip_prefix(':')?;
    let (minute, _) = number(text.trim_start(), 2)?;
    if !YEARS.contains(&year) || day < 1 || hour > 23 || minute > 59 {
        return None;
    }
    let days = days_from_civil(year, month) + day - 1;
    // A day the month does not have rolls over into the next one.
    (civil_from_days(days) == (year, month, day))
        .then(|| (days * 1_440 + hour * 60 + minute) * 60_000)
}

/// The value of the one to `width` ASCII digits `text` starts with, and the
/// rest.
fn number(text: &str, width: usize) -> Option<(i64, &str)> {
    let length = text
        .bytes()
        .take(width)
        .take_while(u8::is_ascii_digit)
        .count();
    let (digits, rest) = text.split_at(length);
    Some((digits.parse().ok()?, rest))
}

fn year(text: &str) -> Option<(i64, &str)> {
    if let Some(unsigned) = text.strip_prefix('+') {
        number(unsigned, usize::MAX)
    } else if let Some(unsigned) = text.strip_prefix('-') {
        number(unsigned, usize::MAX).map(|(year, rest)| (-year, rest))
    } else {
        number(text, 4)
    }
}

/// The month (1 to 12) whose name `text` starts with, and the rest.
fn month(text: &str) -> Option<(i64, &str)> {
    let starts = |text: &str, prefix: &str| {
        text.get(..prefix.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
    };
    (1..).zip(MONTHS).find_map(|(month, name)| {
        let (short, suffix) = name.split_at(3);
        let rest = starts(text, short).then(|| &text[short.len()..])?;
        let rest = if starts(rest, suffix) {
            &rest[suffix.len()..]
        } else {
            rest
        };
        Some((month, rest))
    })
}
