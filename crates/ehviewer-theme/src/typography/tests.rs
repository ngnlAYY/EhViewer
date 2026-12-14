//! Exact comparisons: the values are generated constants.
#![allow(clippy::float_cmp)]

use super::{
    FontFamily, INCLUDE_FONT_PADDING, LINE_HEIGHT_STYLE, LineHeightAlignment, LineHeightTrim, Role,
    TextStyle, Typography,
};

fn style(weight: u16, size: f32, line_height: f32, letter_spacing: f32) -> TextStyle {
    TextStyle {
        family: FontFamily::SansSerif,
        weight,
        size,
        line_height,
        letter_spacing,
    }
}

#[test]
fn roles_follow_the_constructor_order() {
    assert_eq!(Role::ALL.len(), 30);
    for (index, role) in Role::ALL.into_iter().enumerate() {
        assert_eq!(role as usize, index);
    }
    assert_eq!(Role::ALL[0].name(), "displayLarge");
    assert_eq!(Role::LabelSmall.name(), "labelSmall");
    assert_eq!(Role::ALL[15].name(), "displayLargeEmphasized");
    assert_eq!(Role::ALL[29].name(), "labelSmallEmphasized");
    let mut names: Vec<_> = Role::ALL.iter().map(|role| role.name()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), Role::ALL.len());
}

#[test]
fn every_role_resolves_to_a_sane_style() {
    let typography = Typography::default();
    for role in Role::ALL {
        let text = typography[role];
        assert_eq!(text.family, FontFamily::SansSerif);
        assert!([400, 500].contains(&text.weight), "{}", role.name());
        assert!(text.line_height > text.size, "{}", role.name());
    }
}

#[test]
fn plain_styles_match_the_type_scale() {
    let typography = Typography::default();
    assert_eq!(typography[Role::DisplayLarge], style(400, 57.0, 64.0, -0.2));
    assert_eq!(
        typography[Role::HeadlineMedium],
        style(400, 28.0, 36.0, 0.0)
    );
    assert_eq!(typography[Role::TitleLarge], style(400, 22.0, 28.0, 0.0));
    assert_eq!(typography[Role::TitleMedium], style(500, 16.0, 24.0, 0.2));
    assert_eq!(typography[Role::BodyLarge], style(400, 16.0, 24.0, 0.5));
    assert_eq!(typography[Role::BodyMedium], style(400, 14.0, 20.0, 0.2));
    assert_eq!(typography[Role::BodySmall], style(400, 12.0, 16.0, 0.4));
    assert_eq!(typography[Role::LabelLarge], style(500, 14.0, 20.0, 0.1));
    assert_eq!(typography[Role::LabelSmall], style(500, 11.0, 16.0, 0.5));
}

#[test]
fn emphasized_styles_equal_their_plain_styles() {
    let typography = Typography::default();
    for (plain, emphasized) in Role::ALL[..15].iter().zip(&Role::ALL[15..]) {
        assert_eq!(typography[*plain], typography[*emphasized]);
        assert_eq!(format!("{}Emphasized", plain.name()), emphasized.name());
    }
}

#[test]
fn text_layout_facts() {
    const { assert!(!INCLUDE_FONT_PADDING) };
    assert_eq!(LINE_HEIGHT_STYLE.alignment, LineHeightAlignment::Center);
    assert_eq!(LINE_HEIGHT_STYLE.trim, LineHeightTrim::None);
}
