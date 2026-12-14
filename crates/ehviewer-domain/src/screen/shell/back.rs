//! Back handling: which surface takes a Back press, and the predictive Back
//! gesture's progress values.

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

/// The edge a Back gesture starts from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SwipeEdge {
    /// The left edge.
    Left,
    /// The right edge.
    Right,
}

/// The progress value of a surface that follows the gesture in one direction:
/// the eased progress, positive for a gesture from the start edge and negative
/// for one from the end edge. `easing` maps the raw progress.
#[must_use]
pub fn one_way_progress(
    progress: f32,
    edge: SwipeEdge,
    right_to_left: bool,
    easing: impl FnOnce(f32) -> f32,
) -> f32 {
    let from_start = (edge == SwipeEdge::Left) != right_to_left;
    let eased = easing(progress);
    if from_start { eased } else { -eased }
}

/// The animated value of a surface that merges its enabled state with the
/// predictive gesture: 0 while its Back handler is enabled, 1 while it is
/// not, and the eased gesture progress in between.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MergedProgress {
    target: f32,
}

impl MergedProgress {
    /// A value that starts at the target of `enabled`.
    #[must_use]
    pub const fn new(enabled: bool) -> Self {
        Self {
            target: Self::target_of(enabled),
        }
    }

    const fn target_of(enabled: bool) -> f32 {
        if enabled { 0.0 } else { 1.0 }
    }

    /// The value the animation currently heads for.
    #[must_use]
    pub const fn target(&self) -> f32 {
        self.target
    }

    /// The handler's enabled state changed: the value to animate to, or
    /// `None` when it already heads there.
    pub fn set_enabled(&mut self, enabled: bool) -> Option<f32> {
        self.animate_to(Self::target_of(enabled))
    }

    /// The gesture reports `progress`: the value follows it immediately, eased
    /// by `easing`.
    pub fn follow_gesture(&mut self, progress: f32, easing: impl FnOnce(f32) -> f32) -> f32 {
        self.target = easing(progress);
        self.target
    }

    /// The gesture was cancelled: the value to animate back to, or `None`
    /// when it is there.
    pub fn cancel_gesture(&mut self) -> Option<f32> {
        self.animate_to(0.0)
    }

    fn animate_to(&mut self, target: f32) -> Option<f32> {
        #[allow(
            clippy::float_cmp,
            reason = "targets are set from exact values and compared for identity"
        )]
        if target == self.target {
            None
        } else {
            self.target = target;
            Some(target)
        }
    }
}

#[cfg(test)]
mod tests;
