use super::*;

/// The exact mathematical floor(x + 1/2) through f64, saturated.
#[allow(
    clippy::cast_possible_truncation,
    reason = "the oracle saturates like the rule"
)]
fn reference_round(value: f32) -> i32 {
    if value.is_nan() {
        0
    } else {
        (f64::from(value) + 0.5).floor() as i32
    }
}

#[test]
fn rounding_matches_the_exact_half_up_floor() {
    let mut samples = vec![
        0.0,
        -0.0,
        0.499_999_97,
        0.5,
        -0.5,
        1.5,
        2.5,
        -2.5,
        -1.5,
        8_388_607.5,
        8_388_608.0,
        16_777_215.0,
        -16_777_215.0,
        2_147_483_520.0,
        2_147_483_648.0,
        -2_147_483_648.0,
        -3e9,
        f32::MAX,
        f32::MIN,
        f32::MIN_POSITIVE,
        1e-45,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ];
    let mut value = -12.0_f32;
    while value <= 12.0 {
        samples.push(value);
        samples.push(value + f32::EPSILON);
        samples.push(value - f32::EPSILON);
        value += 0.25;
    }
    for sample in samples {
        assert_eq!(round_half_up(sample), reference_round(sample), "{sample}");
    }
    assert_eq!(round_half_up(f32::NAN), 0);
}

#[test]
fn rating_buckets_round_the_doubled_rating_half_up() {
    for (rating, bucket) in [
        (0.0, None),
        (0.24, None),
        (0.25, Some(1)),
        (0.5, Some(1)),
        (0.74, Some(1)),
        (0.75, Some(2)),
        (2.25, Some(5)),
        (4.74, Some(9)),
        (4.75, Some(10)),
        (5.0, Some(10)),
        (5.24, Some(10)),
        (5.25, None),
        (-0.25, None),
        (-1.0, None),
        (f32::INFINITY, None),
        (f32::NEG_INFINITY, None),
        (f32::MAX, None),
    ] {
        assert_eq!(rating_bucket(rating), Ok(bucket), "{rating}");
    }
    assert_eq!(rating_bucket(f32::NAN), Err(NotANumber));
    assert!(!NotANumber.to_string().is_empty());
}

#[test]
fn minimum_rating_keeps_the_bits_unless_below_half() {
    for (input, output) in [
        (0.0_f32, 0.5_f32),
        (-0.0, 0.5),
        (0.49, 0.5),
        (f32::NEG_INFINITY, 0.5),
        (0.5, 0.5),
        (3.5, 3.5),
        (f32::INFINITY, f32::INFINITY),
    ] {
        assert_eq!(rating_at_least_half(input).to_bits(), output.to_bits());
    }
    let nan = f32::from_bits(0x7fc0_0001);
    assert_eq!(rating_at_least_half(nan).to_bits(), nan.to_bits());
    let negative_nan = f32::from_bits(0xffc0_0001);
    assert_eq!(
        rating_at_least_half(negative_nan).to_bits(),
        negative_nan.to_bits()
    );
}

fn facts<'a>(hath: bool, res: &'a str, cost: &'a str) -> ArchiveFacts<'a> {
    ArchiveFacts { hath, res, cost }
}

#[test]
fn archive_options_partition_and_label_regular_before_hath() {
    use ArchiveCost::{Free, Server as Cost};
    use ArchiveName::{Original, Resample, Server};
    let items = [
        facts(true, "org", "Free"),
        facts(false, "res", "Free!"),
        facts(true, "1280", "Free!"),
        facts(false, "org", "Free"),
        facts(true, "ORG", "free"),
        facts(false, "", "1,234 GP"),
    ];
    let choice = |source, name, cost| ArchiveChoice { source, name, cost };
    assert_eq!(
        archive_options(&items),
        ArchiveList {
            regular: 3,
            choices: vec![
                choice(1, Resample, Free),
                choice(3, Original, Cost),
                choice(5, Resample, Cost),
                choice(0, Original, Free),
                choice(2, Server, Cost),
                choice(4, Server, Cost),
            ],
        }
    );
    assert_eq!(
        archive_options(&[]),
        ArchiveList {
            regular: 0,
            choices: Vec::new()
        }
    );
}

#[test]
fn sort_flags_round_trip_through_every_field_order_and_group() {
    let fields = [
        (DownloadSortField::GalleryId, 0),
        (DownloadSortField::Title, 1),
        (DownloadSortField::Time, 2),
        (DownloadSortField::Pages, 4),
    ];
    let orders = [
        (DownloadSortOrder::Ascending, 0),
        (DownloadSortOrder::Descending, 1),
    ];
    for (field, field_code) in fields {
        for (order, order_code) in orders {
            for group in [false, true] {
                let sort = DownloadSort {
                    field,
                    order,
                    group,
                };
                let flag = sort.encode();
                assert_eq!(
                    flag,
                    (i32::from(group) << 4) | (field_code << 1) | order_code
                );
                assert_eq!(DownloadSort::decode(flag), sort);
            }
        }
    }
    let time_descending = DownloadSort {
        field: DownloadSortField::Time,
        order: DownloadSortOrder::Descending,
        group: false,
    };
    assert_eq!(time_descending.encode(), 5);
}

#[test]
fn decoding_defaults_unknown_fields_to_time() {
    for flag in (-70..70).chain([i32::MIN, i32::MAX]) {
        let code = (flag & 0xf) >> 1;
        let field = match code {
            0 => DownloadSortField::GalleryId,
            1 => DownloadSortField::Title,
            4 => DownloadSortField::Pages,
            _ => DownloadSortField::Time,
        };
        let order = if flag & 1 == 1 {
            DownloadSortOrder::Descending
        } else {
            DownloadSortOrder::Ascending
        };
        assert_eq!(
            DownloadSort::decode(flag),
            DownloadSort {
                field,
                order,
                group: flag >> 4 == 1
            },
            "{flag}"
        );
    }
}
