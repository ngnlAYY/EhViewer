use crate::Error;
use ehviewer_domain::contracts::GalleryRating;

use super::{INVALID_RESPONSE, parse};

const RESPONSE: &str = include_str!("../../../../test_data/gallery_rate.json");
#[test]
fn parses_the_offline_fixture_and_ignores_unknown_fields() {
    assert_eq!(
        parse(RESPONSE).expect("checked-in gallery-rating JSON should parse"),
        GalleryRating {
            rating: 4.75,
            rating_count: 128,
        }
    );
}

#[test]
fn preserves_finite_float_and_signed_count_boundaries_without_domain_validation() {
    let cases = [
        ("-0.0", i32::MIN, (-0.0_f32).to_bits()),
        ("-123.5", -1, (-123.5_f32).to_bits()),
        ("0", 0, 0_f32.to_bits()),
        ("5", i32::MAX, 5_f32.to_bits()),
        ("16777217", 7, 16_777_216_f32.to_bits()),
    ];
    for (source_rating, source_count, expected_bits) in cases {
        let input = format!(r#"{{"rating_avg":{source_rating},"rating_cnt":{source_count}}}"#);
        let parsed = parse(&input).expect("rating should parse");
        assert_eq!(parsed.rating.to_bits(), expected_bits);
        assert_eq!(parsed.rating_count, source_count);
    }
}

#[test]
fn accepts_quoted_numeric_fields() {
    assert_eq!(
        parse(r#"{"rating_avg":"4.5","rating_cnt":"-7"}"#)
            .expect("quoted numeric fields should parse"),
        GalleryRating {
            rating: 4.5,
            rating_count: -7,
        }
    );
}

#[test]
fn duplicate_fields_use_the_last_value_and_unrelated_errors_are_ignored() {
    let input = r#"{"rating_avg":1.0,"rating_cnt":1,"error":"ignored secret","rating_avg":4.25,"rating_cnt":2}"#;
    assert_eq!(
        parse(input).expect("last duplicate values should win"),
        GalleryRating {
            rating: 4.25,
            rating_count: 2,
        }
    );
}

#[test]
fn rejects_every_invalid_shape_with_one_body_free_error() {
    let secret = "sensitive-gallery-token";
    let inputs = [
        String::new(),
        "null".to_owned(),
        "[]".to_owned(),
        "{}".to_owned(),
        r#"{"rating_avg":null,"rating_cnt":1}"#.to_owned(),
        r#"{"rating_avg":"not-a-number","rating_cnt":1}"#.to_owned(),
        r#"{"rating_avg":1e39,"rating_cnt":1}"#.to_owned(),
        r#"{"rating_avg":4.5,"rating_cnt":null}"#.to_owned(),
        r#"{"rating_avg":4.5,"rating_cnt":1.5}"#.to_owned(),
        r#"{"rating_avg":4.5,"rating_cnt":"1.5"}"#.to_owned(),
        r#"{"rating_avg":4.5,"rating_cnt":"2147483648"}"#.to_owned(),
        r#"{"rating_avg":4.5,"rating_cnt":2147483648}"#.to_owned(),
        r#"{"rating_avg":4.5,"rating_cnt":-2147483649}"#.to_owned(),
        format!(r#"{{"error":"{secret}"}}"#),
    ];
    for input in inputs {
        let error = parse(&input).expect_err("invalid gallery rating should fail");
        assert_eq!(error, Error::Invalid(INVALID_RESPONSE.to_owned()));
        assert!(!error.to_string().contains(secret));
    }
}
