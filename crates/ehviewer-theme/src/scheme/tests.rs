use super::contrast::{darker, foreground_tone, lighter, prefers_light_foreground, ratio_of_tones};
use super::generate;
use super::tone::{between_backgrounds, separate};
use crate::color::{Color, ColorScheme, Role, WallpaperColors};

/// The recorded calls of the compiled classes: `parity/materialkolor`.
const CASES: &str = include_str!("../../test_data/materialkolor-cases.tsv");

fn records(kind: &str) -> impl Iterator<Item = Vec<&'static str>> {
    CASES
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .filter(move |fields| fields[0] == kind)
}

fn color(hex: &str) -> Option<Color> {
    (hex != "-").then(|| Color::from_argb(u32::from_str_radix(hex, 16).unwrap()))
}

fn colors_of(record: &[&str]) -> (WallpaperColors, bool, bool) {
    let colors = WallpaperColors {
        primary: color(record[1]).unwrap(),
        secondary: color(record[2]),
        tertiary: color(record[3]),
    };
    (colors, record[4] == "1", record[5] == "1")
}

#[test]
fn the_case_file_lists_the_roles_in_order() {
    let record = records("roles").next().unwrap();
    let names: Vec<_> = Role::ALL.iter().map(|role| role.name()).collect();
    assert_eq!(record[1], names.join(","));
}

#[test]
fn the_case_file_spreads_every_combination() {
    let cases: Vec<_> = records("scheme").map(|record| colors_of(&record)).collect();
    assert!(cases.len() > 500);
    for secondary in [false, true] {
        for tertiary in [false, true] {
            for dark in [false, true] {
                for amoled in [false, true] {
                    assert!(
                        cases.iter().any(|(colors, case_dark, case_amoled)| {
                            colors.secondary.is_some() == secondary
                                && colors.tertiary.is_some() == tertiary
                                && *case_dark == dark
                                && *case_amoled == amoled
                        }),
                        "{secondary} {tertiary} {dark} {amoled}"
                    );
                }
            }
        }
    }
}

#[test]
fn schemes_match_the_compiled_entry_point_for_every_role() {
    for record in records("scheme") {
        let (colors, dark, amoled) = colors_of(&record);
        let scheme = ColorScheme::wallpaper(colors, dark, amoled);
        for (role, expected) in Role::ALL.iter().zip(record[6].split(',')) {
            let expected = 0xFF00_0000 | u32::from_str_radix(expected, 16).unwrap();
            assert_eq!(
                scheme[*role].argb(),
                expected,
                "{} {:?} {dark} {amoled}: {}",
                record[1],
                (record[2], record[3]),
                role.name()
            );
        }
    }
}

#[test]
fn the_generated_colors_are_in_role_order_and_opaque() {
    let colors = WallpaperColors {
        primary: Color::from_argb(0xFF33_66CC),
        secondary: None,
        tertiary: None,
    };
    for dark in [false, true] {
        let scheme = ColorScheme::wallpaper(colors, dark, false);
        let generated = generate(colors, dark);
        assert_eq!(
            generated.map(Color::from_argb),
            Role::ALL.map(|role| scheme[role])
        );
        assert!(generated.iter().all(|argb| argb >> 24 == 0xFF));
    }
}

#[test]
fn contrast_searches_report_missing_tones_as_minus_one() {
    for (tone, ratio) in [(-1.0, 3.0), (101.0, 3.0), (95.0, 7.0), (99.9, 1.0)] {
        assert_eq!(
            lighter(tone, ratio).to_bits(),
            (-1.0_f64).to_bits(),
            "{tone}"
        );
    }
    for (tone, ratio) in [(-1.0, 3.0), (101.0, 3.0), (5.0, 7.0), (0.1, 1.0)] {
        assert_eq!(
            darker(tone, ratio).to_bits(),
            (-1.0_f64).to_bits(),
            "{tone}"
        );
    }
    assert!(lighter(20.0, 3.0) > 20.0 && darker(80.0, 3.0) < 80.0);
}

#[test]
fn foregrounds_follow_the_background_preference() {
    assert!(prefers_light_foreground(59.4) && !prefers_light_foreground(59.5));
    assert_eq!(
        foreground_tone(20.0, 4.5).to_bits(),
        lighter(20.0, 4.5).to_bits()
    );
    assert_eq!(
        foreground_tone(90.0, 4.5).to_bits(),
        darker(90.0, 4.5).to_bits()
    );
    // No ratio of 21 is reachable from the middle: the farther end wins ...
    assert_eq!(foreground_tone(55.0, 21.0).to_bits(), 0.0_f64.to_bits());
    assert_eq!(foreground_tone(75.0, 21.0).to_bits(), 0.0_f64.to_bits());
    // ... unless both ends are about as far.
    assert_eq!(foreground_tone(49.6, 21.0).to_bits(), 100.0_f64.to_bits());
    assert!(ratio_of_tones(foreground_tone(55.0, 21.0), 55.0) < 21.0);
}

#[test]
fn a_foreground_between_two_backgrounds_keeps_a_tone_that_contrasts_with_both() {
    assert_eq!(
        between_backgrounds(50.0, 10.0, 95.0, 3.0).to_bits(),
        50.0_f64.to_bits()
    );
    // Light backgrounds prefer the lighter option, or white without one.
    assert_eq!(
        between_backgrounds(30.0, 20.0, 10.0, 7.0).to_bits(),
        lighter(20.0, 7.0).to_bits()
    );
    assert_eq!(
        between_backgrounds(30.0, 59.0, 59.0, 21.0).to_bits(),
        100.0_f64.to_bits()
    );
    // Dark backgrounds take the darker option, or black when neither exists.
    assert_eq!(
        between_backgrounds(75.0, 70.0, 80.0, 4.5).to_bits(),
        darker(70.0, 4.5).to_bits()
    );
    assert_eq!(
        between_backgrounds(60.0, 60.0, 60.0, 3.0).to_bits(),
        darker(60.0, 3.0).to_bits()
    );
    assert!(lighter(75.0, 2.0) < 0.0 && darker(60.0, 2.0) > 0.0);
    assert_eq!(
        between_backgrounds(90.0, 60.0, 75.0, 2.0).to_bits(),
        darker(60.0, 2.0).to_bits()
    );
    assert_eq!(
        between_backgrounds(60.0, 60.0, 60.0, 21.0).to_bits(),
        0.0_f64.to_bits()
    );
}

#[test]
fn pairs_keep_their_distance_and_leave_the_middle_tones() {
    let pairs = |result: (f64, f64)| [result.0, result.1].map(f64::to_bits);
    let exact = |first: f64, second: f64| [first, second].map(f64::to_bits);
    // Too close: the farther role moves away, out of the middle tones.
    assert_eq!(pairs(separate(40.0, 45.0, true, false)), exact(40.0, 60.0));
    assert_eq!(pairs(separate(40.0, 45.0, true, true)), exact(60.0, 70.0));
    // At the end of the range the nearer role moves instead.
    assert_eq!(pairs(separate(95.0, 96.0, true, false)), exact(90.0, 100.0));
    // The same in a light scheme, away from the background means down.
    assert_eq!(pairs(separate(60.0, 58.0, false, false)), exact(60.0, 49.0));
    assert_eq!(pairs(separate(60.0, 58.0, false, true)), exact(49.0, 39.0));
    // A middle tone of the nearer role moves both.
    assert_eq!(pairs(separate(55.0, 30.0, false, false)), exact(49.0, 30.0));
    assert_eq!(pairs(separate(52.0, 80.0, true, false)), exact(60.0, 80.0));
    // Roles already apart are left alone.
    assert_eq!(pairs(separate(30.0, 80.0, true, true)), exact(30.0, 80.0));
}
