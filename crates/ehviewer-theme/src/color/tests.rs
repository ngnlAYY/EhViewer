use super::{Color, ColorScheme, Role, SystemColor, SystemColors};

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
