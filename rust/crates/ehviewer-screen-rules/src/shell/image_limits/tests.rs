use super::{Action, Effect, Funds, Limits, Plan, Summary, View, update};

use Action::{GuestTapped, ResetTapped, Tapped};
use Effect::{
    ClearLimits, ConfirmSignIn, FetchLimits, RefreshLimits, ResetLimits, ShowLimits, SignOut,
};

const fn refresh(failed: bool) -> Action {
    Action::RefreshStarted { failed }
}

const fn fetched(current: i32, maximum: i32, reset_cost: i32) -> Action {
    Action::Fetched {
        limits: Limits {
            current,
            maximum,
            reset_cost,
        },
        funds: Funds {
            gp: 1_200,
            credit: 30,
        },
    }
}

fn view(action: Action) -> View {
    let Plan { effects, view } = update(action);
    assert_eq!(effects, [] as [_; 0]);
    view.expect("a view")
}

#[test]
fn a_signed_in_click_refreshes_and_shows_the_limits() {
    let plan = update(Tapped);
    assert_eq!(plan.effects, vec![RefreshLimits, ShowLimits]);
    assert!(plan.view.is_none());
}

#[test]
fn a_refresh_drops_only_a_failure() {
    assert_eq!(
        update(refresh(true)).effects,
        vec![ClearLimits, FetchLimits]
    );
    assert_eq!(update(refresh(false)).effects, vec![FetchLimits]);
}

#[test]
fn the_dialog_reads_the_maximum_and_the_reset_cost() {
    assert_eq!(
        view(fetched(120, 5_000, 40)),
        View {
            meter: true,
            summary: Summary::Count,
            current: 120,
            maximum: 5_000,
            gp: 1_200,
            credit: 30,
            reset_cost: Some(40),
        }
    );
    let restricted = view(fetched(0, -1, 0));
    assert_eq!(
        (restricted.meter, restricted.summary, restricted.reset_cost),
        (false, Summary::Restricted, None)
    );
    let normal = view(fetched(0, 0, -5));
    assert_eq!(
        (normal.meter, normal.summary, normal.reset_cost),
        (false, Summary::Normal, None)
    );
    // Any other maximum counts, with a meter only when it is positive.
    let odd = view(fetched(3, -2, 0));
    assert_eq!((odd.meter, odd.summary), (false, Summary::Count));
}

#[test]
fn the_reset_drops_resets_and_refreshes() {
    assert_eq!(
        update(ResetTapped).effects,
        vec![ClearLimits, ResetLimits, RefreshLimits]
    );
}

#[test]
fn a_guest_is_asked_to_sign_in_and_signed_out() {
    assert_eq!(update(GuestTapped).effects, vec![ConfirmSignIn, SignOut]);
}
