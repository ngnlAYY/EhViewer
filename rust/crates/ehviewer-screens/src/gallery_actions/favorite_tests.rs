use super::tests::{actions, pumped};
use super::{Choice, GalleryActions, NOTE_LIMIT, Notice, Sheet};
use crate::env::Failure;
use crate::testing::{Host, gallery, settle};

fn changed(host: &Host) -> Vec<(i64, i32, String)> {
    host.details.changed.lock().unwrap().clone()
}

#[tokio::test(start_paused = true)]
async fn signed_out_the_gallery_joins_the_local_favorites() {
    let host = Host::new();
    *host.details.signed_in.lock().unwrap() = false;
    let answer = host.details.changes.expect();
    let mut actions = actions(&host);
    actions.open(gallery(1));
    actions.pick(Choice::Favorite);
    assert_eq!(actions.view().sheet, None);
    assert_eq!(changed(&host), [(1, -1, String::new())]);
    answer.send(Ok(true)).unwrap();
    pumped(&mut actions).await;
    assert_eq!(actions.view().notice, Some(Notice::Favorited));
}

#[tokio::test(start_paused = true)]
async fn the_default_slot_is_applied_without_asking_and_a_failure_is_said() {
    let host = Host::new();
    *host.details.default_slot.lock().unwrap() = 3;
    let answer = host.details.changes.expect();
    let mut actions = actions(&host);
    actions.open(gallery(1));
    actions.pick(Choice::Favorite);
    assert_eq!(changed(&host), [(1, 3, String::new())]);
    answer.send(Err(Failure::new("site"))).unwrap();
    pumped(&mut actions).await;
    assert_eq!(actions.view().notice, Some(Notice::FavoriteFailed));
}

#[tokio::test(start_paused = true)]
async fn without_a_default_slot_the_sheet_asks_where_and_takes_the_note() {
    let host = Host::new();
    let answer = host.details.changes.expect();
    let mut actions = actions(&host);
    actions.pick_favorite_slot(0, "");
    actions.open(gallery(1));
    actions.pick(Choice::Favorite);
    let Some(Sheet::FavoriteSlot {
        names,
        remove_row,
        current,
        note,
        ..
    }) = actions.view().sheet
    else {
        panic!("the slot is asked");
    };
    assert_eq!(names.len(), 10);
    assert_eq!((remove_row, current, note.as_str()), (false, -2, ""));

    actions.pick_favorite_slot(11, "x");
    assert!(actions.view().sheet.is_some());
    let long = "n".repeat(NOTE_LIMIT + 5);
    // The counter does not cut the note: it is sent as typed.
    actions.pick_favorite_slot(1, &long);
    assert_eq!(actions.view().sheet, None);
    assert_eq!(changed(&host), [(1, 0, long)]);
    answer.send(Ok(true)).unwrap();
    pumped(&mut actions).await;
    assert_eq!(actions.view().notice, Some(Notice::Favorited));
}

#[tokio::test(start_paused = true)]
async fn the_note_of_a_cloud_favorite_loads_before_the_question() {
    let host = Host::new();
    let note = host.details.notes.expect();
    let answer = host.details.changes.expect();
    let mut actions = actions(&host);
    actions.open(gallery(1));
    if let Some(gallery) = actions.gallery.as_mut() {
        gallery.favorite_slot = 2;
    }
    actions.pick(Choice::Favorite);
    assert_eq!(actions.view().sheet, None);
    note.send(Ok("kept".to_owned())).unwrap();
    pumped(&mut actions).await;
    assert_eq!(
        actions.view().sheet,
        Some(Sheet::FavoriteSlot {
            names: (0..10).map(|slot| format!("Favorites {slot}")).collect(),
            remove_row: true,
            current: 2,
            local: false,
            note: "kept".to_owned(),
        })
    );
    actions.pick_favorite_slot(0, "");
    assert_eq!(changed(&host), [(1, -2, String::new())]);
    answer.send(Ok(false)).unwrap();
    pumped(&mut actions).await;
    assert_eq!(actions.view().notice, Some(Notice::Favorited));
}

#[tokio::test(start_paused = true)]
async fn a_note_that_fails_to_load_says_so_and_a_dismissed_question_says_nothing() {
    let host = Host::new();
    let failed = host.details.notes.expect();
    let mut actions = actions(&host);
    actions.open(gallery(1));
    if let Some(gallery) = actions.gallery.as_mut() {
        gallery.favorite_slot = 2;
    }
    actions.pick(Choice::Favorite);
    failed.send(Err(Failure::new("offline"))).unwrap();
    pumped(&mut actions).await;
    assert_eq!(actions.view().notice, Some(Notice::FavoriteFailed));
    actions.dismiss_notice();

    let late = host.details.notes.expect();
    actions.open(gallery(1));
    if let Some(gallery) = actions.gallery.as_mut() {
        gallery.favorite_slot = 2;
    }
    actions.pick(Choice::Favorite);
    actions.dismiss();
    late.send(Ok("late".to_owned())).unwrap();
    pumped(&mut actions).await;
    assert_eq!(actions.view().sheet, None);
    assert_eq!(actions.view().notice, None);
}

#[tokio::test(start_paused = true)]
async fn the_note_of_one_gallery_does_not_answer_for_another() {
    let host = Host::new();
    let first = host.details.notes.expect();
    let mut actions = actions(&host);
    let ask = |actions: &mut GalleryActions, gid| {
        actions.open(gallery(gid));
        if let Some(gallery) = actions.gallery.as_mut() {
            gallery.favorite_slot = 2;
        }
        actions.pick(Choice::Favorite);
        assert_eq!(actions.view().sheet, None);
    };
    ask(&mut actions, 1);
    actions.open(gallery(2));
    // The load of a dropped question may be gone already.
    let _ = first.send(Ok("first".to_owned()));
    pumped(&mut actions).await;
    assert!(matches!(actions.view().sheet, Some(Sheet::Actions { .. })));

    let second = host.details.notes.expect();
    ask(&mut actions, 2);
    let third = host.details.notes.expect();
    ask(&mut actions, 3);
    let _ = second.send(Ok("second".to_owned()));
    third.send(Ok("third".to_owned())).unwrap();
    pumped(&mut actions).await;
    let Some(Sheet::FavoriteSlot { note, .. }) = actions.view().sheet else {
        panic!("the slot is asked");
    };
    assert_eq!(note, "third");
}

#[tokio::test(start_paused = true)]
async fn a_cloud_favorite_that_is_also_local_is_marked_so() {
    let host = Host::new();
    *host.details.local_favorite.lock().unwrap() = true;
    let mut actions = actions(&host);
    let mut favorite = gallery(1);
    favorite.favorite_slot = 3;
    favorite.favorite_note = Some(String::new());
    actions.favorite(favorite);
    assert!(matches!(
        actions.view().sheet,
        Some(Sheet::FavoriteSlot {
            current: 3,
            local: true,
            ..
        })
    ));
}

#[tokio::test(start_paused = true)]
async fn removing_a_favorite_says_whether_it_worked() {
    let host = Host::new();
    let removed = host.details.changes.expect();
    let failed = host.details.changes.expect();
    let mut actions = actions(&host);
    let mut favorite = gallery(1);
    favorite.favorite_slot = 4;
    actions.open(favorite.clone());
    actions.pick(Choice::Unfavorite);
    assert_eq!(changed(&host), [(1, -2, String::new())]);
    removed.send(Ok(false)).unwrap();
    pumped(&mut actions).await;
    assert_eq!(actions.view().notice, Some(Notice::Unfavorited));

    actions.open(favorite);
    actions.pick(Choice::Unfavorite);
    failed.send(Err(Failure::new("site"))).unwrap();
    pumped(&mut actions).await;
    assert_eq!(actions.view().notice, Some(Notice::UnfavoriteFailed));
}

#[tokio::test(start_paused = true)]
async fn a_favorite_button_says_what_the_answer_says() {
    let host = Host::new();
    *host.details.default_slot.lock().unwrap() = 3;
    let answer = host.details.changes.expect();
    let mut actions = actions(&host);
    actions.favorite(gallery(1));
    assert_eq!(changed(&host), [(1, 3, String::new())]);
    answer.send(Ok(false)).unwrap();
    pumped(&mut actions).await;
    assert_eq!(actions.view().notice, Some(Notice::Unfavorited));
    assert_eq!(
        actions.gallery.as_ref().map(|gallery| gallery.gallery_id),
        Some(1)
    );
}

#[tokio::test(start_paused = true)]
async fn a_download_button_asks_to_remove_with_the_listed_title() {
    let host = Host::new();
    host.downloads
        .configure(|options| options.japanese_title = true);
    let mut actions = actions(&host);
    let mut japanese = gallery(1);
    japanese.title_japanese = Some("nihongo".to_owned());
    actions.remove(japanese);
    assert_eq!(
        actions.view().sheet,
        Some(Sheet::ConfirmRemove {
            title: "gallery 1".to_owned(),
            remove_files: false
        })
    );
}

#[tokio::test(start_paused = true)]
async fn a_favorite_change_goes_on_after_the_screen_is_left() {
    let host = Host::new();
    let answer = host.details.changes.expect();
    let mut actions = actions(&host);
    let mut favorite = gallery(1);
    favorite.favorite_slot = 4;
    actions.open(favorite);
    actions.pick(Choice::Unfavorite);
    drop(actions);
    settle().await;
    assert!(answer.send(Ok(false)).is_ok());
}
