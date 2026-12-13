//! Ktor's cookie dates: `String.fromCookieToGmtDate()` (the RFC 6265 parser,
//! then the HTTP date formats) and `GMTDate.toHttpDate()`.

use super::codec::trim;

const WEEK_DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
/// `HTTP_DATE_FORMATS`, tried in order by `fromHttpToGmtDate`.
const HTTP_DATE_FORMATS: [&str; 11] = [
    "***, dd MMM YYYY hh:mm:ss zzz",
    "****, dd-MMM-YYYY hh:mm:ss zzz",
    "*** MMM d hh:mm:ss YYYY",
    "***, dd-MMM-YYYY hh:mm:ss zzz",
    "***, dd-MMM-YYYY hh-mm-ss zzz",
    "***, dd MMM YYYY hh:mm:ss zzz",
    "*** dd-MMM-YYYY hh:mm:ss zzz",
    "*** dd MMM YYYY hh:mm:ss zzz",
    "*** dd-MMM-YYYY hh-mm-ss zzz",
    "***,dd-MMM-YYYY hh:mm:ss zzz",
    "*** MMM d YYYY hh:mm:ss zzz",
];

/// Day number of 15 October 1582, the default cutover of `GregorianCalendar`;
/// day 1 is 1 January of year 1 in the proleptic Gregorian calendar.
const GREGORIAN_CUTOVER: i64 = 577_736;
/// Day number of 1 January 1970.
const EPOCH_OFFSET: i64 = 719_163;
const DAY_MILLIS: i64 = 86_400_000;

/// `io.ktor.util.date.GMTDate`, as far as `toHttpDate` reads it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GmtDate {
    seconds: i64,
    minutes: i64,
    hours: i64,
    /// 0 is Monday, as `WeekDay` orders it.
    day_of_week: usize,
    day_of_month: i64,
    /// 0 is January.
    month: usize,
    year: i64,
}

impl GmtDate {
    /// `GMTDate(seconds, minutes, hours, dayOfMonth, month, year)`: a lenient GMT
    /// `GregorianCalendar` takes the fields, so out-of-range values roll over.
    ///
    /// As in `GregorianCalendar.computeTime`, a year before 1582 is Julian, and a
    /// later one is Gregorian unless that lands before the cutover. The
    /// millisecond count wraps as a Java `long` does, which only the HTTP date
    /// fallback's unbounded years reach.
    fn from_fields(fields: [i32; 5], month: usize) -> Self {
        let [seconds, minutes, hours, day, year] = fields.map(i64::from);
        let month = i64::try_from(month).unwrap_or(0) + 1;
        let time = ((hours * 60 + minutes) * 60 + seconds) * 1_000;
        let carried = time.div_euclid(DAY_MILLIS);
        let julian = carried + julian_month_start(year, month) + day - 1;
        let fixed = if year < 1582 {
            julian
        } else {
            let gregorian = carried + days_from_civil(year, month) + EPOCH_OFFSET + day - 1;
            if gregorian >= GREGORIAN_CUTOVER {
                gregorian
            } else {
                julian
            }
        };
        let millis = (fixed - EPOCH_OFFSET)
            .wrapping_mul(DAY_MILLIS)
            .wrapping_add(time.rem_euclid(DAY_MILLIS));
        Self::from_millis(millis)
    }

    /// The fields `GregorianCalendar.computeFields` gives a GMT instant: Julian
    /// before the cutover, and the year of its era.
    fn from_millis(millis: i64) -> Self {
        let fixed = millis.div_euclid(DAY_MILLIS) + EPOCH_OFFSET;
        let second_of_day = millis.rem_euclid(DAY_MILLIS) / 1_000;
        let (year, month, day_of_month) = if fixed >= GREGORIAN_CUTOVER {
            civil_from_days(fixed - EPOCH_OFFSET)
        } else {
            julian_from_fixed(fixed)
        };
        Self {
            seconds: second_of_day % 60,
            minutes: second_of_day / 60 % 60,
            hours: second_of_day / 3_600,
            // Day 1 was a Monday, index 0.
            day_of_week: usize::try_from((fixed.rem_euclid(7) + 6) % 7).unwrap_or(0),
            day_of_month,
            month: usize::try_from(month - 1).unwrap_or(0),
            year: if year <= 0 { 1 - year } else { year },
        }
    }

    /// `GMTDate.toHttpDate()`, for example `Sun, 06 Nov 1994 08:49:37 GMT`.
    #[must_use]
    pub fn to_http_date(&self) -> String {
        format!(
            "{}, {} {} {} {}:{}:{} GMT",
            WEEK_DAYS[self.day_of_week],
            pad(self.day_of_month, 2),
            MONTHS[self.month],
            pad(self.year, 4),
            pad(self.hours, 2),
            pad(self.minutes, 2),
            pad(self.seconds, 2),
        )
    }
}

/// Kotlin's `toString().padStart(width, '0')`.
fn pad(value: i64, width: usize) -> String {
    let text = value.to_string();
    format!("{}{text}", "0".repeat(width.saturating_sub(text.len())))
}

/// Days from 1 January 1970 to the first day of `month` (1 to 12) of `year`.
fn days_from_civil(year: i64, month: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let shifted = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted + 2) / 5;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// `JulianCalendar.getFixedDate` for the first day of `month` (1 to 12) of
/// `year`, where year 0 is 1 BC.
fn julian_month_start(year: i64, month: i64) -> i64 {
    let leap_correction = match month {
        1 | 2 => 0,
        _ if year.rem_euclid(4) == 0 => 1,
        _ => 2,
    };
    -2 + 365 * (year - 1) + (year - 1).div_euclid(4) + (367 * month - 362) / 12 + 1
        - leap_correction
}

/// `JulianCalendar.getCalendarDateFromFixedDate`: the year (0 is 1 BC), month
/// (1 to 12) and day of month.
fn julian_from_fixed(fixed: i64) -> (i64, i64, i64) {
    let year = (4 * (fixed + 1) + 1_464).div_euclid(1_461);
    let mut prior_days = fixed - julian_month_start(year, 1);
    if fixed >= julian_month_start(year, 3) {
        prior_days += if year.rem_euclid(4) == 0 { 1 } else { 2 };
    }
    let month = (12 * prior_days + 373).div_euclid(367);
    (year, month, fixed - julian_month_start(year, month) + 1)
}

/// The year, month (1 to 12) and day of month of a day counted from 1970.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// `String.fromCookieToGmtDate()`, as `parseServerSetCookieHeader` uses it:
/// `None` where Ktor's `runCatching` yields `null`.
///
/// Ktor's RFC 6265 lexer never moves past a character above U+00FF (it is
/// neither a delimiter nor a non-delimiter), so such a date never returns
/// there. Here it is `None`, as every other unparseable date is.
#[must_use]
pub fn from_cookie_to_gmt_date(value: &str) -> Option<GmtDate> {
    let text = trim(value);
    if text.chars().any(|c| u32::from(c) > 0xff) {
        return None;
    }
    let chars: Vec<char> = text.chars().collect();
    cookie_date(&chars).or_else(|| {
        HTTP_DATE_FORMATS
            .iter()
            .find_map(|pattern| http_date(pattern, &chars))
    })
}

/// RFC 6265 `delimiter`. Every other character up to U+00FF is a
/// non-delimiter.
fn is_delimiter(c: char) -> bool {
    matches!(c, '\t' | ' '..='/' | ';'..='@' | '['..='`' | '{'..='~')
}

#[derive(Default)]
struct CookieFields {
    time: Option<[i32; 3]>,
    day: Option<i32>,
    month: Option<usize>,
    year: Option<i32>,
}

/// `CookieDateParser.parse`; `None` for `InvalidCookieDateException`.
fn cookie_date(chars: &[char]) -> Option<GmtDate> {
    let mut fields = CookieFields::default();
    let mut index = 0;
    while index < chars.len() && is_delimiter(chars[index]) {
        index += 1;
    }
    while index < chars.len() {
        let start = index;
        while index < chars.len() && !is_delimiter(chars[index]) {
            index += 1;
        }
        handle_token(&mut fields, &chars[start..index]);
        while index < chars.len() && is_delimiter(chars[index]) {
            index += 1;
        }
    }
    let year = match fields.year? {
        year @ 70..=99 => year + 1900,
        year @ 0..=69 => year + 2000,
        year => year,
    };
    let [hours, minutes, seconds] = fields.time?;
    let day = fields.day?;
    let month = fields.month?;
    let valid =
        (1..=31).contains(&day) && year >= 1601 && hours <= 23 && minutes <= 59 && seconds <= 59;
    valid.then(|| GmtDate::from_fields([seconds, minutes, hours, day, year], month))
}

/// `CookieDateBuilder.handleToken`: the first rule the token matches sets
/// its field.
fn handle_token(fields: &mut CookieFields, token: &[char]) {
    if fields.time.is_none()
        && let Some(time) = parse_time(token)
    {
        fields.time = Some(time);
        return;
    }
    if fields.day.is_none()
        && let Some((day, _)) = digits(token, 0, 1, 2)
    {
        fields.day = Some(day);
        return;
    }
    if fields.month.is_none()
        && let Some(month) = parse_month(token)
    {
        fields.month = Some(month);
        return;
    }
    if fields.year.is_none()
        && let Some((year, _)) = digits(token, 0, 2, 4)
    {
        fields.year = Some(year);
    }
}

/// At least `min` and at most `max` ASCII digits from `start`: the value and
/// the index after them. Whatever follows is not checked, as in Ktor.
fn digits(token: &[char], start: usize, min: usize, max: usize) -> Option<(i32, usize)> {
    let count = token[start.min(token.len())..]
        .iter()
        .take(max)
        .take_while(|c| c.is_ascii_digit())
        .count();
    if count < min {
        return None;
    }
    let value = token[start..start + count].iter().fold(0, |value, c| {
        value * 10 + c.to_digit(10).map_or(0, u32::cast_signed)
    });
    Some((value, start + count))
}

/// The `time` rule: `h:m:s` with one or two digits each.
fn parse_time(token: &[char]) -> Option<[i32; 3]> {
    let (hours, index) = digits(token, 0, 1, 2)?;
    let index = colon(token, index)?;
    let (minutes, index) = digits(token, index, 1, 2)?;
    let index = colon(token, index)?;
    let (seconds, _) = digits(token, index, 1, 2)?;
    Some([hours, minutes, seconds])
}

fn colon(token: &[char], index: usize) -> Option<usize> {
    (token.get(index) == Some(&':')).then_some(index + 1)
}

/// The `month` rule: a month's three letters, ignoring case, then anything.
fn parse_month(token: &[char]) -> Option<usize> {
    if token.len() < 3 {
        return None;
    }
    let prefix: String = token[..3].iter().collect();
    MONTHS
        .iter()
        .position(|month| month.eq_ignore_ascii_case(&prefix))
}

#[derive(Default)]
struct HttpFields {
    seconds: Option<i32>,
    minutes: Option<i32>,
    hours: Option<i32>,
    day: Option<i32>,
    month: Option<usize>,
    year: Option<i32>,
}

/// `GMTDateParser(pattern).parse(text)`; `None` for `InvalidDateStringException`.
///
/// Chunks are cut at the pattern's positions. Every pattern's last field
/// follows a single space, which the trimmed text cannot end with, so the last
/// chunk is never empty (Ktor skips an empty one) and a pattern that matches
/// sets every field.
fn http_date(pattern: &str, chars: &[char]) -> Option<GmtDate> {
    let pattern: Vec<char> = pattern.chars().collect();
    let mut fields = HttpFields::default();
    let mut start = 0;
    let mut current = pattern[0];
    let mut chunk_start = 0;
    for (index, &kind) in pattern.iter().enumerate().skip(1) {
        if kind == current {
            continue;
        }
        let chunk_end = chunk_start + index - start;
        http_token(&mut fields, current, chars.get(chunk_start..chunk_end)?)?;
        chunk_start = chunk_end;
        start = index;
        current = kind;
    }
    http_token(&mut fields, current, &chars[chunk_start..])?;
    Some(GmtDate::from_fields(
        [
            fields.seconds?,
            fields.minutes?,
            fields.hours?,
            fields.day?,
            fields.year?,
        ],
        fields.month?,
    ))
}

/// `GMTDateParser.handleToken`.
fn http_token(fields: &mut HttpFields, kind: char, chunk: &[char]) -> Option<()> {
    let text: String = chunk.iter().collect();
    // Kotlin's `toInt()` is `Integer.parseInt`; below U+0100 its digits are ASCII.
    let number = || text.parse::<i32>().ok();
    match kind {
        's' => fields.seconds = Some(number()?),
        'm' => fields.minutes = Some(number()?),
        'h' => fields.hours = Some(number()?),
        'd' => fields.day = Some(number()?),
        'Y' => fields.year = Some(number()?),
        'M' => fields.month = Some(MONTHS.iter().position(|month| *month == text)?),
        'z' => (text == "GMT").then_some(())?,
        '*' => {}
        literal => chunk.iter().all(|&c| c == literal).then_some(())?,
    }
    Some(())
}

#[cfg(test)]
mod tests;
