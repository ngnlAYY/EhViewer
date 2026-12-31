use ehviewer_domain::gallery_versions::VersionKey;
use ehviewer_storage::library;

use crate::support::{Harness, NOW_MILLIS, listed};

#[tokio::test]
async fn a_gallery_that_was_not_read_stops_at_the_first_page() {
    let harness = Harness::start().await;
    assert_eq!(harness.data.read_page(listed()[0].gallery_id).unwrap(), 0);
}

#[tokio::test]
async fn the_page_the_reader_stopped_at_is_stored_and_replaced() {
    let harness = Harness::start().await;
    let gid = listed()[0].gallery_id;
    harness.data.record_history(&listed()[0]).unwrap();
    harness.data.put_read_page(gid, 7).unwrap();
    assert_eq!(harness.data.read_page(gid).unwrap(), 7);
    harness.data.put_read_page(gid, 3).unwrap();
    assert_eq!(harness.data.read_page(gid).unwrap(), 3);
}

#[tokio::test]
async fn the_last_position_announced_is_the_one_stored() {
    let harness = Harness::start().await;
    let gid = listed()[0].gallery_id;
    harness.data.record_history(&listed()[0]).unwrap();
    for _ in 0..50 {
        let mut reads = harness.data.read_events();
        std::thread::scope(|scope| {
            for page in 0..8 {
                let data = &harness.data;
                scope.spawn(move || data.put_read_page(gid, page).unwrap());
            }
        });
        let last = std::iter::from_fn(|| reads.try_recv().ok()).last();
        assert_eq!(last, Some((gid, harness.data.read_page(gid).unwrap())));
    }
}

#[tokio::test]
async fn a_noted_page_is_read_at_once_and_announced_once_stored() {
    let harness = Harness::start().await;
    let galleries = listed();
    let gid = galleries[0].gallery_id;
    harness.data.record_history(&galleries[0]).unwrap();
    harness.data.put_read_page(gid, 3).unwrap();
    let mut reads = harness.data.read_events();
    harness.data.note_read_page(gid, 6);
    assert_eq!(harness.data.read_page(gid).unwrap(), 6);
    let pages = harness
        .data
        .read_pages(&[gid, galleries[1].gallery_id])
        .unwrap();
    assert_eq!(pages.into_iter().collect::<Vec<_>>(), [(gid, 6)]);
    assert!(reads.try_recv().is_err());

    // The latest noted page is stored once, however many calls ask for it.
    harness.data.note_read_page(gid, 7);
    harness.data.store_noted_page(gid).unwrap();
    harness.data.store_noted_page(gid).unwrap();
    assert_eq!(harness.data.read_page(gid).unwrap(), 7);
    assert_eq!(reads.try_recv().unwrap(), (gid, 7));
    assert!(reads.try_recv().is_err());
}

#[tokio::test]
async fn a_noted_page_that_cannot_be_stored_is_forgotten() {
    let harness = Harness::start().await;
    let gid = listed()[0].gallery_id;
    let mut reads = harness.data.read_events();
    harness.data.note_read_page(gid, 6);
    assert_eq!(harness.data.read_page(gid).unwrap(), 6);
    assert!(harness.data.store_noted_page(gid).is_err());
    assert_eq!(harness.data.read_page(gid).unwrap(), 0);
    assert!(reads.try_recv().is_err());
}

#[tokio::test]
async fn an_adopted_page_is_stored_only_where_there_is_none() {
    let harness = Harness::start().await;
    let gid = listed()[0].gallery_id;
    let mut reads = harness.data.read_events();
    assert!(harness.data.adopt_read_page(gid, 4).is_err());
    assert!(reads.try_recv().is_err());
    harness.data.record_history(&listed()[0]).unwrap();
    harness.data.adopt_read_page(gid, 4).unwrap();
    assert_eq!(harness.data.read_page(gid).unwrap(), 4);
    assert_eq!(reads.try_recv().unwrap(), (gid, 4));
    harness.data.adopt_read_page(gid, 9).unwrap();
    assert_eq!(harness.data.read_page(gid).unwrap(), 4);
    assert_eq!(reads.try_recv().unwrap(), (gid, 4));
    // A page that waits to be stored counts as the gallery's.
    harness.data.note_read_page(gid, 6);
    harness.data.adopt_read_page(gid, 9).unwrap();
    assert_eq!(reads.try_recv().unwrap(), (gid, 6));
}

#[tokio::test]
async fn every_gallery_of_the_history_and_the_local_favorites_has_its_version_key() {
    let harness = Harness::start().await;
    let galleries = listed();
    assert_eq!(harness.data.history_versions().unwrap(), Vec::new());
    harness.data.record_history(&galleries[0]).unwrap();
    harness.clock.set(NOW_MILLIS + 5_000);
    harness.data.record_history(&galleries[1]).unwrap();
    harness.data.add_local_favorites(&galleries[..1]).unwrap();
    let key = |gallery: &ehviewer_domain::contracts::GalleryItemSummary| VersionKey {
        gallery_id: gallery.gallery_id,
        token: gallery.token.clone(),
    };
    assert_eq!(
        harness.data.history_versions().unwrap(),
        [key(&galleries[1]), key(&galleries[0])]
    );
    assert_eq!(
        harness.data.local_favorite_versions().unwrap(),
        [key(&galleries[0])]
    );
}

#[tokio::test]
async fn a_visit_stores_the_gallery_and_a_history_row_at_the_current_time() {
    let harness = Harness::start().await;
    let gallery = &listed()[0];
    harness.data.record_history(gallery).unwrap();
    let store = harness.store();
    let rows = library::history(&store).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (rows[0].gid, rows[0].time),
        (gallery.gallery_id, NOW_MILLIS)
    );
    let stored = library::gallery(&store, gallery.gallery_id)
        .unwrap()
        .unwrap();
    assert_eq!(stored.token, gallery.token);
    assert_eq!(stored.title.as_deref(), Some(gallery.title.as_str()));
    assert_eq!(stored.title_jpn, gallery.title_japanese);
    assert_eq!(
        stored.thumb_key.as_deref(),
        Some(gallery.thumbnail_key.as_str())
    );
    assert_eq!(stored.category, gallery.category);
    assert_eq!(stored.posted.as_deref(), Some(gallery.posted.as_str()));
    assert_eq!(stored.uploader, gallery.uploader);
    assert_eq!(stored.simple_tags, Some(gallery.tags.clone()));
    assert_eq!(stored.pages, gallery.page_count);
    assert_eq!(stored.simple_language, gallery.language);
    assert_eq!(stored.favorite_slot, gallery.favorite_slot);
}

#[tokio::test]
async fn a_second_visit_moves_the_row_to_the_new_time() {
    let harness = Harness::start().await;
    let mut gallery = listed().remove(1);
    harness.data.record_history(&gallery).unwrap();
    harness.clock.set(NOW_MILLIS + 5_000);
    gallery.title = "Renamed".to_owned();
    harness.data.record_history(&gallery).unwrap();
    let store = harness.store();
    let rows = library::history(&store).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].time, NOW_MILLIS + 5_000);
    let stored = library::gallery(&store, gallery.gallery_id)
        .unwrap()
        .unwrap();
    assert_eq!(stored.title.as_deref(), Some("Renamed"));
}

#[tokio::test]
async fn local_favorites_are_added_with_their_times() {
    let harness = Harness::start().await;
    let galleries = listed();
    assert!(
        !harness
            .data
            .is_local_favorite(galleries[0].gallery_id)
            .unwrap()
    );
    harness.data.add_local_favorites(&galleries).unwrap();
    assert!(
        harness
            .data
            .is_local_favorite(galleries[0].gallery_id)
            .unwrap()
    );
    let rows = library::local_favorites(&harness.store()).unwrap();
    assert_eq!(rows.len(), 2);
}

#[tokio::test]
async fn the_engine_and_settings_are_the_ones_the_data_holds() {
    let harness = Harness::start().await;
    harness
        .data
        .engine()
        .follow_desktop_site(std::sync::Arc::new(|| true));
    assert_eq!(harness.data.settings().comment_threshold().unwrap(), -100);
}

#[tokio::test]
async fn local_favorites_page_newest_first_and_name_the_page_after() {
    let harness = Harness::start().await;
    let galleries = listed();
    harness.data.add_local_favorites(&galleries[..1]).unwrap();
    harness.clock.set(NOW_MILLIS + 5_000);
    harness.data.add_local_favorites(&galleries[1..]).unwrap();

    assert_eq!(harness.data.local_favorite_count().unwrap(), 2);
    let first = harness.data.local_favorites(None, 0, 1).unwrap();
    assert_eq!(first.next, Some(1));
    assert_eq!(first.galleries.len(), 1);
    assert_eq!(first.galleries[0].gallery_id, galleries[1].gallery_id);
    assert_eq!(first.galleries[0].title, galleries[1].title);
    assert_eq!(first.galleries[0].token, galleries[1].token);
    let second = harness.data.local_favorites(None, 1, 1).unwrap();
    assert_eq!(second.next, None);
    assert_eq!(second.galleries[0].gallery_id, galleries[0].gallery_id);
    let all = harness.data.local_favorites(None, 0, 20).unwrap();
    assert_eq!(all.next, None);
    assert_eq!(all.galleries.len(), 2);
}

#[tokio::test]
async fn a_keyword_narrows_the_local_favorites_by_title() {
    let harness = Harness::start().await;
    let galleries = listed();
    harness.data.add_local_favorites(&galleries).unwrap();
    let word = galleries[0]
        .title
        .split_whitespace()
        .max_by_key(|word| word.len())
        .unwrap()
        .to_owned();
    let found = harness.data.local_favorites(Some(&word), 0, 20).unwrap();
    assert!(
        found
            .galleries
            .iter()
            .any(|gallery| gallery.gallery_id == galleries[0].gallery_id)
    );
    let none = harness
        .data
        .local_favorites(Some("zzzzqqqq"), 0, 20)
        .unwrap();
    assert_eq!(none.galleries, [] as [_; 0]);
    assert_eq!(none.next, None);
    assert!(harness.data.local_favorites(Some("\""), 0, 20).is_err());
}

#[tokio::test]
async fn a_page_beyond_the_database_numbers_is_invalid() {
    let harness = Harness::start().await;
    let beyond = usize::try_from(i32::MAX).unwrap() + 1;
    assert!(harness.data.local_favorites(None, beyond, 20).is_err());
    assert!(harness.data.local_favorites(None, 0, beyond).is_err());
}

#[tokio::test]
async fn a_random_local_favorite_is_one_of_them() {
    let harness = Harness::start().await;
    assert_eq!(harness.data.random_local_favorite().unwrap(), None);
    let galleries = listed();
    harness.data.add_local_favorites(&galleries[..1]).unwrap();
    let chosen = harness.data.random_local_favorite().unwrap().unwrap();
    assert_eq!(chosen.gallery_id, galleries[0].gallery_id);
}

#[tokio::test]
async fn the_history_pages_newest_first_and_a_keyword_selects_by_title() {
    let harness = Harness::start().await;
    let galleries = listed();
    harness.data.record_history(&galleries[0]).unwrap();
    harness.clock.set(NOW_MILLIS + 1_000);
    harness.data.record_history(&galleries[1]).unwrap();

    let first = harness.data.history_first(None, 1).unwrap();
    assert_eq!(first.total, 2);
    assert_eq!(first.galleries.len(), 1);
    assert_eq!(first.galleries[0].gallery_id, galleries[1].gallery_id);
    assert_eq!(first.galleries[0].title, galleries[1].title);
    let key = first.next.expect("a second page");
    let second = harness
        .data
        .history_after(None, key, 1, first.total)
        .unwrap();
    assert_eq!(second.galleries[0].gallery_id, galleries[0].gallery_id);
    assert_eq!(second.next, None);

    let word = galleries[0]
        .title
        .split_whitespace()
        .max_by_key(|word| word.len())
        .unwrap();
    let found = harness.data.history_first(Some(word), 20).unwrap();
    assert!(
        found
            .galleries
            .iter()
            .any(|gallery| gallery.gallery_id == galleries[0].gallery_id)
    );
    let none = harness.data.history_first(Some("zzzqqqxxx"), 20).unwrap();
    assert_eq!((none.total, none.galleries.len()), (0, 0));
    assert!(harness.data.history_first(Some("\""), 20).is_err());
}

#[tokio::test]
async fn a_gallery_leaves_the_history_and_the_history_clears() {
    let harness = Harness::start().await;
    let galleries = listed();
    for gallery in &galleries {
        harness.data.record_history(gallery).unwrap();
    }
    harness
        .data
        .delete_history(galleries[0].gallery_id)
        .unwrap();
    let rest = harness.data.history_first(None, 20).unwrap();
    assert_eq!(rest.total, 1);
    assert_eq!(rest.galleries[0].gallery_id, galleries[1].gallery_id);
    harness.data.clear_history().unwrap();
    assert_eq!(harness.data.history_first(None, 20).unwrap().total, 0);
}

#[tokio::test]
async fn read_pages_batches_and_omits_unread_galleries() {
    let harness = Harness::start().await;
    let galleries = listed();
    assert!(harness.data.read_pages(&[]).unwrap().is_empty());
    harness.data.record_history(&galleries[0]).unwrap();
    harness
        .data
        .put_read_page(galleries[0].gallery_id, 9)
        .unwrap();
    let pages = harness
        .data
        .read_pages(&[galleries[0].gallery_id, galleries[1].gallery_id])
        .unwrap();
    assert_eq!(pages.len(), 1);
    assert_eq!(pages.get(&galleries[0].gallery_id), Some(&9));
}

#[tokio::test]
async fn a_stored_gallery_reads_back_as_its_summary() {
    let harness = Harness::start().await;
    let gallery = &listed()[0];
    assert_eq!(
        harness.data.stored_summary(gallery.gallery_id).unwrap(),
        None
    );
    harness.data.record_history(gallery).unwrap();
    let stored = harness
        .data
        .stored_summary(gallery.gallery_id)
        .unwrap()
        .expect("the history keeps the gallery");
    assert_eq!(
        (
            stored.gallery_id,
            stored.token,
            stored.title,
            stored.page_count
        ),
        (
            gallery.gallery_id,
            gallery.token.clone(),
            gallery.title.clone(),
            gallery.page_count
        )
    );
}
