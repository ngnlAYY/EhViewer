//! A gallery list's pull to refresh, shared by the gallery lists and the
//! favourites.
//!
//! A pull is offered only while the list's reload has settled. A pull at
//! the list's start (no page before it to load) asks the screen to reload
//! the list; anywhere else it loads again what failed, such as the page
//! before the list. Either way the refresh indicator shows until the list's
//! next load state in which neither a reload nor a load before the list
//! runs.
//!
//! Nothing is kept between steps: each action carries the facts its step
//! reads. The load states and the list stay with the caller.

/// What happened on the list.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// The list shows; `settled` says whether its reload has.
    PullShown {
        /// Whether the list's reload has settled.
        settled: bool,
    },
    /// The list was pulled down.
    Pulled {
        /// Whether there is no page before the list to load.
        at_start: bool,
    },
}

/// What the caller runs, in order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    /// Let the list be pulled down.
    OfferPull,
    /// Show the refresh indicator.
    ShowRefreshing,
    /// Ask the screen to reload the list.
    Reload,
    /// Load again what failed to load.
    RetryFailed,
    /// Wait for the list's next load state in which neither a reload nor a
    /// load before the list runs.
    AwaitLoads,
    /// Hide the refresh indicator.
    HideRefreshing,
}

/// The effects the caller runs for one action.
#[must_use]
pub fn update(action: Action) -> Vec<Effect> {
    use Effect::{AwaitLoads, HideRefreshing, OfferPull, Reload, RetryFailed, ShowRefreshing};
    match action {
        Action::PullShown { settled: true } => vec![OfferPull],
        Action::PullShown { settled: false } => Vec::new(),
        Action::Pulled { at_start } => {
            let load = if at_start { Reload } else { RetryFailed };
            vec![ShowRefreshing, load, AwaitLoads, HideRefreshing]
        }
    }
}

#[cfg(test)]
mod tests;
