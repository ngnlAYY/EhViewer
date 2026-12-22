//! Notification texts rendered from the string catalog.

use ehviewer_domain::readable_time::{Unit, short_interval};
use ehviewer_download::notification::Text;
use ehviewer_i18n::{Arg, Catalog, Plural, Str};

/// The prefixes of the binary byte units, from kibi.
const BYTE_PREFIXES: [char; 6] = ['K', 'M', 'G', 'T', 'P', 'E'];

/// Renders `text` in the language of `catalog`.
///
/// # Panics
///
/// Never: the catalog's build refuses a translation whose template does not
/// take the arguments of the base text.
#[must_use]
pub fn render(text: &Text, catalog: Catalog) -> String {
    let plain = |key| catalog.text(key).to_owned();
    let formatted = |key, args: &[Arg<'_>]| {
        catalog
            .format(key, args)
            .expect("every language's template takes the arguments of its text")
    };
    match text {
        Text::DownloadService => plain(Str::DownloadService),
        Text::StopAll => plain(Str::StatDownloadActionStopAll),
        Text::DownloadsDone => plain(Str::StatDownloadDoneTitle),
        Text::Speed { bytes_per_second } => formatted(
            Str::DownloadSpeedText,
            &[Arg::Text(&speed(*bytes_per_second, catalog))],
        ),
        Text::SpeedRemaining {
            bytes_per_second,
            remaining_milliseconds,
        } => formatted(
            Str::DownloadSpeedText2,
            &[
                Arg::Text(&speed(*bytes_per_second, catalog)),
                Arg::Text(&interval(*remaining_milliseconds, catalog)),
            ],
        ),
        Text::LineSucceeded(title) => {
            formatted(Str::StatDownloadDoneLineSucceeded, &[Arg::Text(title)])
        }
        Text::LineFailed(title) => formatted(Str::StatDownloadDoneLineFailed, &[Arg::Text(title)]),
        Text::AllSucceeded(count) => {
            formatted(Str::StatDownloadDoneTextSucceeded, &[number(*count)])
        }
        Text::AllFailed(count) => formatted(Str::StatDownloadDoneTextFailed, &[number(*count)]),
        Text::Mixed { finished, failed } => formatted(
            Str::StatDownloadDoneTextMix,
            &[number(*finished), number(*failed)],
        ),
        Text::Unknown => plain(Str::ErrorUnknown),
        Text::IpBanned => plain(Str::ErrorIpBanned),
        Text::InsufficientFunds => plain(Str::InsufficientFunds),
        Text::QuotaExceeded => plain(Str::Stat509AlertTitle),
        Text::QuotaExceededText => plain(Str::Stat509AlertText),
        Text::Verbatim(text) => text.clone(),
    }
}

fn number(count: usize) -> Arg<'static> {
    Arg::Int(i64::try_from(count).unwrap_or(i64::MAX))
}

/// A transfer speed: the byte count with a binary prefix, then `/s`.
fn speed(bytes_per_second: i64, catalog: Catalog) -> String {
    format!("{}/s", byte_count(bytes_per_second.max(0), catalog))
}

/// `bytes` as `N B`, or with one decimal and the largest binary prefix that
/// keeps the value under 1024.
#[allow(
    clippy::cast_precision_loss,
    reason = "the value is shown with one decimal"
)]
fn byte_count(bytes: i64, catalog: Catalog) -> String {
    let mut prefix = None;
    let mut value = bytes as f64;
    while value >= 1024.0 && prefix.is_none_or(|index| index + 1 < BYTE_PREFIXES.len()) {
        prefix = Some(prefix.map_or(0, |index| index + 1));
        value /= 1024.0;
    }
    match prefix {
        None => format!("{bytes} B"),
        Some(index) => format!("{} {}iB", catalog.one_decimal(value), BYTE_PREFIXES[index]),
    }
}

/// `milliseconds` in the unit [`short_interval`] picks.
fn interval(milliseconds: i64, catalog: Catalog) -> String {
    let interval = short_interval(milliseconds);
    let unit = match interval.unit {
        Unit::Year => Plural::Year,
        Unit::Day => Plural::Day,
        Unit::Hour => Plural::Hour,
        Unit::Minute => Plural::Minute,
        Unit::Second => Plural::Second,
    };
    let name = catalog.plural_text(unit, interval.count.unsigned_abs());
    format!("{} {name}", interval.count)
}
