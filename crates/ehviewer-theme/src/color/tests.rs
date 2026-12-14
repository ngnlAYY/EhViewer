use super::{Color, ColorScheme, Role, SystemColor, SystemColors};
use crate::cam::set_luminance;

/// The calls of the compiled CAM16 classes (`parity/material3-cam`).
const CAM_CASES: &str = include_str!("../../test_data/cam-cases.tsv");

const BLACK: Color = Color::from_argb(0xFF00_0000);
const WHITE: Color = Color::from_argb(0xFFFF_FFFF);

/// A distinct opaque color per system color, so every read is traceable.
fn system() -> SystemColors {
    SystemColors::from_fn(|color| Color::from_argb(0xFF00_0100 | color as u32))
}

#[test]
fn roles_follow_the_constructor_order() {
    assert_eq!(Role::ALL.len(), 48);
    for (index, role) in Role::ALL.into_iter().enumerate() {
        assert_eq!(role as usize, index);
    }
    assert_eq!(Role::ALL[0].name(), "primary");
    assert_eq!(Role::SurfaceTint.name(), "surfaceTint");
    assert_eq!(Role::ALL[47].name(), "onTertiaryFixedVariant");
    let mut names: Vec<_> = Role::ALL.iter().map(|role| role.name()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), Role::ALL.len());
}

#[test]
fn system_colors_name_android_resources() {
    for (index, color) in SystemColor::ALL.into_iter().enumerate() {
        assert_eq!(color as usize, index);
        assert!(color.resource_name().starts_with("system_"));
    }
    assert_eq!(
        SystemColor::PrimaryLight.resource_name(),
        "system_primary_light"
    );
    assert_eq!(
        SystemColor::OnTertiaryFixedVariant.resource_name(),
        "system_on_tertiary_fixed_variant"
    );
    let mut names: Vec<_> = SystemColor::ALL
        .iter()
        .map(|color| color.resource_name())
        .collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), SystemColor::ALL.len());
}

#[test]
fn baseline_schemes_hold_the_material_tokens() {
    let light = ColorScheme::light();
    assert_eq!(light[Role::Primary].argb(), 0xFF67_50A4);
    assert_eq!(light[Role::OnPrimaryContainer].argb(), 0xFF21_005D);
    assert_eq!(light[Role::Background].argb(), 0xFFFE_F7FF);
    assert_eq!(light[Role::Scrim], BLACK);
    let dark = ColorScheme::dark();
    assert_eq!(dark[Role::Primary].argb(), 0xFFD0_BCFF);
    assert_eq!(dark[Role::Background].argb(), 0xFF14_1218);
    assert_eq!(dark[Role::SurfaceContainerLowest].argb(), 0xFF0F_0D13);
    for scheme in [&light, &dark, &ColorScheme::expressive_light()] {
        assert_eq!(scheme[Role::SurfaceTint], scheme[Role::Primary]);
        assert!(
            Role::ALL
                .iter()
                .all(|&role| scheme.get(role).alpha() == 0xFF)
        );
    }
}

#[test]
fn expressive_light_darkens_only_the_container_content() {
    let light = ColorScheme::light();
    let expressive = ColorScheme::expressive_light();
    let changed: Vec<_> = Role::ALL
        .into_iter()
        .filter(|&role| light[role] != expressive[role])
        .collect();
    assert_eq!(
        changed,
        [
            Role::OnPrimaryContainer,
            Role::OnSecondaryContainer,
            Role::OnTertiaryContainer,
            Role::OnErrorContainer,
        ]
    );
    assert_eq!(expressive[Role::OnPrimaryContainer].argb(), 0xFF4F_378B);
    assert_eq!(expressive[Role::OnErrorContainer].argb(), 0xFF8C_1D18);
}

#[test]
fn dynamic_34_reads_system_colors_and_keeps_error_and_scrim() {
    let system = system();
    let light = ColorScheme::dynamic_34(false, &system);
    assert_eq!(light[Role::Primary], system[SystemColor::PrimaryLight]);
    assert_eq!(
        light[Role::InversePrimary],
        system[SystemColor::PrimaryDark]
    );
    assert_eq!(
        light[Role::InverseSurface],
        system[SystemColor::SurfaceDark]
    );
    assert_eq!(light[Role::SurfaceTint], system[SystemColor::PrimaryLight]);
    assert_eq!(light[Role::PrimaryFixed], system[SystemColor::PrimaryFixed]);
    let dark = ColorScheme::dynamic_34(true, &system);
    assert_eq!(dark[Role::Primary], system[SystemColor::PrimaryDark]);
    assert_eq!(
        dark[Role::InverseOnSurface],
        system[SystemColor::OnSurfaceLight]
    );
    assert_eq!(dark[Role::PrimaryFixed], light[Role::PrimaryFixed]);
    for (scheme, baseline) in [(&light, ColorScheme::light()), (&dark, ColorScheme::dark())] {
        let kept: Vec<_> = Role::ALL
            .into_iter()
            .filter(|&role| scheme[role] == baseline[role])
            .collect();
        assert_eq!(
            kept,
            [
                Role::Error,
                Role::OnError,
                Role::ErrorContainer,
                Role::OnErrorContainer,
                Role::Scrim,
            ]
        );
    }
}

#[test]
fn every_system_color_is_read_once_in_order() {
    let mut reads = Vec::new();
    let colors = SystemColors::from_fn(|color| {
        reads.push(color);
        WHITE
    });
    assert_eq!(reads, SystemColor::ALL);
    assert!(SystemColor::ALL.iter().all(|&color| colors[color] == WHITE));
    let mut tried = Vec::new();
    let fallible = SystemColors::try_from_fn(|color| {
        tried.push(color);
        Ok::<_, ()>(Color::from_argb(0xFF00_0100 | color as u32))
    });
    assert_eq!(fallible, Ok(system()));
    assert_eq!(tried, SystemColor::ALL);
}

#[test]
fn a_failed_system_color_read_stops_reading() {
    let mut reads = 0;
    let failed = SystemColors::try_from_fn(|color| {
        reads += 1;
        if color == SystemColor::ALL[2] {
            Err(color)
        } else {
            Ok(WHITE)
        }
    });
    assert_eq!(failed, Err(SystemColor::ALL[2]));
    assert_eq!(reads, 3);
}

#[test]
fn amoled_blackens_surfaces_only_when_enabled() {
    let dark = ColorScheme::dark();
    assert_eq!(dark.clone().amoled(false), dark);
    let amoled = dark.clone().amoled(true);
    assert_eq!(amoled[Role::Surface], BLACK);
    assert_eq!(amoled[Role::OnSurface], WHITE);
    assert_eq!(amoled[Role::Background], BLACK);
    assert_eq!(amoled[Role::OnBackground], WHITE);
    let changed = Role::ALL
        .into_iter()
        .filter(|&role| amoled[role] != dark[role])
        .count();
    assert_eq!(changed, 4);
    assert_eq!(
        dark.clone().with(Role::Primary, WHITE).get(Role::Primary),
        WHITE
    );
}

#[test]
fn copy_alpha_rounds_each_channel_through_float() {
    let color = Color::from_argb(0xFF12_3456);
    assert_eq!(color.copy_alpha(0.5).argb(), 0x8012_3456);
    assert_eq!(color.copy_alpha(0.9).argb(), 0xE612_3456);
    assert_eq!(color.copy_alpha(0.0).argb(), 0x0012_3456);
    assert_eq!(color.copy_alpha(1.0).argb(), 0xFF12_3456);
    assert_eq!(color.copy_alpha(2.0).argb(), 0xFF12_3456);
    assert_eq!(color.copy_alpha(f32::INFINITY).argb(), 0xFF12_3456);
    assert_eq!(color.copy_alpha(-1.0).argb(), 0x0012_3456);
    assert_eq!(color.copy_alpha(f32::NAN).argb(), 0x0012_3456);
    for value in 0..=255_u32 {
        let channels = (value << 16) | ((255 - value) << 8) | (value / 2);
        assert_eq!(
            Color::from_argb(0x4000_0000 | channels)
                .copy_alpha(1.0)
                .argb(),
            0xFF00_0000 | channels
        );
    }
}

#[test]
fn scrim_follows_the_system_theme() {
    let background = ColorScheme::light()[Role::Background];
    let light = background.scrim(false);
    assert_eq!(light.alpha(), 230);
    assert_eq!(
        [light.red(), light.green(), light.blue()],
        [0xFE, 0xF7, 0xFF]
    );
    assert_eq!(background.scrim(true).alpha(), 128);
}

/// The recorded result of moving `argb` to `lstar` in the compiled classes.
fn recorded_luminance(argb: u32, lstar: f32) -> Color {
    let argb_hex = format!("{argb:08x}");
    let lstar_hex = format!("{:08x}", lstar.to_bits());
    let record = CAM_CASES
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .find(|fields| {
            fields[0] == "set_luminance" && fields[1] == argb_hex && fields[2] == lstar_hex
        })
        .unwrap();
    Color::from_argb(u32::from_str_radix(record[3], 16).unwrap())
}

#[test]
fn dynamic_31_takes_the_accent_tones_from_the_system_palette() {
    let system = system();
    let light = ColorScheme::dynamic_31(false, &system);
    for (role, color) in [
        (Role::Primary, SystemColor::Accent1Shade600),
        (Role::OnPrimary, SystemColor::Accent1Shade0),
        (Role::PrimaryContainer, SystemColor::Accent1Shade100),
        (Role::OnPrimaryContainer, SystemColor::Accent1Shade900),
        (Role::InversePrimary, SystemColor::Accent1Shade200),
        (Role::SurfaceTint, SystemColor::Accent1Shade600),
        (Role::Secondary, SystemColor::Accent2Shade600),
        (Role::SecondaryContainer, SystemColor::Accent2Shade100),
        (Role::Tertiary, SystemColor::Accent3Shade600),
        (Role::OnTertiaryContainer, SystemColor::Accent3Shade900),
        (Role::PrimaryFixedDim, SystemColor::Accent1Shade200),
        (Role::OnSecondaryFixedVariant, SystemColor::Accent2Shade700),
        (Role::TertiaryFixed, SystemColor::Accent3Shade100),
        (Role::OnSurface, SystemColor::Neutral2Shade900),
        (Role::SurfaceVariant, SystemColor::Neutral2Shade100),
        (Role::OnSurfaceVariant, SystemColor::Neutral2Shade700),
        (Role::InverseSurface, SystemColor::Neutral2Shade800),
        (Role::InverseOnSurface, SystemColor::Neutral2Shade50),
        (Role::Outline, SystemColor::Neutral2Shade500),
        (Role::OutlineVariant, SystemColor::Neutral2Shade200),
        (Role::Scrim, SystemColor::Neutral2Shade1000),
        (Role::SurfaceContainerHighest, SystemColor::Neutral2Shade100),
        (Role::SurfaceContainerLowest, SystemColor::Neutral2Shade0),
    ] {
        assert_eq!(light[role], system[color], "{}", role.name());
    }
    let dark = ColorScheme::dynamic_31(true, &system);
    for (role, color) in [
        (Role::Primary, SystemColor::Accent1Shade200),
        (Role::OnPrimary, SystemColor::Accent1Shade800),
        (Role::InversePrimary, SystemColor::Accent1Shade600),
        (Role::OnSurface, SystemColor::Neutral2Shade100),
        (Role::SurfaceVariant, SystemColor::Neutral2Shade700),
        (Role::InverseSurface, SystemColor::Neutral2Shade100),
        (Role::InverseOnSurface, SystemColor::Neutral2Shade800),
        (Role::Outline, SystemColor::Neutral2Shade400),
        (Role::OutlineVariant, SystemColor::Neutral2Shade700),
        (Role::SurfaceContainerLow, SystemColor::Neutral2Shade900),
        (Role::Scrim, SystemColor::Neutral2Shade1000),
        (Role::PrimaryFixed, SystemColor::Accent1Shade100),
    ] {
        assert_eq!(dark[role], system[color], "{}", role.name());
    }
}

#[test]
fn dynamic_31_moves_the_neutral_surfaces_to_their_lightness() {
    for argb in [0xFF79_747E, 0xFF74_777F, 0xFF8B_8D98] {
        let system = SystemColors::from_fn(|color| {
            if color == SystemColor::Neutral2Shade600 {
                Color::from_argb(argb)
            } else {
                WHITE
            }
        });
        let light = ColorScheme::dynamic_31(false, &system);
        for (role, lstar) in [
            (Role::Background, 98.0),
            (Role::Surface, 98.0),
            (Role::SurfaceBright, 98.0),
            (Role::SurfaceDim, 87.0),
            (Role::SurfaceContainer, 94.0),
            (Role::SurfaceContainerHigh, 92.0),
            (Role::SurfaceContainerLow, 96.0),
        ] {
            assert_eq!(
                light[role],
                recorded_luminance(argb, lstar),
                "{}",
                role.name()
            );
        }
        let dark = ColorScheme::dynamic_31(true, &system);
        for (role, lstar) in [
            (Role::Background, 6.0),
            (Role::Surface, 6.0),
            (Role::SurfaceBright, 24.0),
            (Role::SurfaceDim, 6.0),
            (Role::SurfaceContainer, 12.0),
            (Role::SurfaceContainerHigh, 17.0),
            (Role::SurfaceContainerHighest, 22.0),
            (Role::SurfaceContainerLowest, 4.0),
        ] {
            assert_eq!(
                dark[role],
                recorded_luminance(argb, lstar),
                "{}",
                role.name()
            );
        }
    }
}

#[test]
fn dynamic_31_keeps_the_baseline_error_tokens() {
    let system = system();
    for (scheme, baseline) in [
        (
            ColorScheme::dynamic_31(false, &system),
            ColorScheme::light(),
        ),
        (ColorScheme::dynamic_31(true, &system), ColorScheme::dark()),
    ] {
        for role in [
            Role::Error,
            Role::OnError,
            Role::ErrorContainer,
            Role::OnErrorContainer,
        ] {
            assert_eq!(scheme[role], baseline[role], "{}", role.name());
        }
        assert_ne!(scheme[Role::Scrim], baseline[Role::Scrim]);
    }
}

#[test]
fn dynamic_31_leaves_system_colors_with_alpha_untouched_where_no_lightness_is_set() {
    let translucent = Color::from_argb(0x8012_3456);
    let system = SystemColors::from_fn(|_| translucent);
    let scheme = ColorScheme::dynamic_31(false, &system);
    assert_eq!(scheme[Role::Primary], translucent);
    assert_eq!(scheme[Role::Surface].alpha(), 0xFF);
    assert_eq!(
        scheme[Role::Surface].argb(),
        set_luminance(translucent.argb(), 98.0)
    );
}

#[test]
fn dynamic_picks_the_scheme_by_api_level() {
    let system = system();
    for dark in [false, true] {
        for api in [31, 32, 33] {
            assert_eq!(
                ColorScheme::dynamic(api, dark, &system),
                ColorScheme::dynamic_31(dark, &system)
            );
        }
        for api in [34, 35, 36] {
            assert_eq!(
                ColorScheme::dynamic(api, dark, &system),
                ColorScheme::dynamic_34(dark, &system)
            );
        }
    }
}

#[test]
fn every_system_color_the_palette_reads_has_an_android_name() {
    let accents = SystemColor::ALL
        .iter()
        .filter(|color| color.resource_name().starts_with("system_accent"))
        .count();
    let neutrals = SystemColor::ALL
        .iter()
        .filter(|color| color.resource_name().starts_with("system_neutral"))
        .count();
    assert_eq!((accents, neutrals), (39, 26));
    assert_eq!(
        SystemColor::Neutral2Shade600.resource_name(),
        "system_neutral2_600"
    );
}
