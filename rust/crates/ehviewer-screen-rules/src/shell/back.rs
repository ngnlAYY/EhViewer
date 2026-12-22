//! Back handling: which surface takes a Back press.

/// The surface that takes a Back press.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BackTarget {
    /// The open navigation drawer closes.
    NavDrawer,
    /// The open side sheet closes.
    SideSheet,
    /// The screen's own Back handler runs.
    Screen,
    /// The navigation stack pops.
    BackStack,
    /// Nothing in the shell takes it; the system handles Back.
    System,
}

/// The surface that takes Back. The surfaces register their handlers in
/// composition order, and the last registered one wins: the navigation
/// drawer, which composes after the content it wraps, then the side sheet,
/// which composes after the screens it wraps, then the screen's handler, then
/// the stack's pop.
#[must_use]
#[allow(
    clippy::fn_params_excessive_bools,
    reason = "the four independent facts the surfaces' handlers register on"
)]
pub const fn back_target(
    nav_drawer_open: bool,
    side_sheet_open: bool,
    screen_handles_back: bool,
    can_pop: bool,
) -> BackTarget {
    if nav_drawer_open {
        BackTarget::NavDrawer
    } else if side_sheet_open {
        BackTarget::SideSheet
    } else if screen_handles_back {
        BackTarget::Screen
    } else if can_pop {
        BackTarget::BackStack
    } else {
        BackTarget::System
    }
}

#[cfg(test)]
mod tests;
