//! The account button's steps and the image limits it shows.
//!
//! Signed in, a click refreshes the image limits and shows them in a dialog
//! while they load. A refresh drops a failed answer first, so the dialog
//! shows the spinner again, and keeps a loaded one, which the dialog dims
//! until the new one arrives. The dialog shows a meter when the account has
//! a maximum, says whether the limits are restricted, normal or counted, and
//! offers a paid reset when it costs anything; the reset drops the limits,
//! resets them and refreshes. As a guest, a click asks to sign in and then
//! signs out, which leads to the sign-in screen.
//!
//! The loaded limits stay in the caller's shared flow; each action carries
//! the facts its step reads.

/// What happened to the account button, or to an effect the caller ran.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// The signed-in button.
    Tapped,
    /// The guest button.
    GuestTapped,
    /// A refresh reached the shared limits; `failed` says the shown answer
    /// is a failure.
    RefreshStarted {
        /// Whether the shown answer is a failure.
        failed: bool,
    },
    /// The limits loaded.
    Fetched {
        /// The limits.
        limits: Limits,
        /// The funds.
        funds: Funds,
    },
    /// The dialog's reset button.
    ResetTapped,
}

/// The account's image limits, as the home page shows them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Limits {
    /// Images viewed.
    pub current: i32,
    /// The limit: `-1` when restricted, `0` when normal.
    pub maximum: i32,
    /// What a reset costs, in GP.
    pub reset_cost: i32,
}

/// The account's funds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Funds {
    /// Gallery points.
    pub gp: i32,
    /// Credits.
    pub credit: i32,
}

/// What the caller runs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    /// Ask the shared limits to refresh; they report
    /// [`Action::RefreshStarted`].
    RefreshLimits,
    /// Show the limits dialog until it is dismissed.
    ShowLimits,
    /// Drop the shown answer, so the dialog shows the spinner.
    ClearLimits,
    /// Load the limits and funds; report [`Action::Fetched`], or keep the
    /// failure's text.
    FetchLimits,
    /// Pay for a reset of the limits.
    ResetLimits,
    /// Ask whether to sign in; ends the steps when dismissed.
    ConfirmSignIn,
    /// Sign out, which leads to the sign-in screen.
    SignOut,
}

/// What the dialog says about the limits.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Summary {
    /// The maximum is `-1`.
    Restricted,
    /// The maximum is `0`.
    Normal,
    /// Any other maximum: the images viewed of the maximum.
    Count,
}

/// What the dialog renders for loaded limits.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct View {
    /// Whether the meter of images viewed shows: the maximum is positive.
    pub meter: bool,
    /// What the dialog says about the limits.
    pub summary: Summary,
    /// Images viewed.
    pub current: i32,
    /// The limit.
    pub maximum: i32,
    /// Gallery points.
    pub gp: i32,
    /// Credits.
    pub credit: i32,
    /// What a reset costs, present only when it costs anything.
    pub reset_cost: Option<i32>,
}

impl View {
    /// The dialog's reading of loaded limits.
    #[must_use]
    pub const fn new(limits: Limits, funds: Funds) -> Self {
        Self {
            meter: limits.maximum > 0,
            summary: match limits.maximum {
                -1 => Summary::Restricted,
                0 => Summary::Normal,
                _ => Summary::Count,
            },
            current: limits.current,
            maximum: limits.maximum,
            gp: funds.gp,
            credit: funds.credit,
            reset_cost: if limits.reset_cost > 0 {
                Some(limits.reset_cost)
            } else {
                None
            },
        }
    }
}

/// The answer to one action.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Plan {
    /// What the caller runs, in order.
    pub effects: Vec<Effect>,
    /// After [`Action::Fetched`]: what the dialog renders.
    pub view: Option<View>,
}

/// Plans one action.
#[must_use]
pub fn update(action: Action) -> Plan {
    use Effect::{
        ClearLimits, ConfirmSignIn, FetchLimits, RefreshLimits, ResetLimits, ShowLimits, SignOut,
    };
    let (effects, view) = match action {
        Action::Tapped => (vec![RefreshLimits, ShowLimits], None),
        Action::GuestTapped => (vec![ConfirmSignIn, SignOut], None),
        // Only a failure is dropped; loaded limits stay, dimmed, until the
        // new ones arrive.
        Action::RefreshStarted { failed: true } => (vec![ClearLimits, FetchLimits], None),
        Action::RefreshStarted { failed: false } => (vec![FetchLimits], None),
        Action::Fetched { limits, funds } => (vec![], Some(View::new(limits, funds))),
        Action::ResetTapped => (vec![ClearLimits, ResetLimits, RefreshLimits], None),
    };
    Plan { effects, view }
}

#[cfg(test)]
mod tests;
