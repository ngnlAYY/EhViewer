use super::{Action, Effect, update};

use Action::{PullShown, Pulled};
use Effect::{AwaitLoads, HideRefreshing, OfferPull, Reload, RetryFailed, ShowRefreshing};

#[test]
fn a_pull_is_offered_only_once_the_reload_settles() {
    assert_eq!(update(PullShown { settled: true }), vec![OfferPull]);
    assert_eq!(update(PullShown { settled: false }), Vec::new());
}

#[test]
fn a_pull_at_the_start_reloads_the_list() {
    assert_eq!(
        update(Pulled { at_start: true }),
        vec![ShowRefreshing, Reload, AwaitLoads, HideRefreshing]
    );
}

#[test]
fn a_pull_elsewhere_loads_again_what_failed() {
    assert_eq!(
        update(Pulled { at_start: false }),
        vec![ShowRefreshing, RetryFailed, AwaitLoads, HideRefreshing]
    );
}
