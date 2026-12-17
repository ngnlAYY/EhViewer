//! Notification texts rendered from the application's resources.

use ehviewer_download::notification::Text;

const MILLISECONDS_PER_SECOND: i64 = 1000;
const MILLISECONDS_PER_MINUTE: i64 = 60 * MILLISECONDS_PER_SECOND;
const MILLISECONDS_PER_HOUR: i64 = 60 * MILLISECONDS_PER_MINUTE;
const MILLISECONDS_PER_DAY: i64 = 24 * MILLISECONDS_PER_HOUR;
const MILLISECONDS_PER_YEAR: i64 = 365 * MILLISECONDS_PER_DAY;

/// The units an interval is told in, largest first.
const UNITS: [(Unit, i64); 5] = [
    (Unit::Year, MILLISECONDS_PER_YEAR),
    (Unit::Day, MILLISECONDS_PER_DAY),
    (Unit::Hour, MILLISECONDS_PER_HOUR),
    (Unit::Minute, MILLISECONDS_PER_MINUTE),
    (Unit::Second, MILLISECONDS_PER_SECOND),
];

/// The prefixes of the binary byte units, from kibi.
const BYTE_PREFIXES: [char; 6] = ['K', 'M', 'G', 'T', 'P', 'E'];

/// A string resource.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Name {
    /// The name of the download service.
    DownloadService,
    /// The action that stops every download.
    StopAll,
    /// The title of the notification of ended downloads.
    DownloadsDone,
    /// The speed, with the speed as its argument.
    Speed,
    /// The speed and the time left, with both as arguments.
    SpeedRemaining,
    /// One download finished, with its title as the argument.
    LineSucceeded,
    /// One download failed, with its title as the argument.
    LineFailed,
    /// Several downloads finished, with their count as the argument.
    AllSucceeded,
    /// Several downloads failed, with their count as the argument.
    AllFailed,
    /// Some finished and some failed, with both counts as arguments.
    Mixed,
    /// No more is known.
    Unknown,
    /// The address is banned.
    IpBanned,
    /// The funds do not cover original images.
    InsufficientFunds,
    /// The image quota is exhausted.
    QuotaExceeded,
    /// What the quota notification explains.
    QuotaExceededText,
}

impl Name {
    /// The name of the resource in the application's string table.
    #[must_use]
    pub const fn resource(self) -> &'static str {
        match self {
            Self::DownloadService => "download_service",
            Self::StopAll => "stat_download_action_stop_all",
            Self::DownloadsDone => "stat_download_done_title",
            Self::Speed => "download_speed_text",
            Self::SpeedRemaining => "download_speed_text_2",
            Self::LineSucceeded => "stat_download_done_line_succeeded",
            Self::LineFailed => "stat_download_done_line_failed",
            Self::AllSucceeded => "stat_download_done_text_succeeded",
            Self::AllFailed => "stat_download_done_text_failed",
            Self::Mixed => "stat_download_done_text_mix",
            Self::Unknown => "error_unknown",
            Self::IpBanned => "error_ip_banned",
            Self::InsufficientFunds => "insufficient_funds",
            Self::QuotaExceeded => "stat_509_alert_title",
            Self::QuotaExceededText => "stat_509_alert_text",
        }
    }
}

/// A unit of time, with a plural resource.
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

impl Unit {
    /// The name of the resource in the application's plural table.
    #[must_use]
    pub const fn resource(self) -> &'static str {
        match self {
            Self::Year => "year",
            Self::Day => "day",
            Self::Hour => "hour",
            Self::Minute => "minute",
            Self::Second => "second",
        }
    }
}

/// An argument of a string resource.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Argument<'a> {
    /// A text, for `%s`.
    Text(&'a str),
    /// A count, for `%d`.
    Count(i64),
}

/// The application's resources in the user's language and locale.
pub trait Resources {
    /// The string of `name` formatted with `arguments`.
    fn string(&mut self, name: Name, arguments: &[Argument<'_>]) -> String;
    /// The plural of `unit` for `quantity`.
    fn quantity(&mut self, unit: Unit, quantity: i32) -> String;
    /// `value` with one decimal, in the user's locale.
    fn decimal(&mut self, value: f64) -> String;
}

/// Renders `text`.
pub fn render(text: &Text, resources: &mut impl Resources) -> String {
    match text {
        Text::DownloadService => resources.string(Name::DownloadService, &[]),
        Text::StopAll => resources.string(Name::StopAll, &[]),
        Text::DownloadsDone => resources.string(Name::DownloadsDone, &[]),
        Text::Speed { bytes_per_second } => {
            let speed = speed(*bytes_per_second, resources);
            resources.string(Name::Speed, &[Argument::Text(&speed)])
        }
        Text::SpeedRemaining {
            bytes_per_second,
            remaining_milliseconds,
        } => {
            let speed = speed(*bytes_per_second, resources);
            let remaining = interval(*remaining_milliseconds, resources);
            resources.string(
                Name::SpeedRemaining,
                &[Argument::Text(&speed), Argument::Text(&remaining)],
            )
        }
        Text::LineSucceeded(title) => {
            resources.string(Name::LineSucceeded, &[Argument::Text(title)])
        }
        Text::LineFailed(title) => resources.string(Name::LineFailed, &[Argument::Text(title)]),
        Text::AllSucceeded(count) => {
            resources.string(Name::AllSucceeded, &[Argument::Count(count_of(*count))])
        }
        Text::AllFailed(count) => {
            resources.string(Name::AllFailed, &[Argument::Count(count_of(*count))])
        }
        Text::Mixed { finished, failed } => resources.string(
            Name::Mixed,
            &[
                Argument::Count(count_of(*finished)),
                Argument::Count(count_of(*failed)),
            ],
        ),
        Text::Unknown => resources.string(Name::Unknown, &[]),
        Text::IpBanned => resources.string(Name::IpBanned, &[]),
        Text::InsufficientFunds => resources.string(Name::InsufficientFunds, &[]),
        Text::QuotaExceeded => resources.string(Name::QuotaExceeded, &[]),
        Text::QuotaExceededText => resources.string(Name::QuotaExceededText, &[]),
        Text::Verbatim(text) => text.clone(),
    }
}

fn count_of(count: usize) -> i64 {
    i64::try_from(count).unwrap_or(i64::MAX)
}

/// A transfer speed: the byte count with a binary prefix, then `/s`.
fn speed(bytes_per_second: i64, resources: &mut impl Resources) -> String {
    format!("{}/s", byte_count(bytes_per_second.max(0), resources))
}

/// `bytes` as `N B`, or with one decimal and the largest binary prefix that
/// keeps the value under 1024.
#[allow(
    clippy::cast_precision_loss,
    reason = "the value is shown with one decimal"
)]
fn byte_count(bytes: i64, resources: &mut impl Resources) -> String {
    let mut prefix = None;
    let mut value = bytes as f64;
    while value >= 1024.0 && prefix.is_none_or(|index| index + 1 < BYTE_PREFIXES.len()) {
        prefix = Some(prefix.map_or(0, |index| index + 1));
        value /= 1024.0;
    }
    match prefix {
        None => format!("{bytes} B"),
        Some(index) => format!("{} {}iB", resources.decimal(value), BYTE_PREFIXES[index]),
    }
}

/// `milliseconds` in the largest unit that fits more than one and a half
/// times, or in seconds.
fn interval(milliseconds: i64, resources: &mut impl Resources) -> String {
    let (unit, quotient) = UNITS
        .iter()
        .find(|(_, size)| milliseconds.saturating_mul(2) > size.saturating_mul(3))
        .map_or_else(
            || (Unit::Second, milliseconds / MILLISECONDS_PER_SECOND),
            |(unit, size)| (*unit, milliseconds / size),
        );
    let plural = resources.quantity(unit, i32::try_from(quotient).unwrap_or(i32::MAX));
    format!("{quotient} {plural}")
}
