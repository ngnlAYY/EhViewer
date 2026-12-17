//! The system bars: their visibility, appearance and swipe behaviour.

/// How the bars come back after they were hidden.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BarsBehavior {
    /// The bars stay hidden until a system gesture shows them.
    Default,
    /// A swipe from the edge shows the bars transiently.
    TransientBySwipe,
}

/// What the screen asks of the bars.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BarsAction {
    /// Choose how hidden bars come back.
    SetTransientBySwipe(bool),
    /// Show or hide the status bar.
    SetStatusBarVisible(bool),
    /// Show or hide the navigation bar.
    SetNavigationBarVisible(bool),
    /// Show or hide both bars, the status bar first.
    SetSystemBarsVisible(bool),
    /// Draw the status bar's icons dark or light.
    SetStatusBarDarkContent(bool),
    /// The window's insets report which bars are visible.
    Observed {
        /// The status bar is visible.
        status: bool,
        /// The navigation bar is visible.
        navigation: bool,
    },
}

/// A change the caller makes to the window's bars, in order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BarsEffect {
    /// Set how hidden bars come back.
    SetBehavior(BarsBehavior),
    /// Show the status bar.
    ShowStatusBar,
    /// Hide the status bar.
    HideStatusBar,
    /// Show the navigation bar.
    ShowNavigationBar,
    /// Hide the navigation bar.
    HideNavigationBar,
    /// Draw the status bar's icons dark (`true`) or light.
    SetDarkStatusBarContent(bool),
}

/// The bars as the shell knows them. Visibility is read from the window's
/// insets, so a show or hide request changes it only once the insets report
/// it; behavior and appearance are the values last set.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "two independent visibilities, one appearance and one behavior"
)]
pub struct SystemBars {
    status_visible: bool,
    navigation_visible: bool,
    dark_status_content: bool,
    transient_by_swipe: bool,
}

impl SystemBars {
    /// Whether the status bar is visible.
    #[must_use]
    pub const fn status_visible(&self) -> bool {
        self.status_visible
    }

    /// Whether the navigation bar is visible.
    #[must_use]
    pub const fn navigation_visible(&self) -> bool {
        self.navigation_visible
    }

    /// Whether both bars are visible.
    #[must_use]
    pub const fn system_bars_visible(&self) -> bool {
        self.navigation_visible && self.status_visible
    }

    /// Whether the status bar's icons are dark.
    #[must_use]
    pub const fn dark_status_content(&self) -> bool {
        self.dark_status_content
    }

    /// Whether hidden bars come back by a swipe.
    #[must_use]
    pub const fn transient_by_swipe(&self) -> bool {
        self.transient_by_swipe
    }

    /// Applies `action` and returns the changes to make, in order.
    pub fn apply(&mut self, action: BarsAction) -> Vec<BarsEffect> {
        match action {
            BarsAction::SetTransientBySwipe(value) => {
                self.transient_by_swipe = value;
                vec![BarsEffect::SetBehavior(if value {
                    BarsBehavior::TransientBySwipe
                } else {
                    BarsBehavior::Default
                })]
            }
            BarsAction::SetStatusBarVisible(value) => vec![status_effect(value)],
            BarsAction::SetNavigationBarVisible(value) => vec![navigation_effect(value)],
            BarsAction::SetSystemBarsVisible(value) => {
                vec![status_effect(value), navigation_effect(value)]
            }
            BarsAction::SetStatusBarDarkContent(value) => {
                self.dark_status_content = value;
                vec![BarsEffect::SetDarkStatusBarContent(value)]
            }
            BarsAction::Observed { status, navigation } => {
                self.status_visible = status;
                self.navigation_visible = navigation;
                Vec::new()
            }
        }
    }
}

const fn status_effect(visible: bool) -> BarsEffect {
    if visible {
        BarsEffect::ShowStatusBar
    } else {
        BarsEffect::HideStatusBar
    }
}

const fn navigation_effect(visible: bool) -> BarsEffect {
    if visible {
        BarsEffect::ShowNavigationBar
    } else {
        BarsEffect::HideNavigationBar
    }
}

#[cfg(test)]
mod tests;
