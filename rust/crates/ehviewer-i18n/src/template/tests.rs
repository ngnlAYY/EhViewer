use super::{
    Arg, ArgKind, FormatError, ParseError, Placeholder, decimal, fixed, placeholders,
    positions_are_explicit, render,
};

fn one(template: &str, arg: Arg<'_>) -> String {
    render(template, &[arg], '.').expect("renders")
}

#[test]
fn placeholders_list_the_arguments_by_position() {
    let found = placeholders("%1$s (%2$.2f, %3$d) %% %n").expect("parses");
    let kinds: Vec<_> = found.iter().map(|p| (p.index, p.kind)).collect();
    assert_eq!(
        kinds,
        [(1, ArgKind::Text), (2, ArgKind::Float), (3, ArgKind::Int)]
    );
    let ordinary = placeholders("%s, %d left").expect("parses");
    assert_eq!(
        ordinary,
        [
            Placeholder {
                index: 1,
                kind: ArgKind::Text
            },
            Placeholder {
                index: 2,
                kind: ArgKind::Int
            },
        ]
    );
    assert_eq!(
        placeholders("%2$s %s").expect("parses").len(),
        2,
        "ordinary indexes ignore explicit ones"
    );
    assert_eq!(placeholders("%1$s %1$s").expect("parses").len(), 1);
    assert_eq!(placeholders("plain").expect("parses"), [] as [_; 0]);
}

#[test]
fn unsupported_templates_are_named() {
    let cases = [
        ("5%", ParseError::Truncated),
        ("%1", ParseError::Truncated),
        ("%.", ParseError::Truncated),
        ("%x", ParseError::Conversion('x')),
        ("%+d", ParseError::Flag('+')),
        ("%,d", ParseError::Flag(',')),
        ("%05s", ParseError::Flag('0')),
        ("%-05d", ParseError::Flag('0')),
        ("%5%", ParseError::Flag('%')),
        ("%1$n", ParseError::Flag('n')),
        ("%0$s", ParseError::Index),
        ("%99999$s", ParseError::Index),
        ("%-s", ParseError::Width),
        ("%0d", ParseError::Width),
        ("%.2d", ParseError::Precision),
        ("%1$s %1$d", ParseError::Conflict(1)),
    ];
    for (template, expected) in cases {
        assert_eq!(placeholders(template), Err(expected), "{template}");
        assert_ne!(expected.to_string(), "");
    }
}

#[test]
fn positions_must_be_explicit_with_several_arguments() {
    assert!(positions_are_explicit("%s"));
    assert!(positions_are_explicit("%d and %%"));
    assert!(positions_are_explicit("%1$s, %2$d"));
    assert!(positions_are_explicit("%1$s %%s"));
    assert!(!positions_are_explicit("%s %d"));
    assert!(!positions_are_explicit("%1$s %d"));
    assert!(!positions_are_explicit("%1$s %<s"));
    assert!(!positions_are_explicit("%1$s %<$s"));
    assert!(!positions_are_explicit("%5d %s"));
    assert!(
        positions_are_explicit("%s %y"),
        "date conversions are not checked"
    );
    assert!(positions_are_explicit("100%"));
    assert!(positions_are_explicit("%n %s"));
}

#[test]
fn text_and_integers_render() {
    assert_eq!(one("[%s]", Arg::Text("ab")), "[ab]");
    assert_eq!(
        one("[%1$5s][%1$-5s][%1$.1s]", Arg::Text("ab")),
        "[   ab][ab   ][a]"
    );
    assert_eq!(one("%s", Arg::Int(-7)), "-7");
    assert_eq!(one("%1$.1s|%1$3s", Arg::Int(42)), "4| 42");
    assert_eq!(one("%d %%", Arg::Int(i64::MIN)), "-9223372036854775808 %");
    assert_eq!(
        one("[%1$5d][%1$-5d][%1$05d][%1$03d]", Arg::Int(-42)),
        "[  -42][-42  ][-0042][-42]"
    );
    assert_eq!(one("a%nb", Arg::Int(0)), "a\nb");
    assert_eq!(
        render("%2$s-%1$s-%2$s", &[Arg::Text("a"), Arg::Text("b")], '.').expect("renders"),
        "b-a-b"
    );
    assert_eq!(
        render("x", &[Arg::Int(1), Arg::Int(2)], '.').expect("renders"),
        "x",
        "surplus arguments are ignored"
    );
}

#[test]
fn floats_round_half_up_from_their_shortest_digits() {
    let cases = [
        (4.5, 2, "4.50"),
        (0.125, 2, "0.13"),
        (2.675, 2, "2.68"),
        (1.005, 2, "1.01"),
        (0.5, 0, "1"),
        (0.4, 0, "0"),
        (9.999, 2, "10.00"),
        (99.5, 0, "100"),
        (0.0004, 2, "0.00"),
        (0.005, 2, "0.01"),
        (0.0049, 2, "0.00"),
        (1e-10, 3, "0.000"),
        (0.0, 2, "0.00"),
        (-0.0, 1, "-0.0"),
        (-0.001, 2, "-0.00"),
        (-3.14259, 3, "-3.143"),
        (123_456_789.125, 2, "123456789.13"),
        (1e21, 1, "1000000000000000000000.0"),
        (12.0, 6, "12.000000"),
    ];
    for (value, precision, expected) in cases {
        assert_eq!(
            fixed(f64::abs(value), precision),
            expected.trim_start_matches('-'),
            "{value}"
        );
        let rendered = one(&format!("%.{precision}f"), Arg::Float(value));
        assert_eq!(rendered, expected, "{value}");
    }
    assert_eq!(one("%f", Arg::Float(1.5)), "1.500000");
}

#[test]
fn floats_follow_the_locale_width_and_special_values() {
    assert_eq!(
        render("%.2f", &[Arg::Float(4.5)], ',').expect("renders"),
        "4,50"
    );
    assert_eq!(
        render("%.0f", &[Arg::Float(4.5)], ',').expect("renders"),
        "5"
    );
    assert_eq!(
        one("[%1$8.2f][%1$-8.2f][%1$08.2f]", Arg::Float(-3.14259)),
        "[   -3.14][-3.14   ][-0003.14]"
    );
    assert_eq!(one("%6.1f", Arg::Float(f64::NAN)), "   NaN");
    assert_eq!(one("%.1f", Arg::Float(f64::INFINITY)), "Infinity");
    assert_eq!(one("%.1f", Arg::Float(f64::NEG_INFINITY)), "-Infinity");
}

#[test]
fn arguments_must_fit() {
    assert_eq!(
        render("%d", &[], '.'),
        Err(FormatError::Missing { index: 1 })
    );
    assert_eq!(
        render("%s %2$d", &[Arg::Text("a")], '.'),
        Err(FormatError::Missing { index: 2 })
    );
    assert_eq!(
        render("%d", &[Arg::Text("a")], '.'),
        Err(FormatError::Mismatch {
            index: 1,
            expected: ArgKind::Int
        })
    );
    assert_eq!(
        render("%f", &[Arg::Int(1)], '.'),
        Err(FormatError::Mismatch {
            index: 1,
            expected: ArgKind::Float
        })
    );
    assert_eq!(
        render("%s", &[Arg::Float(1.0)], '.'),
        Err(FormatError::Mismatch {
            index: 1,
            expected: ArgKind::Text
        })
    );
    let template = render("5%", &[], '.').expect_err("a lone percent does not format");
    assert_eq!(template, FormatError::Template(ParseError::Truncated));
    for error in [
        template,
        FormatError::Missing { index: 2 },
        FormatError::Mismatch {
            index: 1,
            expected: ArgKind::Int,
        },
    ] {
        assert_ne!(error.to_string(), "");
    }
}

#[test]
fn arguments_convert_from_plain_values() {
    assert_eq!(Arg::from("a"), Arg::Text("a"));
    assert_eq!(Arg::from(1_i64), Arg::Int(1));
    assert_eq!(Arg::from(-2_i32), Arg::Int(-2));
    assert_eq!(Arg::from(3_u32), Arg::Int(3));
    assert_eq!(Arg::from(0.5), Arg::Float(0.5));
}

#[test]
fn a_bare_decimal_rounds_and_separates_as_the_conversion_does() {
    assert_eq!(decimal(1.25, 1, ','), "1,3");
    assert_eq!(decimal(-2.0, 1, '.'), "-2.0");
    assert_eq!(decimal(f64::NAN, 1, '.'), "NaN");
}
