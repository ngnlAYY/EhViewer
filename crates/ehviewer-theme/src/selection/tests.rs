use super::{ThemeColors, ThemeSource, WallpaperColors, WallpaperScheme};
use crate::color::{Color, ColorScheme, Role, SystemColors};

fn wallpaper() -> WallpaperColors {
    WallpaperColors {
        primary: Color::from_argb(0xFF11_2233),
        secondary: Some(Color::from_argb(0xFF44_5566)),
        tertiary: None,
    }
}

fn system() -> SystemColors {
    SystemColors::from_fn(|color| Color::from_argb(0xFF00_0100 | color as u32))
}

#[test]
fn system_dynamic_colors_win_from_api_31_with_or_without_wallpaper_colors() {
    for api_level in [31, 32, 33, 34, 35, 36] {
        for dark in [false, true] {
            let expected = ThemeSource::SystemDynamic { api_level, dark };
            assert_eq!(ThemeSource::select(api_level, dark, None), expected);
            assert_eq!(
                ThemeSource::select(api_level, dark, Some(wallpaper())),
                expected
            );
        }
    }
}

#[test]
fn wallpaper_colors_are_used_from_api_27_to_30() {
    for api_level in [27, 28, 29, 30] {
        assert_eq!(
            ThemeSource::select(api_level, true, Some(wallpaper())),
            ThemeSource::Wallpaper {
                colors: wallpaper(),
                dark: true
            }
        );
        assert_eq!(
            ThemeSource::select(api_level, false, Some(wallpaper())),
            ThemeSource::Wallpaper {
                colors: wallpaper(),
                dark: false
            }
        );
    }
}

#[test]
fn the_baseline_schemes_serve_devices_without_wallpaper_colors() {
    for api_level in [26, 27, 28, 29, 30] {
        assert_eq!(
            ThemeSource::select(api_level, true, None),
            ThemeSource::BaselineDark
        );
        assert_eq!(
            ThemeSource::select(api_level, false, None),
            ThemeSource::ExpressiveLight
        );
    }
}

#[test]
fn api_26_ignores_wallpaper_colors() {
    assert_eq!(
        ThemeSource::select(26, true, Some(wallpaper())),
        ThemeSource::BaselineDark
    );
    assert_eq!(
        ThemeSource::select(26, false, Some(wallpaper())),
        ThemeSource::ExpressiveLight
    );
}

#[test]
fn dynamic_dark_gets_amoled_black_and_dynamic_light_never() {
    let system = system();
    for api_level in [31, 34] {
        let dark = ThemeSource::SystemDynamic {
            api_level,
            dark: true,
        };
        let plain = ColorScheme::dynamic(api_level, true, &system);
        assert_eq!(
            dark.resolve(false, &mut || system.clone()),
            ThemeColors::Scheme(plain.clone())
        );
        assert_eq!(
            dark.resolve(true, &mut || system.clone()),
            ThemeColors::Scheme(plain.amoled(true))
        );
        let light = ThemeSource::SystemDynamic {
            api_level,
            dark: false,
        };
        let scheme = ColorScheme::dynamic(api_level, false, &system);
        for amoled in [false, true] {
            assert_eq!(
                light.resolve(amoled, &mut || system.clone()),
                ThemeColors::Scheme(scheme.clone())
            );
        }
    }
}

#[test]
fn baseline_dark_gets_amoled_black_and_expressive_light_never() {
    let ThemeColors::Scheme(black) = ThemeSource::BaselineDark.resolve(true, &mut system) else {
        panic!("the baseline dark source resolves to a scheme");
    };
    assert_eq!(black, ColorScheme::dark().amoled(true));
    assert_eq!(black[Role::Surface].argb(), 0xFF00_0000);
    assert_eq!(
        ThemeSource::BaselineDark.resolve(false, &mut system),
        ThemeColors::Scheme(ColorScheme::dark())
    );
    for amoled in [false, true] {
        assert_eq!(
            ThemeSource::ExpressiveLight.resolve(amoled, &mut system),
            ThemeColors::Scheme(ColorScheme::expressive_light())
        );
    }
}

#[test]
fn the_wallpaper_source_returns_its_inputs_with_the_amoled_flag() {
    for (dark, amoled) in [(false, false), (true, false), (false, true), (true, true)] {
        let source = ThemeSource::Wallpaper {
            colors: wallpaper(),
            dark,
        };
        assert_eq!(
            source.resolve(amoled, &mut || panic!(
                "a wallpaper source reads no system colors"
            )),
            ThemeColors::Wallpaper(WallpaperScheme {
                colors: wallpaper(),
                dark,
                amoled
            })
        );
    }
}

#[test]
fn only_the_system_dynamic_source_reads_system_colors() {
    for source in [
        ThemeSource::BaselineDark,
        ThemeSource::ExpressiveLight,
        ThemeSource::Wallpaper {
            colors: wallpaper(),
            dark: false,
        },
    ] {
        let _ = source.resolve(false, &mut || panic!("no system colors are needed"));
    }
    let mut reads = 0;
    let _ = ThemeSource::SystemDynamic {
        api_level: 33,
        dark: false,
    }
    .resolve(false, &mut || {
        reads += 1;
        system()
    });
    assert_eq!(reads, 1);
}
