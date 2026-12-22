use super::{Action, Effect, Outcome, State, View};

use Action::{AttemptBegun, Launched, PageChanged, SignInFinished};
use Effect::{
    BeginSignIn, CompleteSignIn, DestroyWebView, DisableDesktopSite, PopBack, WatchPages,
};
use Outcome::{Cancelled, Committed, Failed, Superseded};

const HIDDEN: View = View {
    show_web_view: false,
};
const SHOWN: View = View {
    show_web_view: true,
};

/// A page's facts: whether it stopped loading, and whether the cookie store
/// holds a Cloudflare clearance and the identity cookies.
type Page = (bool, bool, bool);

const fn page((finished, cloudflare_bypassed, signed_in): Page) -> Action {
    PageChanged {
        finished,
        cloudflare_bypassed,
        signed_in,
    }
}

/// The state once the attempt began and the pages are watched.
fn watching() -> State {
    let mut state = State::new();
    state.update(Launched);
    state.update(AttemptBegun);
    state
}

/// The state once a signed-in page started the completion.
fn completing() -> State {
    let mut state = watching();
    state.update(page((true, false, true)));
    state
}

#[test]
fn a_default_screen_is_a_new_one() {
    assert_eq!(State::default(), State::new());
}

#[test]
fn the_web_view_shows_once_the_attempt_began() {
    let mut state = State::new();
    assert_eq!(state.view(), HIDDEN);
    assert_eq!(state.update(Launched), vec![BeginSignIn]);
    assert_eq!(state.view(), HIDDEN);
    assert_eq!(state.update(AttemptBegun), vec![WatchPages]);
    assert_eq!(state.view(), SHOWN);
}

#[test]
fn a_finished_page_acts_on_the_cookie_store_once() {
    let effects = |facts| watching().update(page(facts));
    assert_eq!(effects((false, true, true)), [] as [_; 0]);
    assert_eq!(effects((true, false, false)), [] as [_; 0]);
    assert_eq!(effects((true, true, false)), vec![DisableDesktopSite]);
    assert_eq!(effects((true, false, true)), vec![CompleteSignIn]);
    assert_eq!(
        effects((true, true, true)),
        vec![DisableDesktopSite, CompleteSignIn]
    );
    // While the completion runs, and after it ended, pages do nothing.
    let mut state = completing();
    assert_eq!(state.update(page((true, true, true))), [] as [_; 0]);
    state.update(SignInFinished(Committed));
    assert_eq!(state.update(page((true, true, true))), [] as [_; 0]);
    assert_eq!(state.view(), SHOWN);
}

#[test]
fn only_a_committed_sign_in_stays_on_the_screen() {
    let outcome = |outcome| completing().update(SignInFinished(outcome));
    assert_eq!(outcome(Committed), vec![DestroyWebView]);
    assert_eq!(outcome(Superseded), vec![DestroyWebView, PopBack]);
    assert_eq!(outcome(Failed), vec![DestroyWebView, PopBack]);
    assert_eq!(outcome(Cancelled), [] as [_; 0]);
}

#[test]
fn actions_out_of_their_phase_change_nothing() {
    let fresh = State::new();
    let mut launched = State::new();
    launched.update(Launched);
    let cases = [
        (fresh, AttemptBegun),
        (fresh, page((true, true, true))),
        (fresh, SignInFinished(Committed)),
        (launched, Launched),
        (launched, page((true, true, true))),
        (watching(), Launched),
        (watching(), AttemptBegun),
        (watching(), SignInFinished(Committed)),
        (completing(), AttemptBegun),
    ];
    for (state, action) in cases {
        let mut after = state;
        assert!(after.update(action).is_empty(), "{action:?}");
        assert_eq!(after, state, "{action:?}");
    }
}
