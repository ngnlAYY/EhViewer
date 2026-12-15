use super::*;
use crate::hct::Hct;

const RED: u32 = 0xFFF4_4336;
const CONTAINER: u32 = 0xFFD0_BCFF;

#[test]
fn a_harmonized_color_keeps_the_container_tone_and_the_source_hue() {
    let color = harmonize(CONTAINER, RED);
    let result = Hct::from_argb(color);
    let container = Hct::from_argb(CONTAINER);
    let source = Hct::from_argb(RED);
    assert!((result.tone() - container.tone()).abs() < 1.5);
    assert!((result.hue() - source.hue()).abs() < 3.0);
}

#[test]
fn harmonizing_a_color_with_itself_keeps_it_close() {
    let color = harmonize(RED, RED);
    assert!((Hct::from_argb(color).tone() - Hct::from_argb(RED).tone()).abs() < 1.5);
}

#[test]
fn text_takes_the_surface_color_against_the_scheme_brightness() {
    assert!(text_takes_surface(true, 0xFFFF_FFFF));
    assert!(!text_takes_surface(false, 0xFFFF_FFFF));
    assert!(text_takes_surface(false, 0xFF00_0000));
    assert!(!text_takes_surface(true, 0xFF00_0000));
}
