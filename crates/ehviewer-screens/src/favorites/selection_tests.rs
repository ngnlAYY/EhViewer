use super::tests::{checked, cloud, detail, host, ids, local, offline, pumped};
use super::{FabAction, Model, Notice};
use crate::testing::cloud_page;

#[tokio::test(start_paused = true)]
async fn a_long_press_selects_and_a_tap_toggles_while_anything_is_selected() {
    let host = host();
    let mut model = local(&host).await;
    model.tap(2);
    assert_eq!(model.pump(), [detail(2)]);
    assert!(checked(&model).is_empty());

    model.long_press(2);
    model.long_press(2);
    model.tap(3);
    assert_eq!(checked(&model), [2, 3]);
    model.tap(2);
    assert_eq!(checked(&model), [3]);
    assert!(model.pump().is_empty());
    model.long_press(99);
    assert_eq!(checked(&model), [3]);
    model.tap(3);
    assert!(checked(&model).is_empty());
}

#[tokio::test(start_paused = true)]
async fn the_buttons_change_while_anything_is_selected() {
    let host = host();
    let mut model = local(&host).await;
    model.long_press(1);
    let view = model.view();
    assert!(view.selecting && view.fab.expanded && !view.drawer_swipe);
    assert_eq!(
        view.fab.actions,
        [
            FabAction::SelectAll,
            FabAction::Download,
            FabAction::Delete,
            FabAction::Move
        ]
    );
    model.set_fab_hidden(true);
    assert!(!model.view().fab.hidden);
    model.fab_tapped(FabAction::SelectAll);
    assert_eq!(checked(&model), ids(&model));
    model.toggle_menu(true);
    assert!(checked(&model).is_empty());
    assert!(model.view().fab.actions.contains(&FabAction::Shuffle));
    model.toggle_menu(false);
    assert!(!model.view().fab.expanded);
}

#[tokio::test(start_paused = true)]
async fn the_menu_opens_and_closes_without_a_selection() {
    let host = host();
    let mut model = local(&host).await;
    model.toggle_menu(true);
    assert!(model.view().fab.expanded);
    model.toggle_menu(false);
    assert!(!model.view().fab.expanded);
}

#[tokio::test(start_paused = true)]
async fn the_selection_that_a_reload_dropped_is_forgotten() {
    let host = host();
    let mut model = cloud(&host, 1).await;
    model.long_press(1);
    model.long_press(3);
    let reload = host.favorites.cloud.expect();
    model.fab_tapped(FabAction::Refresh);
    reload.send(Ok(cloud_page(2..4, None, None))).unwrap();
    pumped(&mut model).await;
    assert_eq!(checked(&model), [3]);
}

#[tokio::test(start_paused = true)]
async fn the_selection_is_downloaded_and_taken() {
    let host = host();
    let mut model = local(&host).await;
    model.fab_tapped(FabAction::Download);
    model.long_press(4);
    model.long_press(2);
    let first = host.details.starts.expect();
    let second = host.details.starts.expect();
    model.fab_tapped(FabAction::Download);
    assert!(checked(&model).is_empty());
    first.send(Ok(())).unwrap();
    second.send(Ok(())).unwrap();
    pumped(&mut model).await;
    assert_eq!(model.view().notice, None);

    model.long_press(5);
    model.long_press(6);
    let first = host.details.starts.expect();
    model.fab_tapped(FabAction::Download);
    first.send(Err(offline())).unwrap();
    pumped(&mut model).await;
    assert_eq!(model.view().notice, Some(Notice::Failed(offline())));
}
