use ehviewer_domain::favorite_batch::{Action as Batch, Plan};
use ehviewer_screen_rules::favorites::Category;

use super::tests::{checked, cloud, host, local, offline, pumped};
use super::{Destination, Dialog, FabAction, Name, Notice};
use crate::testing::{FavoriteCall as Call, cloud_page, settle};

fn plan(action: Batch, refresh: bool) -> Plan {
    Plan { action, refresh }
}

#[tokio::test(start_paused = true)]
async fn deleting_local_favorites_asks_runs_the_batch_and_reloads() {
    let host = host();
    let mut model = local(&host).await;
    model.long_press(2);
    model.long_press(3);
    model.fab_tapped(FabAction::Delete);
    assert_eq!(checked(&model), Vec::<i64>::new());
    assert_eq!(
        model.view().dialog,
        Some(Dialog::ConfirmDelete { count: 2 })
    );

    let batch = host.favorites.batches.expect();
    model.confirm_delete();
    assert_eq!(model.view().dialog, None);
    host.favorites.fill_local(4..46);
    assert_eq!(
        host.favorites.calls()[1],
        Call::Batch {
            plan: plan(Batch::DeleteLocal, true),
            gids: vec![2, 3],
            source: -2,
            destination: None
        }
    );
    assert_eq!(host.favorites.calls().len(), 2);
    batch.send(Ok(())).unwrap();
    pumped(&mut model).await;
    pumped(&mut model).await;
    assert_eq!(host.favorites.calls()[2], Call::Local(None, 0));
    assert_eq!(model.rows()[0].gallery.gallery_id, 4);
    assert_eq!(model.view().notice, None);
}

#[tokio::test(start_paused = true)]
async fn a_cancelled_delete_leaves_nothing_selected_and_runs_nothing() {
    let host = host();
    let mut model = local(&host).await;
    model.long_press(2);
    model.fab_tapped(FabAction::Delete);
    model.cancel_dialog();
    assert_eq!(model.view().dialog, None);
    assert_eq!(checked(&model), Vec::<i64>::new());
    model.confirm_delete();
    assert_eq!(host.favorites.calls().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn deleting_cloud_favorites_names_the_list_and_a_failure_still_reloads() {
    let host = host();
    let mut model = cloud(&host, 6).await;
    model.long_press(1);
    model.fab_tapped(FabAction::Delete);
    let batch = host.favorites.batches.expect();
    model.confirm_delete();
    let reload = host.favorites.cloud.expect();
    batch.send(Err(offline())).unwrap();
    reload.send(Ok(cloud_page(2..4, None, None))).unwrap();
    pumped(&mut model).await;
    pumped(&mut model).await;
    assert!(host.favorites.calls().contains(&Call::Batch {
        plan: plan(Batch::DeleteCloud, true),
        gids: vec![1],
        source: 6,
        destination: None
    }));
    assert_eq!(model.view().notice, Some(Notice::Failed(offline())));
    assert_eq!(model.rows().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn the_move_dialog_lists_the_local_favorites_and_the_ten_categories() {
    let host = host();
    let mut model = local(&host).await;
    model.long_press(2);
    model.fab_tapped(FabAction::Move);
    let Some(Dialog::Move { destinations }) = model.view().dialog else {
        panic!("the move dialog");
    };
    assert_eq!(destinations.len(), 11);
    assert_eq!(
        destinations[0],
        Destination {
            category: Category::Local,
            name: Name::Local
        }
    );
    assert_eq!(
        destinations[4],
        Destination {
            category: Category::Cloud(3),
            name: Name::Category("Shelf 3".to_owned())
        }
    );
    assert_eq!(checked(&model), [2]);

    model.cancel_dialog();
    assert_eq!(checked(&model), [2]);
    *host.favorites.signed_in.lock().unwrap() = false;
    model.fab_tapped(FabAction::Move);
    let Some(Dialog::Move { destinations }) = model.view().dialog else {
        panic!("the move dialog");
    };
    assert_eq!(destinations.len(), 1);
}

#[tokio::test(start_paused = true)]
async fn moving_local_favorites_uploads_them_to_the_picked_category() {
    let host = host();
    let mut model = local(&host).await;
    model.long_press(2);
    model.fab_tapped(FabAction::Move);
    model.move_to(99);
    assert!(model.view().dialog.is_some());
    let batch = host.favorites.batches.expect();
    model.move_to(3);
    assert_eq!(checked(&model), Vec::<i64>::new());
    assert_eq!(model.view().dialog, None);
    batch.send(Ok(())).unwrap();
    pumped(&mut model).await;
    pumped(&mut model).await;
    assert_eq!(
        host.favorites.calls()[1],
        Call::Batch {
            plan: plan(Batch::UploadThenRemoveLocal, true),
            gids: vec![2],
            source: -2,
            destination: Some(2)
        }
    );
    assert_eq!(host.favorites.calls()[2], Call::Local(None, 0));
    model.move_to(0);
    assert_eq!(host.favorites.calls().len(), 3);
}

#[tokio::test(start_paused = true)]
async fn moving_cloud_favorites_to_another_category_or_to_the_device() {
    let host = host();
    let mut model = cloud(&host, 1).await;
    model.long_press(1);
    model.fab_tapped(FabAction::Move);
    let batch = host.favorites.batches.expect();
    let reload = host.favorites.cloud.expect();
    model.move_to(5);
    batch.send(Ok(())).unwrap();
    reload.send(Ok(cloud_page(1..4, None, None))).unwrap();
    pumped(&mut model).await;
    assert!(host.favorites.calls().contains(&Call::Batch {
        plan: plan(Batch::MoveCloud, true),
        gids: vec![1],
        source: 1,
        destination: Some(4)
    }));

    model.long_press(2);
    model.fab_tapped(FabAction::Move);
    let batch = host.favorites.batches.expect();
    let reload = host.favorites.cloud.expect();
    model.move_to(0);
    batch.send(Ok(())).unwrap();
    reload.send(Ok(cloud_page(1..4, None, None))).unwrap();
    pumped(&mut model).await;
    assert!(host.favorites.calls().contains(&Call::Batch {
        plan: plan(Batch::SaveLocal, true),
        gids: vec![2],
        source: 1,
        destination: Some(-2)
    }));
}

#[tokio::test(start_paused = true)]
async fn moving_to_the_same_category_changes_nothing() {
    let host = host();
    let mut model = cloud(&host, 1).await;
    model.long_press(1);
    model.fab_tapped(FabAction::Move);
    model.move_to(2);
    pumped(&mut model).await;
    assert_eq!(checked(&model), Vec::<i64>::new());
    assert_eq!(host.favorites.calls().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn the_dialogs_answer_only_while_they_are_asked() {
    let host = host();
    let mut model = local(&host).await;
    model.pick_date("2026-01-01");
    model.confirm_delete();
    model.move_to(0);
    model.fab_tapped(FabAction::Delete);
    model.fab_tapped(FabAction::Move);
    model.fab_tapped(FabAction::Download);
    assert_eq!(model.view().dialog, None);
    assert_eq!(host.favorites.calls().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_batch_goes_on_after_the_screen_is_left() {
    let host = host();
    let mut model = local(&host).await;
    model.long_press(2);
    model.fab_tapped(FabAction::Move);
    let batch = host.favorites.batches.expect();
    model.move_to(3);
    drop(model);
    settle().await;
    assert!(batch.send(Ok(())).is_ok());
}
