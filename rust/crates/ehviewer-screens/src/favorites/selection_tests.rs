use ehviewer_domain::download::DownloadState;
use ehviewer_effects::request::{Permission, Request};
use ehviewer_screen_rules::favorites::Category;

use super::tests::{checked, cloud, detail, host, ids, local, offline, pumped};
use super::{FabAction, Model};
use crate::env::{DefaultLabel, Download};
use crate::gallery_actions::{Notice as ActionsNotice, PERMISSION_TAG, Sheet};
use crate::navigator::{Answer, Command};
use crate::testing::{DownloadCall, cloud_page};

#[tokio::test(start_paused = true)]
async fn a_long_press_selects_and_a_tap_toggles_while_anything_is_selected() {
    let host = host();
    let mut model = local(&host).await;
    model.tap(2);
    assert_eq!(model.pump(), [detail(2)]);
    assert_eq!(checked(&model), Vec::<i64>::new());

    model.long_press(2);
    model.long_press(2);
    model.tap(3);
    assert_eq!(checked(&model), [2, 3]);
    model.tap(2);
    assert_eq!(checked(&model), [3]);
    assert_eq!(model.pump(), [] as [_; 0]);
    model.long_press(99);
    assert_eq!(checked(&model), [3]);
    model.tap(3);
    assert_eq!(checked(&model), Vec::<i64>::new());
}

#[tokio::test(start_paused = true)]
async fn the_buttons_change_while_anything_is_selected() {
    let host = host();
    let mut model = local(&host).await;
    model.long_press(1);
    let view = model.view();
    assert!(view.selecting && view.fab.expanded && !model.drawer_wanted());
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
    assert_eq!(checked(&model), Vec::<i64>::new());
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
async fn another_category_starts_without_a_selection() {
    let host = host();
    let mut model = cloud(&host, 1).await;
    model.long_press(2);
    let other = host.favorites.cloud.expect();
    model.pick_category(Category::Cloud(7));
    // The rows of the category left stay until the page arrives.
    assert_eq!(checked(&model), Vec::<i64>::new());
    assert!(!model.view().fab.expanded);
    other.send(Ok(cloud_page(1..4, None, None))).unwrap();
    pumped(&mut model).await;
    assert_eq!(checked(&model), Vec::<i64>::new());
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
async fn the_selection_is_taken_and_downloads_as_the_action_sheet_does() {
    let host = host();
    host.downloads.set_labels(&["a"]);
    *host.downloads.asks_notifications.lock().unwrap() = true;
    let mut model = local(&host).await;
    model.fab_tapped(FabAction::Download);
    model.long_press(4);
    model.long_press(2);
    model.fab_tapped(FabAction::Download);
    assert_eq!(checked(&model), Vec::<i64>::new());
    assert_eq!(
        model.pump(),
        [Command::Platform {
            request: Request::RequestPermission(Permission::Notifications),
            tag: PERMISSION_TAG
        }]
    );
    assert_eq!(host.downloads.calls(), [] as [_; 0]);
    model.answered(PERMISSION_TAG, Answer::Done);
    assert_eq!(
        model.view().actions.sheet,
        Some(Sheet::DownloadLabel {
            labels: vec!["a".to_owned()]
        })
    );
    model.actions().unwrap().pick_download_label(1, false);
    let order: Vec<i64> = ids(&model)
        .into_iter()
        .filter(|gid| [2, 4].contains(gid))
        .collect();
    let mut started: Vec<DownloadCall> = order
        .iter()
        .map(|gid| DownloadCall::Start(*gid, Some("a".to_owned())))
        .collect();
    started.push(DownloadCall::Default(DefaultLabel::Ask));
    assert_eq!(host.downloads.calls(), started);
    pumped(&mut model).await;
    assert_eq!(model.view().actions.notice, Some(ActionsNotice::Added));
    assert_eq!(model.view().notice, None);

    *host.downloads.asks_notifications.lock().unwrap() = false;
    *host.downloads.failure.lock().unwrap() = Some(offline());
    model.actions().unwrap().dismiss_notice();
    model.long_press(5);
    model.long_press(6);
    model.fab_tapped(FabAction::Download);
    model.actions().unwrap().pick_download_label(0, false);
    pumped(&mut model).await;
    assert_eq!(
        model.view().actions.notice,
        Some(ActionsNotice::Failed(offline()))
    );
}

#[tokio::test(start_paused = true)]
async fn the_listed_downloads_of_the_selection_resume() {
    let host = host();
    *host.details.download.lock().unwrap() = Some(Download {
        state: DownloadState::Finished,
        dirname: None,
        pages: 10,
    });
    let mut model = local(&host).await;
    model.long_press(3);
    model.fab_tapped(FabAction::Download);
    assert_eq!(host.downloads.calls(), [DownloadCall::Start(3, None)]);
    assert_eq!(model.view().actions.notice, Some(ActionsNotice::Added));
}
