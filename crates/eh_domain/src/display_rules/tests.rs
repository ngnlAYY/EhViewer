use super::*;

fn bits(value: f32) -> i32 {
    float_bits(value)
}

/// Exact mathematical floor(x + 1/2) through f64, saturated like the JVM.
#[allow(
    clippy::cast_possible_truncation,
    reason = "oracle mirrors JVM saturation"
)]
fn reference_round(value: f32) -> i32 {
    if value.is_nan() {
        0
    } else {
        (f64::from(value) + 0.5).floor() as i32
    }
}

#[test]
fn java_round_matches_exact_half_up_floor() {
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
        assert_eq!(java_round(sample), reference_round(sample), "{sample}");
    }
    assert_eq!(java_round(f32::NAN), 0);
}

#[test]
fn rating_buckets_use_round_half_up_on_doubled_float() {
    for (rating, bucket) in [
        (0.0, 0),
        (0.24, 0),
        (0.25, 1),
        (0.5, 1),
        (0.74, 1),
        (0.75, 2),
        (2.25, 5),
        (4.74, 9),
        (4.75, 10),
        (5.0, 10),
        (5.24, 10),
        (5.25, 0),
        (-0.25, 0),
        (-1.0, 0),
        (f32::INFINITY, 0),
        (f32::NEG_INFINITY, 0),
        (f32::MAX, 0),
    ] {
        assert_eq!(rating_bucket(rating), Ok(bucket), "{rating}");
        assert_eq!(plan(0, &[bits(rating)]).unwrap(), [bucket]);
    }
    assert_eq!(rating_bucket(f32::NAN), Err(DisplayError::NotANumber));
    assert_eq!(plan(0, &[0x7fc0_0001]), Err(DisplayError::NotANumber));
}

#[test]
fn minimum_rating_keeps_original_bits_unless_below_half() {
    for (input, output) in [
        (bits(0.0), bits(0.5)),
        (bits(-0.0), bits(0.5)),
        (bits(0.49), bits(0.5)),
        (bits(f32::NEG_INFINITY), bits(0.5)),
        (bits(0.5), bits(0.5)),
        (bits(3.5), bits(3.5)),
        (bits(f32::INFINITY), bits(f32::INFINITY)),
        (0x7fc0_0001, 0x7fc0_0001),
        (-0x003f_ffff, -0x003f_ffff),
    ] {
        assert_eq!(plan(1, &[input]).unwrap(), [output]);
    }
}

fn frame(items: &[(i32, &str, &str)]) -> Vec<i32> {
    let mut facts = vec![i32::try_from(items.len()).unwrap()];
    for (hath, res, cost) in items {
        facts.push(*hath);
        for text in [res, cost] {
            let units: Vec<i32> = text.encode_utf16().map(i32::from).collect();
            facts.push(i32::try_from(units.len()).unwrap());
            facts.extend(units);
        }
    }
    facts
}

#[test]
fn archive_options_partition_and_label_like_the_original_list() {
    let items = [
        (1, "org", "Free"),
        (0, "res", "Free!"),
        (1, "1280", "Free!"),
        (0, "org", "Free"),
        (1, "ORG", "free"),
        (0, "", "1,234 GP"),
    ];
    assert_eq!(
        plan(2, &frame(&items)).unwrap(),
        [
            3,
            1,
            NAME_RESAMPLE,
            COST_FREE,
            3,
            NAME_ORIGINAL,
            COST_SERVER,
            5,
            NAME_RESAMPLE,
            COST_SERVER,
            0,
            NAME_ORIGINAL,
            COST_FREE,
            2,
            NAME_SERVER,
            COST_SERVER,
            4,
            NAME_SERVER,
            COST_SERVER,
        ]
    );
    assert_eq!(plan(2, &[0]).unwrap(), [0]);
    assert_eq!(archive_options(&[]), (0, Vec::new()));
}

#[test]
fn sort_flags_round_trip_and_default_unknown_fields() {
    for field in SORT_FIELDS {
        for order in 0..=1 {
            for group in 0..=1 {
                let flag = encode_sort(field, order, group).unwrap();
                assert_eq!(flag, (group << 4) | (field << 1) | order);
                assert_eq!(decode_sort(flag), [field, order, group]);
                assert_eq!(plan(3, &[field, order, group]).unwrap(), [flag]);
            }
        }
    }
    assert_eq!(encode_sort(2, 1, 0), Ok(5));
    for flag in (-70..70).chain([i32::MIN, i32::MAX]) {
        let field = (flag & 0xf) >> 1;
        let expected = [
            if [0, 1, 2, 4].contains(&field) {
                field
            } else {
                2
            },
            flag & 1,
            i32::from(flag >> 4 == 1),
        ];
        assert_eq!(plan(4, &[flag]).unwrap(), expected, "{flag}");
    }
    for (field, order, group) in [(3, 0, 0), (8, 0, 0), (0, 2, 0), (0, 0, 2), (0, -1, 0)] {
        assert_eq!(encode_sort(field, order, group), Err(DisplayError::Input));
    }
}

#[test]
fn malformed_frames_fail_closed() {
    for (operation, facts) in [
        (9, vec![0]),
        (0, vec![]),
        (1, vec![0, 0]),
        (3, vec![0, 0]),
        (4, vec![]),
        (2, vec![]),
        (2, vec![-1]),
        (2, vec![1]),
        (2, vec![1, 0]),
        (2, vec![1, 0, -1]),
        (2, vec![1, 0, 2, 65]),
        (2, vec![1, 0, 0]),
        (2, vec![1, 0, 1, 65_536, 0]),
        (2, vec![1, 2, 0, 0]),
        (2, vec![1, 0, 0, 0, 7]),
        (2, vec![i32::try_from(MAX_FACTS + 1).unwrap()]),
    ] {
        assert_eq!(
            plan(operation, &facts),
            Err(DisplayError::Input),
            "{operation} {facts:?}"
        );
    }
    assert_eq!(plan(2, &vec![0; MAX_FACTS + 1]), Err(DisplayError::Input));
    assert_eq!(DisplayError::Input.message(), "Invalid display rule input");
    assert_eq!(
        DisplayError::NotANumber.message(),
        "Cannot round NaN value."
    );
}
