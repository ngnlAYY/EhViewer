use super::{BackTarget, back_target};

#[test]
fn back_goes_to_the_last_registered_surface() {
    for (nav, side, screen, pop, expected) in [
        (true, true, true, true, BackTarget::NavDrawer),
        (false, true, true, true, BackTarget::SideSheet),
        (false, false, true, true, BackTarget::Screen),
        (false, false, false, true, BackTarget::BackStack),
        (false, false, false, false, BackTarget::System),
    ] {
        assert_eq!(back_target(nav, side, screen, pop), expected);
    }
}
