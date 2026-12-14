//! The `WebView` sign-in screen's state: signing in through the site's own
//! page.
//!
//! The screen keeps two values: the session attempt, whose presence shows the
//! `WebView`, and whether a completion is in flight. Launching the screen
//! begins the attempt, then watches the page's loading state. Once a page
//! stops loading while no completion is in flight, a Cloudflare clearance
//! turns the "Desktop site" setting off and the identity cookies complete the
//! sign-in; the watch waits for that completion, and later pages do nothing.
//! A committed sign-in destroys the `WebView`; a superseded or failed one also
//! leaves the screen.
//!
//! The module keeps the phase and decides each step. The caller keeps the
//! attempt's token, reads the cookie store's facts and runs the steps. An
//! action that arrives in a phase that does not expect it changes nothing.

/// How a completion ended.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    /// The attempt committed the sign-in.
    Committed,
    /// A newer sign-in or sign-out superseded the attempt.
    Superseded,
    /// Flushing the cookies or the follow-up requests failed.
    Failed,
    /// The screen left while it ran.
    Cancelled,
}

/// What happened on the screen, or to an effect the caller ran.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// The screen launched.
    Launched,
    /// The session attempt began.
    AttemptBegun,
    /// The page's loading state changed.
    PageChanged {
        /// The page stopped loading.
        finished: bool,
        /// The cookie store holds a Cloudflare clearance.
        cloudflare_bypassed: bool,
        /// The cookie store holds the identity cookies.
        signed_in: bool,
    },
    /// The completion ended.
    SignInFinished(Outcome),
}

/// What the screen renders.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct View {
    /// The attempt began, so the `WebView` shows the sign-in page.
    pub show_web_view: bool,
}

/// An effect the caller runs, in order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    /// Begin a session attempt and keep its token; report `AttemptBegun`.
    BeginSignIn,
    /// Report each change of the page's loading state as `PageChanged`, for
    /// as long as the screen stays; each report waits for the effects it
    /// returns.
    WatchPages,
    /// Turn the "Desktop site" setting off.
    DisableDesktopSite,
    /// Flush the cookie store, then complete the attempt with the follow-up
    /// requests; report `SignInFinished`.
    CompleteSignIn,
    /// Destroy the `WebView`.
    DestroyWebView,
    /// Leave the screen.
    PopBack,
}

/// Where the screen is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Phase {
    /// The screen has not launched.
    New,
    /// The attempt is beginning.
    Beginning,
    /// The pages are watched.
    Watching,
    /// A completion is in flight.
    Completing,
    /// A completion ended; pages do nothing.
    Finished,
}

/// The screen's state: its phase.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct State {
    phase: Phase,
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

impl State {
    /// A new screen, not yet launched.
    #[must_use]
    pub const fn new() -> Self {
        Self { phase: Phase::New }
    }

    /// Applies one action and returns the effects to run, in order.
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        let mut effects = Vec::new();
        match (action, self.phase) {
            (Action::Launched, Phase::New) => {
                self.phase = Phase::Beginning;
                effects.push(Effect::BeginSignIn);
            }
            (Action::AttemptBegun, Phase::Beginning) => {
                self.phase = Phase::Watching;
                effects.push(Effect::WatchPages);
            }
            (
                Action::PageChanged {
                    finished: true,
                    cloudflare_bypassed,
                    signed_in,
                },
                Phase::Watching,
            ) => {
                if cloudflare_bypassed {
                    effects.push(Effect::DisableDesktopSite);
                }
                if signed_in {
                    self.phase = Phase::Completing;
                    effects.push(Effect::CompleteSignIn);
                }
            }
            (Action::SignInFinished(outcome), Phase::Completing) => {
                self.phase = Phase::Finished;
                match outcome {
                    Outcome::Committed => effects.push(Effect::DestroyWebView),
                    Outcome::Superseded | Outcome::Failed => {
                        effects.extend([Effect::DestroyWebView, Effect::PopBack]);
                    }
                    Outcome::Cancelled => {}
                }
            }
            _ => {}
        }
        effects
    }

    /// What the screen renders.
    #[must_use]
    pub const fn view(&self) -> View {
        View {
            show_web_view: !matches!(self.phase, Phase::New | Phase::Beginning),
        }
    }
}

#[cfg(test)]
mod tests;
