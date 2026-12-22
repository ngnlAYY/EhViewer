//! Favorite changes, the status stream and batches.

use std::time::Duration;

use ehviewer_data::Error;
use ehviewer_data::favorites::FavoriteStatus;
use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::entry_actions::Slot;
use ehviewer_domain::favorite_batch::{Action, Plan};
use ehviewer_preferences::preferences::Value;
use ehviewer_storage::library;

use ehviewer_testing::Reply;

use crate::support::{Harness, NOW_MILLIS, listed, site};

fn gallery(slot: i32) -> GalleryItemSummary {
    let mut gallery = listed().remove(1);
    gallery.favorite_slot = slot;
    gallery
}

fn plan(action: Action) -> Plan {
    Plan {
        action,
        refresh: action != Action::None,
    }
}

async fn next(events: &mut ehviewer_data::favorites::FavoriteEvents) -> Option<FavoriteStatus> {
    tokio::time::timeout(Duration::from_secs(5), events.next())
        .await
        .expect("an event")
}

#[tokio::test]
async fn removing_a_cloud_favorite_keeps_a_local_one() {
    let harness = Harness::start().await;
    let mut shown = gallery(3);
    harness
        .data
        .add_local_favorites(std::slice::from_ref(&shown))
        .unwrap();
    shown.favorite_name = Some("Read later".to_owned());
    shown.favorite_note = Some("note".to_owned());
    let mut events = harness.data.favorite_events();
    assert!(
        !harness
            .data
            .modify_favorite(&mut shown, -2, "")
            .await
            .unwrap()
    );
    assert_eq!(shown.favorite_slot, -1);
    assert_eq!((shown.favorite_name, shown.favorite_note), (None, None));
    let request = &harness.server.requests()[0];
    assert_eq!(
        (request.method.as_str(), request.path()),
        ("POST", "/gallerypopups.php")
    );
    assert!(request.body_text().contains("favcat=favdel"));
    assert_eq!(next(&mut events).await.unwrap().slot, -1);
}

#[tokio::test]
async fn removing_a_cloud_favorite_without_a_local_one_leaves_none() {
    let harness = Harness::start().await;
    let mut shown = gallery(3);
    harness
        .data
        .modify_favorite(&mut shown, -2, "")
        .await
        .unwrap();
    assert_eq!(shown.favorite_slot, -2);
}

#[tokio::test]
async fn removing_an_unfavorited_gallery_removes_its_local_row() {
    let harness = Harness::start().await;
    let mut shown = gallery(-2);
    harness
        .data
        .add_local_favorites(std::slice::from_ref(&shown))
        .unwrap();
    harness
        .data
        .modify_favorite(&mut shown, -2, "")
        .await
        .unwrap();
    assert!(!harness.data.is_local_favorite(shown.gallery_id).unwrap());
    assert_eq!(shown.favorite_slot, -2);
    assert_eq!(harness.server.requests(), [] as [_; 0]);
}

#[tokio::test]
async fn the_local_slot_adds_a_favorite_stored_with_the_slot_shown_before() {
    let harness = Harness::start().await;
    let mut shown = gallery(-2);
    assert!(
        harness
            .data
            .modify_favorite(&mut shown, -1, "")
            .await
            .unwrap()
    );
    assert_eq!(shown.favorite_slot, -1);
    assert!(harness.data.is_local_favorite(shown.gallery_id).unwrap());
    let store = harness.store();
    let rows = library::local_favorites(&store).unwrap();
    assert_eq!(rows[0].time, NOW_MILLIS);
    // The published status then stores the new slot with the gallery.
    let stored = library::gallery(&store, shown.gallery_id).unwrap().unwrap();
    assert_eq!(stored.favorite_slot, -1);
    assert_eq!(harness.server.requests(), [] as [_; 0]);
}

#[tokio::test]
async fn the_local_slot_toggles_an_existing_local_favorite_off() {
    let harness = Harness::start().await;
    let mut shown = gallery(-2);
    harness
        .data
        .modify_favorite(&mut shown, -1, "")
        .await
        .unwrap();
    assert!(
        !harness
            .data
            .modify_favorite(&mut shown, -1, "")
            .await
            .unwrap()
    );
    assert_eq!(shown.favorite_slot, -2);
    assert!(!harness.data.is_local_favorite(shown.gallery_id).unwrap());
}

#[tokio::test]
async fn a_cloud_category_is_set_with_its_name_and_note() {
    let harness = Harness::with(
        &[("fav_cat_2", Value::String("Shelf".to_owned()))],
        crate::support::site,
    )
    .await;
    let mut shown = gallery(-2);
    assert!(
        harness
            .data
            .modify_favorite(&mut shown, 2, "my note")
            .await
            .unwrap()
    );
    assert_eq!(shown.favorite_slot, 2);
    assert_eq!(shown.favorite_name.as_deref(), Some("Shelf"));
    assert_eq!(shown.favorite_note.as_deref(), Some("my note"));
    let body = harness.server.requests()[0].body_text();
    assert!(body.contains("favcat=2") && body.contains("favnote=my+note"));
}

#[tokio::test]
async fn a_slot_outside_the_range_changes_nothing() {
    let harness = Harness::start().await;
    let mut shown = gallery(-2);
    assert!(matches!(
        harness.data.modify_favorite(&mut shown, 10, "").await,
        Err(Error::InvalidInput)
    ));
    assert_eq!(shown.favorite_slot, -2);
    assert_eq!(harness.server.requests(), [] as [_; 0]);
}

#[tokio::test]
async fn a_request_that_fails_leaves_the_gallery_and_publishes_nothing() {
    let harness = Harness::offline().await;
    let mut shown = gallery(-2);
    let mut events = harness.data.favorite_events();
    assert!(matches!(
        harness.data.modify_favorite(&mut shown, 4, "").await,
        Err(Error::Engine(_))
    ));
    assert_eq!(shown.favorite_slot, -2);
    assert_eq!(shown.favorite_name, None);
    drop(harness);
    assert_eq!(next(&mut events).await, None);
}

#[tokio::test]
async fn a_status_updates_the_cached_detail_and_reaches_every_subscriber() {
    let harness = Harness::start().await;
    let detail =
        ehviewer_net::gallery::detail::parse(&crate::support::fixture("gallery_detail.html"))
            .unwrap();
    let gallery_id = detail.detail.gallery_info.gallery_id;
    harness.data.cache_detail(detail);
    let mut first = harness.data.favorite_events();
    let mut second = harness.data.favorite_events();
    let mut shown = gallery(-2);
    shown.gallery_id = gallery_id;
    harness
        .data
        .modify_favorite(&mut shown, 5, "Note")
        .await
        .unwrap();
    let status = FavoriteStatus::of(&shown);
    assert_eq!(next(&mut first).await, Some(status.clone()));
    assert_eq!(next(&mut second).await, Some(status));
    let page = harness.data.cached_detail(gallery_id).unwrap();
    let cached = &page.detail.gallery_info;
    assert_eq!(cached.favorite_slot, 5);
    assert_eq!(cached.favorite_name.as_deref(), Some("Favorites 5"));
    assert_eq!(cached.favorite_note.as_deref(), Some("Note"));
}

#[tokio::test]
async fn a_status_stores_the_slot_of_the_stored_gallery() {
    let harness = Harness::start().await;
    let mut shown = gallery(-2);
    harness.data.record_history(&shown).unwrap();
    harness
        .data
        .modify_favorite(&mut shown, 7, "")
        .await
        .unwrap();
    let stored = library::gallery(&harness.store(), shown.gallery_id)
        .unwrap()
        .unwrap();
    assert_eq!(stored.favorite_slot, 7);
}

#[tokio::test]
async fn a_subscriber_that_falls_behind_misses_the_oldest_statuses() {
    let harness = Harness::start().await;
    let mut events = harness.data.favorite_events();
    for gallery_id in 0..70 {
        let mut shown = gallery(-2);
        shown.gallery_id = gallery_id;
        harness
            .data
            .modify_favorite(&mut shown, -1, "")
            .await
            .unwrap();
    }
    let first = next(&mut events).await.unwrap();
    assert!(first.gallery_id >= 6);
    let mut last = first;
    for _ in 0..(69 - last.gallery_id) {
        last = next(&mut events).await.unwrap();
    }
    assert_eq!(last.gallery_id, 69);
}

#[test]
fn a_status_is_the_favorite_state_of_a_gallery() {
    let mut shown = gallery(4);
    shown.favorite_name = Some("A".to_owned());
    shown.favorite_note = Some("B".to_owned());
    let status = FavoriteStatus::of(&shown);
    assert_eq!(
        (status.gallery_id, status.slot, status.name, status.note),
        (
            shown.gallery_id,
            4,
            Some("A".to_owned()),
            Some("B".to_owned())
        )
    );
    assert_eq!(Slot::from_id(status.slot), Some(Slot::Cloud(4)));
}

#[tokio::test]
async fn a_bulk_move_to_an_invalid_category_is_refused() {
    let harness = Harness::start().await;
    assert!(
        harness
            .data
            .run_favorite_batch(&plan(Action::MoveCloud), &listed(), 3, Some(12))
            .await
            .is_err()
    );
    assert_eq!(harness.server.requests(), [] as [_; 0]);
}

#[tokio::test]
async fn an_empty_batch_does_nothing() {
    let harness = Harness::start().await;
    harness
        .data
        .run_favorite_batch(&plan(Action::None), &listed(), 2, Some(2))
        .await
        .unwrap();
    assert_eq!(harness.server.requests(), [] as [_; 0]);
}

#[tokio::test]
async fn deleting_local_favorites_removes_the_local_rows() {
    let harness = Harness::start().await;
    let galleries = listed();
    harness.data.add_local_favorites(&galleries).unwrap();
    harness
        .data
        .run_favorite_batch(&plan(Action::DeleteLocal), &galleries[..1], -2, None)
        .await
        .unwrap();
    assert!(
        !harness
            .data
            .is_local_favorite(galleries[0].gallery_id)
            .unwrap()
    );
    assert!(
        harness
            .data
            .is_local_favorite(galleries[1].gallery_id)
            .unwrap()
    );
}

#[tokio::test]
async fn deleting_cloud_favorites_sends_one_bulk_deletion() {
    let harness = Harness::start().await;
    let galleries = listed();
    harness
        .data
        .run_favorite_batch(&plan(Action::DeleteCloud), &galleries, 4, None)
        .await
        .unwrap();
    let request = &harness.server.requests()[0];
    assert_eq!(request.target, "/favorites.php?favcat=4");
    assert!(request.body_text().contains("ddact=delete"));
}

#[tokio::test]
async fn moving_cloud_favorites_sends_one_bulk_move() {
    let harness = Harness::start().await;
    harness
        .data
        .run_favorite_batch(&plan(Action::MoveCloud), &listed(), 4, Some(6))
        .await
        .unwrap();
    assert!(
        harness.server.requests()[0]
            .body_text()
            .contains("ddact=fav6")
    );
}

#[tokio::test]
async fn saving_local_copies_stores_them_without_a_request() {
    let harness = Harness::start().await;
    let galleries = listed();
    harness
        .data
        .run_favorite_batch(&plan(Action::SaveLocal), &galleries, 4, Some(-2))
        .await
        .unwrap();
    assert!(
        harness
            .data
            .is_local_favorite(galleries[0].gallery_id)
            .unwrap()
    );
    assert_eq!(harness.server.requests(), [] as [_; 0]);
}

#[tokio::test]
async fn uploading_adds_each_gallery_then_removes_the_local_rows() {
    let harness = Harness::start().await;
    let galleries = listed();
    harness.data.add_local_favorites(&galleries[..1]).unwrap();
    harness
        .data
        .run_favorite_batch(
            &plan(Action::UploadThenRemoveLocal),
            &galleries[..1],
            -2,
            Some(7),
        )
        .await
        .unwrap();
    assert!(
        harness.server.requests()[0]
            .body_text()
            .contains("favcat=7")
    );
    assert!(
        !harness
            .data
            .is_local_favorite(galleries[0].gallery_id)
            .unwrap()
    );
}

#[tokio::test]
async fn a_failed_upload_keeps_the_local_rows() {
    let harness = Harness::offline().await;
    let galleries = listed();
    harness.data.add_local_favorites(&galleries[..1]).unwrap();
    assert!(
        harness
            .data
            .run_favorite_batch(
                &plan(Action::UploadThenRemoveLocal),
                &galleries[..1],
                -2,
                Some(7)
            )
            .await
            .is_err()
    );
    assert!(
        harness
            .data
            .is_local_favorite(galleries[0].gallery_id)
            .unwrap()
    );
}

#[tokio::test]
async fn a_batch_without_its_destination_or_with_an_extra_one_is_refused() {
    let harness = Harness::start().await;
    let galleries = listed();
    for (action, destination) in [
        (Action::DeleteCloud, Some(1)),
        (Action::UploadThenRemoveLocal, None),
        (Action::SaveLocal, None),
        (Action::MoveCloud, None),
    ] {
        assert!(matches!(
            harness
                .data
                .run_favorite_batch(&plan(action), &galleries, 1, destination)
                .await,
            Err(Error::InvalidInput)
        ));
    }
    assert_eq!(harness.server.requests(), [] as [_; 0]);
}

#[tokio::test]
async fn an_upload_the_site_does_not_take_keeps_the_local_rows() {
    let harness = Harness::with(&[], |_| Reply::status(503, "<html>unavailable</html>")).await;
    let galleries = listed();
    harness.data.add_local_favorites(&galleries[..1]).unwrap();
    assert!(
        harness
            .data
            .run_favorite_batch(
                &plan(Action::UploadThenRemoveLocal),
                &galleries[..1],
                -2,
                Some(7)
            )
            .await
            .is_err()
    );
    assert!(
        harness
            .data
            .is_local_favorite(galleries[0].gallery_id)
            .unwrap()
    );
}

#[tokio::test]
async fn a_bulk_move_reads_no_metadata_for_the_answered_page() {
    let harness = Harness::with(&[], |request| match request.path() {
        "/api.php" => Reply::status(500, "unavailable"),
        _ => site(request),
    })
    .await;
    harness
        .data
        .run_favorite_batch(&plan(Action::MoveCloud), &listed(), 4, Some(6))
        .await
        .unwrap();
    assert!(
        harness
            .server
            .requests()
            .iter()
            .all(|request| request.path() != "/api.php")
    );
}
