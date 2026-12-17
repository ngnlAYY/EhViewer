//! Readable times: how long ago an instant was, the length of a span and the
//! date of a day, as values a screen turns into text.
//!
//! Wording is the screen's; this module decides which wording applies and
//! with which number.

const SECOND: i64 = 1000;
const MINUTE: i64 = 60 * SECOND;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
const WEEK: i64 = 7 * DAY;
const YEAR: i64 = 365 * DAY;
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// An instant and the offset of local time from UTC at it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Local {
    /// Milliseconds since the Unix epoch.
    pub millis: i64,
    /// The offset of local time from UTC, in seconds, at the instant.
    pub offset_seconds: i32,
}

impl Local {
    /// The local calendar date of the instant.
    #[must_use]
    pub fn date(self) -> Date {
        let seconds = self
            .millis
            .div_euclid(SECOND)
            .saturating_add(i64::from(self.offset_seconds));
        civil_date(seconds.div_euclid(DAY / SECOND))
    }
}

/// A calendar date.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Date {
    /// The year.
    pub year: i64,
    /// The month, 1 to 12.
    pub month: u8,
    /// The day of the month, 1 to 31.
    pub day: u8,
}

impl Date {
    /// The date as a list shows it: `Mar 5` or `Mar 5, 2023` with an English
    /// month, `3月5日` or `2023年3月5日` in Chinese.
    #[must_use]
    pub fn display(self, with_year: bool, chinese: bool) -> String {
        let Self { year, month, day } = self;
        match (chinese, with_year) {
            (false, false) => format!("{} {day}", MONTHS[usize::from(month - 1)]),
            (false, true) => format!("{} {day}, {year:04}", MONTHS[usize::from(month - 1)]),
            (true, false) => format!("{month}月{day}日"),
            (true, true) => format!("{year:04}年{month}月{day}日"),
        }
    }
}

/// The proleptic Gregorian date of a day count since 1970-01-01.
#[must_use]
pub fn civil_date(days: i64) -> Date {
    let shifted = days.saturating_add(719_468);
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    Date {
        year: year_of_era + era * 400 + i64::from(month <= 2),
        month: u8::try_from(month).unwrap_or(1),
        day: u8::try_from(day).unwrap_or(1),
    }
}

/// How long ago an instant was.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TimeAgo {
    /// The instant is after now or not set.
    FromFuture,
    /// Less than a minute ago.
    JustNow,
    /// This many minutes ago (1 to 49).
    MinutesAgo(i64),
    /// This many hours ago (1 to 23).
    HoursAgo(i64),
    /// Between 24 and 48 hours ago.
    Yesterday,
    /// This many days ago (2 to 6).
    DaysAgo(i64),
    /// A week or more ago: the local date, with its year when the year is not
    /// the current one.
    Dated {
        /// The local date of the instant.
        date: Date,
        /// Whether the year is shown.
        with_year: bool,
    },
}

/// How long before `now` the instant `time` was.
#[must_use]
pub fn time_ago(now: Local, time: Local) -> TimeAgo {
    let diff = now.millis.saturating_sub(time.millis);
    match diff {
        _ if diff < 0 || time.millis <= 0 => TimeAgo::FromFuture,
        _ if diff < MINUTE => TimeAgo::JustNow,
        _ if diff < 2 * MINUTE => TimeAgo::MinutesAgo(1),
        _ if diff < 50 * MINUTE => TimeAgo::MinutesAgo(diff / MINUTE),
        _ if diff < 90 * MINUTE => TimeAgo::HoursAgo(1),
        _ if diff < DAY => TimeAgo::HoursAgo(diff / HOUR),
        _ if diff < 2 * DAY => TimeAgo::Yesterday,
        _ if diff < WEEK => TimeAgo::DaysAgo(diff / DAY),
        _ => {
            let date = time.date();
            TimeAgo::Dated {
                date,
                with_year: date.year != now.date().year,
            }
        }
    }
}

/// The unit of a [`Interval`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Unit {
    /// 365 days.
    Year,
    /// 24 hours.
    Day,
    /// 60 minutes.
    Hour,
    /// 60 seconds.
    Minute,
    /// 1000 milliseconds.
    Second,
}

/// A span as a whole number of one unit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Interval {
    /// How many whole units, rounded down.
    pub count: i64,
    /// The unit.
    pub unit: Unit,
}

impl Interval {
    /// The count a plural form is chosen by: the low 32 bits of the count.
    #[must_use]
    #[allow(
        clippy::cast_possible_truncation,
        reason = "plural forms are chosen by the 32-bit count"
    )]
    pub fn quantity(self) -> i32 {
        self.count as i32
    }
}

/// The span of `millis` in the largest unit it exceeds one and a half times,
/// and in seconds when it exceeds none.
#[must_use]
pub fn short_interval(millis: i64) -> Interval {
    for (unit, size) in [
        (Unit::Year, YEAR),
        (Unit::Day, DAY),
        (Unit::Hour, HOUR),
        (Unit::Minute, MINUTE),
    ] {
        if i128::from(millis) * 2 > i128::from(size) * 3 {
            return Interval {
                count: millis / size,
                unit,
            };
        }
    }
    Interval {
        count: millis / SECOND,
        unit: Unit::Second,
    }
}

#[cfg(test)]
mod tests;
