//! The privacy screen's decisions: clearing the search history asks first,
//! then clears it and says so.

/// What happened on the screen, or to an effect the platform ran.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// The clear search history row.
    ClearTapped,
    /// The user confirmed clearing the search history.
    ClearConfirmed,
}

/// An effect the platform runs, in order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    /// Ask whether to clear the search history; report
    /// [`Action::ClearConfirmed`] if so.
    ConfirmClear,
    /// Clear the search history.
    ClearHistory,
    /// Show that the search history was cleared.
    ShowCleared,
}

/// The effects to run for one action, in order.
#[must_use]
pub fn update(action: Action) -> Vec<Effect> {
    match action {
        Action::ClearTapped => vec![Effect::ConfirmClear],
        Action::ClearConfirmed => vec![Effect::ClearHistory, Effect::ShowCleared],
    }
}

#[cfg(test)]
mod tests;
