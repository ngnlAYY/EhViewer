use super::float::{atan2, cos, ln, max, pow, round, sign, sin, sqrt};
use super::frame::Frame;
use super::planes::CRITICAL_PLANES;
use super::solver::{self, LINRGB_FROM_SCALED_DISCOUNT, SCALED_DISCOUNT_FROM_LINRGB};
use super::{Cam, argb_from_hue_chroma_lstar, argb_from_lstar, set_luminance};

/// The recorded calls of the compiled classes: `parity/material3-cam`.
const CASES: &str = include_str!("../../test_data/cam-cases.tsv");

fn records(kind: &str) -> impl Iterator<Item = Vec<&'static str>> {
    CASES
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .filter(move |fields| fields[0] == kind)
}

fn argb(hex: &str) -> u32 {
    u32::from_str_radix(hex, 16).unwrap()
}

fn single(hex: &str) -> f32 {
    f32::from_bits(argb(hex))
}

fn double(hex: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(hex, 16).unwrap())
}

fn doubles(list: &str) -> Vec<u64> {
    list.split(',')
        .map(|hex| u64::from_str_radix(hex, 16).unwrap())
        .collect()
}

fn bits(values: impl IntoIterator<Item = f64>) -> Vec<u64> {
    values.into_iter().map(f64::to_bits).collect()
}

#[test]
fn the_case_file_records_every_kind() {
    let counts: Vec<_> = [
        "frame",
        "table",
        "cam",
        "xyz",
        "y_from_lstar",
        "argb_from_lstar",
        "set_luminance",
        "get_int",
        "solve",
    ]
    .map(|kind| records(kind).count())
    .into();
    assert_eq!(counts[..2], [1, 3]);
    assert!(counts[2..].iter().all(|&count| count >= 17));
    assert!(counts.iter().sum::<usize>() > 12_000);
}

#[test]
fn the_standard_frame_matches_the_compiled_one() {
    let recorded = records("frame").next().unwrap();
    let frame = Frame::standard();
    let fields = [
        frame.n,
        frame.aw,
        frame.nbb,
        frame.ncb,
        frame.c,
        frame.nc,
        frame.rgb_d[0],
        frame.rgb_d[1],
        frame.rgb_d[2],
        frame.fl,
        frame.fl_root,
        frame.z,
    ];
    assert_eq!(recorded.len(), fields.len() + 1);
    for (hex, value) in recorded[1..].iter().zip(fields) {
        assert_eq!(value.to_bits(), argb(hex));
    }
}

#[test]
fn the_solver_tables_match_the_compiled_ones() {
    let tables: Vec<_> = records("table").collect();
    assert_eq!(tables[0][1], "critical_planes");
    assert_eq!(doubles(tables[0][2]), bits(CRITICAL_PLANES));
    assert_eq!(tables[1][1], "scaled_discount_from_linrgb");
    assert_eq!(
        doubles(tables[1][2]),
        bits(SCALED_DISCOUNT_FROM_LINRGB.into_iter().flatten())
    );
    assert_eq!(tables[2][1], "linrgb_from_scaled_discount");
    assert_eq!(
        doubles(tables[2][2]),
        bits(LINRGB_FROM_SCALED_DISCOUNT.into_iter().flatten())
    );
}

#[test]
fn colors_become_the_recorded_appearance() {
    for record in records("cam") {
        let cam = Cam::from_argb(argb(record[1]));
        let fields = [
            cam.hue, cam.chroma, cam.j, cam.m, cam.s, cam.jstar, cam.astar, cam.bstar,
        ];
        let expected: Vec<_> = record[2..].iter().map(|hex| argb(hex)).collect();
        let actual: Vec<_> = fields.iter().map(|value| value.to_bits()).collect();
        assert_eq!(actual, expected, "cam of {}", record[1]);
    }
}

#[test]
fn colors_become_the_recorded_xyz() {
    for record in records("xyz") {
        let xyz = super::convert::xyz_from_argb(argb(record[1]));
        let expected: Vec<_> = record[2..].iter().map(|hex| argb(hex)).collect();
        let actual: Vec<_> = xyz.iter().map(|value| value.to_bits()).collect();
        assert_eq!(actual, expected, "xyz of {}", record[1]);
    }
}

#[test]
fn luminance_and_gray_conversions_match_the_recorded_values() {
    for record in records("y_from_lstar") {
        let y = super::convert::y_from_lstar(double(record[1]));
        assert_eq!(
            y.to_bits(),
            double(record[2]).to_bits(),
            "Y of {}",
            record[1]
        );
    }
    for record in records("argb_from_lstar") {
        assert_eq!(
            argb_from_lstar(double(record[1])),
            argb(record[2]),
            "gray of {}",
            record[1]
        );
    }
}

#[test]
fn set_luminance_matches_the_recorded_colors() {
    for record in records("set_luminance") {
        assert_eq!(
            set_luminance(argb(record[1]), single(record[2])),
            argb(record[3]),
            "{} at {}",
            record[1],
            record[2]
        );
    }
}

#[test]
fn hue_chroma_and_lstar_match_the_recorded_colors() {
    for record in records("get_int") {
        assert_eq!(
            argb_from_hue_chroma_lstar(single(record[1]), single(record[2]), single(record[3])),
            argb(record[4]),
            "hct {} {} {}",
            record[1],
            record[2],
            record[3]
        );
    }
}

#[test]
fn the_solver_matches_the_recorded_colors() {
    for record in records("solve") {
        assert_eq!(
            solver::solve_to_argb(double(record[1]), double(record[2]), double(record[3])),
            argb(record[4]),
            "solve {} {} {}",
            record[1],
            record[2],
            record[3]
        );
    }
}

#[test]
fn set_luminance_keeps_grays_gray_and_the_result_opaque() {
    let gray = set_luminance(0x0080_8080, 50.0);
    let [alpha, red, green, blue] = gray.to_be_bytes();
    assert_eq!(alpha, 0xFF);
    assert_eq!(red, green);
    assert_eq!(green, blue);
    assert_eq!(set_luminance(0xFF12_3456, 0.0), 0xFF00_0000);
    assert_eq!(set_luminance(0xFF12_3456, 100.0), 0xFFFF_FFFF);
}

#[test]
fn set_luminance_hits_the_requested_lightness() {
    let [_, red, ..] = set_luminance(0xFF67_50A4, 40.0).to_be_bytes();
    assert!(red < 0x80);
    let moved = Cam::from_argb(set_luminance(0xFF67_50A4, 80.0));
    let original = Cam::from_argb(0xFF67_50A4);
    assert!((moved.hue - original.hue).abs() < 8.0);
    assert!(moved.j > original.j);
}

#[test]
#[allow(clippy::float_cmp, reason = "the results are exact by construction")]
fn custom_frames_derive_their_factors() {
    let white = [95.047, 100.0, 108.883];
    let dim = Frame::make(white, 10.0, 20.0, 0.0, false);
    assert_eq!(dim.c.to_bits(), 0.525_f32.to_bits());
    assert_ne!(dim, *Frame::standard());
    let discounting = Frame::make(white, 100.0, 50.0, 3.0, true);
    let clamped_above = Frame::make(white, 100.0, 50.0, 3.0, false);
    assert_eq!(discounting.rgb_d, clamped_above.rgb_d);
    assert_ne!(discounting.rgb_d, [1.0; 3]);
    let clamped_below = Frame::make(white, -1000.0, 50.0, 2.0, false);
    assert_eq!(clamped_below.rgb_d, [1.0; 3]);
}

#[test]
#[allow(clippy::float_cmp, reason = "the results are exact by construction")]
fn float_operations_keep_the_reference_edge_cases() {
    assert_eq!(max(0.0, -0.0).to_bits(), 0.0_f64.to_bits());
    assert_eq!(max(-0.0, 0.0).to_bits(), 0.0_f64.to_bits());
    assert_eq!(max(1.0, 2.0), 2.0);
    assert_eq!(max(2.0, 1.0), 2.0);
    assert!(max(f64::NAN, 1.0).is_nan());
    assert!(max(1.0, f64::NAN).is_nan());
    assert!(sign(f32::NAN).is_nan());
    assert_eq!(sign(-0.0).to_bits(), (-0.0_f32).to_bits());
    assert_eq!(sign(-3.0), -1.0);
    assert_eq!(sign(3.0), 1.0);
    assert_eq!(round(2.5), 3);
    assert_eq!(round(-2.5), -2);
    assert_eq!(round(0.499_999_999_999_999_94), 0);
    assert_eq!(round(f64::NAN), 0);
    assert_eq!(round(f64::INFINITY), i64::MAX);
    assert_eq!(round(-f64::INFINITY), i64::MIN);
}

#[test]
#[allow(clippy::float_cmp, reason = "the results are exact by construction")]
fn single_precision_functions_round_a_double_result_once() {
    assert_eq!(pow(2.0, 0.5), 2.0_f32.sqrt());
    assert_eq!(sqrt(2.0), 2.0_f32.sqrt());
    assert_eq!(cos(0.0), 1.0);
    assert_eq!(sin(0.0), 0.0);
    assert_eq!(ln(1.0), 0.0);
    assert!((atan2(1.0, 1.0) - std::f32::consts::FRAC_PI_4).abs() < f32::EPSILON);
}
