use super::*;

const NOW: i64 = 1_700_000_000_000;

fn utc(millis: i64) -> Local {
    Local {
        millis,
        offset_seconds: 0,
    }
}

fn ago(diff: i64) -> TimeAgo {
    time_ago(utc(NOW), utc(NOW - diff))
}

#[test]
fn recent_times_count_minutes_hours_and_days() {
    assert_eq!(ago(-1), TimeAgo::FromFuture);
    assert_eq!(time_ago(utc(NOW), utc(0)), TimeAgo::FromFuture);
    assert_eq!(ago(59_999), TimeAgo::JustNow);
    assert_eq!(ago(MINUTE), TimeAgo::MinutesAgo(1));
    assert_eq!(ago(2 * MINUTE), TimeAgo::MinutesAgo(2));
    assert_eq!(ago(50 * MINUTE - 1), TimeAgo::MinutesAgo(49));
    assert_eq!(ago(50 * MINUTE), TimeAgo::HoursAgo(1));
    assert_eq!(ago(90 * MINUTE), TimeAgo::HoursAgo(1));
    assert_eq!(ago(5 * HOUR), TimeAgo::HoursAgo(5));
    assert_eq!(ago(DAY - 1), TimeAgo::HoursAgo(23));
    assert_eq!(ago(DAY), TimeAgo::Yesterday);
    assert_eq!(ago(2 * DAY - 1), TimeAgo::Yesterday);
    assert_eq!(ago(2 * DAY), TimeAgo::DaysAgo(2));
    assert_eq!(ago(WEEK - 1), TimeAgo::DaysAgo(6));
}

#[test]
fn an_older_time_is_a_date_with_its_year_when_it_is_not_this_year() {
    let date = Date {
        year: 2023,
        month: 11,
        day: 7,
    };
    assert_eq!(
        ago(7 * DAY),
        TimeAgo::Dated {
            date,
            with_year: false
        }
    );
    let earlier = time_ago(utc(NOW), utc(1_600_000_000_000));
    assert_eq!(
        earlier,
        TimeAgo::Dated {
            date: Date {
                year: 2020,
                month: 9,
                day: 13
            },
            with_year: true
        }
    );
}

#[test]
fn the_date_is_the_local_date_of_each_instant() {
    let local = Local {
        millis: 1_700_000_000_000,
        offset_seconds: 8 * 3600,
    };
    assert_eq!(
        local.date(),
        Date {
            year: 2023,
            month: 11,
            day: 15
        }
    );
    assert_eq!(utc(-1).date().year, 1969);
}

#[test]
fn dates_read_in_english_and_chinese() {
    let date = Date {
        year: 2023,
        month: 3,
        day: 5,
    };
    assert_eq!(date.display(false, false), "Mar 5");
    assert_eq!(date.display(true, false), "Mar 5, 2023");
    assert_eq!(date.display(false, true), "3月5日");
    assert_eq!(date.display(true, true), "2023年3月5日");
}

#[test]
fn civil_dates_follow_the_gregorian_calendar() {
    let date = |days| {
        let Date { year, month, day } = civil_date(days);
        (year, month, day)
    };
    assert_eq!(date(0), (1970, 1, 1));
    assert_eq!(date(19_782), (2024, 2, 29));
    assert_eq!(date(-1), (1969, 12, 31));
}

#[test]
fn a_span_takes_the_largest_unit_it_exceeds_one_and_a_half_times() {
    let interval = |millis| {
        let Interval { count, unit } = short_interval(millis);
        (count, unit)
    };
    assert_eq!(interval(3 * YEAR), (3, Unit::Year));
    assert_eq!(interval(YEAR + YEAR / 2), (547, Unit::Day));
    assert_eq!(interval(2 * DAY), (2, Unit::Day));
    assert_eq!(interval(2 * HOUR), (2, Unit::Hour));
    assert_eq!(interval(100 * SECOND), (1, Unit::Minute));
    assert_eq!(interval(89 * SECOND), (89, Unit::Second));
    assert_eq!(interval(0), (0, Unit::Second));
    assert_eq!(interval(-5 * SECOND), (-5, Unit::Second));
}

#[test]
fn the_quantity_is_the_low_bits_of_the_count() {
    let interval = Interval {
        count: (1 << 32) + 3,
        unit: Unit::Second,
    };
    assert_eq!(interval.quantity(), 3);
}
