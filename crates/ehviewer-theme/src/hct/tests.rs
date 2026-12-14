use super::conditions::Conditions;
use super::float::{max, round, sanitize_degrees, signum};
use super::planes::CRITICAL_PLANES;
use super::solver::{LINRGB_FROM_SCALED_DISCOUNT, SCALED_DISCOUNT_FROM_LINRGB};
use super::{Hct, TonalPalette};

/// The recorded calls of the compiled classes: `parity/materialkolor`.
const CASES: &str = include_str!("../../test_data/materialkolor-cases.tsv");

fn records(kind: &str) -> impl Iterator<Item = Vec<&'static str>> {
    CASES
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .filter(move |fields| fields[0] == kind)
}

fn argb(hex: &str) -> u32 {
    u32::from_str_radix(hex, 16).unwrap()
}

fn double(hex: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(hex, 16).unwrap())
}

fn bits(values: impl IntoIterator<Item = f64>) -> Vec<u64> {
    values.into_iter().map(f64::to_bits).collect()
}

fn recorded(list: &str) -> Vec<u64> {
    list.split(',')
        .map(|hex| u64::from_str_radix(hex, 16).unwrap())
        .collect()
}

#[test]
fn the_case_file_records_every_kind() {
    let counts = [
        "viewing_conditions",
        "table",
        "hct",
        "solve",
        "palette",
        "palette_argb",
    ]
    .map(|kind| records(kind).count());
    assert_eq!(counts[..2], [1, 3]);
    assert!(counts[2] > 300 && counts[3] > 2000 && counts[4] >= 10 && counts[5] >= 7);
}

#[test]
fn the_standard_viewing_conditions_match_the_compiled_ones() {
    let record = records("viewing_conditions").next().unwrap();
    let c = Conditions::standard();
    let expected = [
        c.n, c.aw, c.nbb, c.ncb, c.c, c.nc, c.rgb_d[0], c.rgb_d[1], c.rgb_d[2], c.fl, c.fl_root,
        c.z,
    ];
    assert_eq!(
        bits(expected),
        bits(record[1..].iter().map(|hex| double(hex)))
    );
}

#[test]
fn the_constant_tables_match_the_compiled_ones() {
    let flatten = |matrix: [[f64; 3]; 3]| bits(matrix.into_iter().flatten());
    for record in records("table") {
        let expected = match record[1] {
            "critical_planes" => bits(CRITICAL_PLANES),
            "scaled_discount_from_linrgb" => flatten(SCALED_DISCOUNT_FROM_LINRGB),
            "linrgb_from_scaled_discount" => flatten(LINRGB_FROM_SCALED_DISCOUNT),
            other => panic!("unknown table {other}"),
        };
        assert_eq!(expected, recorded(record[2]), "{}", record[1]);
    }
}

/// The distance of two finite doubles of the same sign in units in the last place.
fn ulps(a: f64, b: f64) -> u64 {
    a.to_bits().abs_diff(b.to_bits())
}

#[test]
fn hct_from_a_color_matches_the_compiled_class() {
    let mut worst = 0;
    for record in records("hct") {
        let color = argb(record[1]);
        let hct = Hct::from_argb(color);
        assert_eq!(hct.argb(), color);
        let [hue, chroma, tone] = [2, 3, 4].map(|index| double(record[index]));
        // The tone is exact; the hue and chroma go through `pow`, `sin` and
        // `cos`, whose last bits differ between the JVM's and this platform's
        // `libm`.
        assert_eq!(hct.tone().to_bits(), tone.to_bits(), "{}", record[1]);
        worst = worst
            .max(ulps(hct.hue(), hue))
            .max(ulps(hct.chroma(), chroma));
    }
    assert!(worst <= 8, "{worst} ulps");
}

#[test]
fn the_solver_matches_the_compiled_class_bit_for_bit() {
    for record in records("solve") {
        let [hue, chroma, tone] = [1, 2, 3].map(|index| double(record[index]));
        assert_eq!(
            Hct::solve(hue, chroma, tone),
            argb(record[4]),
            "{hue} {chroma} {tone}"
        );
    }
}

#[test]
fn tonal_palettes_match_the_compiled_class() {
    for record in records("palette") {
        let (hue, chroma) = record[1].split_once(',').unwrap();
        let palette = TonalPalette::new(double(hue), double(chroma));
        for (tone, expected) in record[2].split(',').enumerate() {
            #[allow(clippy::cast_precision_loss, reason = "tones are 0..=100")]
            let color = palette.argb(tone as f64);
            assert_eq!(
                color & 0x00FF_FFFF,
                argb(expected),
                "{} tone {tone}",
                record[1]
            );
        }
    }
    for record in records("palette_argb") {
        let palette = TonalPalette::from_argb(argb(record[1]));
        for (tone, expected) in record[2].split(',').enumerate() {
            #[allow(clippy::cast_precision_loss, reason = "tones are 0..=100")]
            let color = palette.argb(tone as f64);
            assert_eq!(
                color & 0x00FF_FFFF,
                argb(expected),
                "{} tone {tone}",
                record[1]
            );
        }
    }
}

#[test]
fn colors_ignore_their_alpha_byte() {
    let opaque = Hct::from_argb(0xFF33_66CC);
    let translucent = Hct::from_argb(0x8033_66CC);
    assert_eq!(
        [opaque.hue(), opaque.chroma(), opaque.tone()].map(f64::to_bits),
        [translucent.hue(), translucent.chroma(), translucent.tone()].map(f64::to_bits)
    );
}

#[test]
#[allow(clippy::float_cmp, reason = "the helpers return exact values")]
fn java_semantics_for_nan_signed_zero_and_ties() {
    assert!(max(f64::NAN, 1.0).is_nan() && max(1.0, f64::NAN).is_nan());
    assert!(max(-0.0, 0.0).is_sign_positive() && max(0.0, -0.0).is_sign_positive());
    assert_eq!(max(1.0, 2.0), 2.0);
    assert_eq!(max(3.0, 2.0), 3.0);
    assert_eq!(
        [0.5, 1.5, 2.5, -0.5, -1.5].map(round),
        [0.0, 2.0, 2.0, -0.0, -2.0]
    );
    assert_eq!(
        [-3.0, 0.0, 4.0, f64::NAN].map(signum),
        [-1.0, 0.0, 1.0, 1.0]
    );
    assert_eq!(
        [-30.0, 0.0, 725.5, 360.0].map(sanitize_degrees),
        [330.0, 0.0, 5.5, 0.0]
    );
    assert!(sanitize_degrees(f64::NAN).is_nan());
}
