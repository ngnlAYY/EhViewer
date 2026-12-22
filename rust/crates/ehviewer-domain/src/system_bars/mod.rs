//! What the screens ask of the system bars.

/// How the bars come back after they were hidden.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BarsBehavior {
    /// The bars stay hidden until a system gesture shows them.
    Default,
    /// A swipe from the edge shows the bars transiently.
    TransientBySwipe,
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
