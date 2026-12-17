use super::{BarsAction, BarsBehavior, BarsEffect, SystemBars};

#[test]
fn the_swipe_behavior_is_set_and_remembered() {
    let mut bars = SystemBars::default();
    assert!(!bars.transient_by_swipe());
    assert_eq!(
        bars.apply(BarsAction::SetTransientBySwipe(true)),
        vec![BarsEffect::SetBehavior(BarsBehavior::TransientBySwipe)]
    );
    assert!(bars.transient_by_swipe());
    assert_eq!(
        bars.apply(BarsAction::SetTransientBySwipe(false)),
        vec![BarsEffect::SetBehavior(BarsBehavior::Default)]
    );
    assert!(!bars.transient_by_swipe());
}

#[test]
fn showing_and_hiding_wait_for_the_insets_to_report() {
    let mut bars = SystemBars::default();
    assert_eq!(
        bars.apply(BarsAction::SetStatusBarVisible(true)),
        vec![BarsEffect::ShowStatusBar]
    );
    assert_eq!(
        bars.apply(BarsAction::SetNavigationBarVisible(false)),
        vec![BarsEffect::HideNavigationBar]
    );
    assert!(!bars.status_visible() && !bars.navigation_visible());
    assert_eq!(
        bars.apply(BarsAction::Observed {
            status: true,
            navigation: false
        }),
        [] as [_; 0]
    );
    assert!(bars.status_visible() && !bars.navigation_visible() && !bars.system_bars_visible());
    bars.apply(BarsAction::Observed {
        status: true,
        navigation: true,
    });
    assert!(bars.system_bars_visible());
}

#[test]
fn both_bars_change_together_status_bar_first() {
    let mut bars = SystemBars::default();
    assert_eq!(
        bars.apply(BarsAction::SetSystemBarsVisible(true)),
        vec![BarsEffect::ShowStatusBar, BarsEffect::ShowNavigationBar]
    );
    assert_eq!(
        bars.apply(BarsAction::SetSystemBarsVisible(false)),
        vec![BarsEffect::HideStatusBar, BarsEffect::HideNavigationBar]
    );
}

#[test]
fn the_status_bar_appearance_is_set_and_remembered() {
    let mut bars = SystemBars::default();
    assert!(!bars.dark_status_content());
    assert_eq!(
        bars.apply(BarsAction::SetStatusBarDarkContent(true)),
        vec![BarsEffect::SetDarkStatusBarContent(true)]
    );
    assert!(bars.dark_status_content());
}
