use ehviewer_screen_rules::list_paging::Load;
use ehviewer_thumbnail::request::Request;

use super::{LoadRequest, LoadState, PREFETCH_DISTANCE, Page, Paging};
use crate::env::{Failure, LoadError};
use crate::gallery_list::Row;
use crate::testing::gallery;

fn rows(gids: std::ops::Range<i64>) -> Vec<Row> {
    gids.map(|gid| Row {
        thumbnail: Request::gallery(&format!("key{gid}"), false, None),
        gallery: gallery(gid),
    })
    .collect()
}

fn page(gids: std::ops::Range<i64>, previous: Option<&str>, next: Option<&str>) -> Page {
    Page {
        rows: rows(gids),
        previous: previous.map(str::to_owned),
        next: next.map(str::to_owned),
    }
}

fn failure() -> LoadError {
    LoadError::Failed(Failure::new("offline"))
}

fn loaded(first: Page) -> Paging {
    let mut paging = Paging::new();
    paging.begin_refresh();
    paging.landed(Load::Refresh { keyed: false }, Ok(first));
    paging
}

fn gids(paging: &Paging) -> Vec<i64> {
    paging
        .rows()
        .iter()
        .map(|row| row.gallery.gallery_id)
        .collect()
}

#[test]
fn a_reload_replaces_the_rows_and_takes_the_cursors() {
    let mut paging = Paging::default();
    let request = paging.begin_refresh();
    assert_eq!(
        request,
        LoadRequest {
            load: Load::Refresh { keyed: false },
            key: None
        }
    );
    assert!(paging.refresh_state().is_loading());
    paging.landed(request.load, Ok(page(1..4, Some("a"), None)));
    assert_eq!(gids(&paging), [1, 2, 3]);
    assert!(paging.refresh_state().is_settled());
    assert!(!paging.prepend_state().end_reached());
    assert!(paging.append_state().end_reached());
}

#[test]
fn a_failed_reload_keeps_the_rows_and_retries_as_a_reload() {
    let mut paging = loaded(page(1..3, None, Some("n")));
    paging.begin_refresh();
    paging.landed(Load::Refresh { keyed: false }, Err(failure()));
    assert_eq!(gids(&paging), [1, 2]);
    assert_eq!(paging.refresh_state(), &LoadState::Error(failure()));
    assert!(paging.item_shown(0).is_none());
    let request = paging.retry().unwrap();
    assert_eq!(request.load, Load::Refresh { keyed: false });
    assert!(paging.retry().is_none());
}

#[test]
fn a_row_near_the_edges_starts_the_load_beyond_them_one_at_a_time() {
    let mut paging = loaded(page(0..30, Some("p"), Some("n")));
    assert!(
        paging
            .item_shown(PREFETCH_DISTANCE)
            .is_some_and(|request| request.load == Load::Append)
    );
    // The append is in flight: no other load starts.
    assert!(paging.item_shown(0).is_none());
    assert!(paging.append_state().is_loading());
    paging.landed(Load::Append, Ok(page(30..60, None, Some("m"))));
    assert_eq!(paging.rows().len(), 60);
    assert!(!paging.append_state().end_reached());

    let request = paging.item_shown(0).unwrap();
    assert_eq!(
        request,
        LoadRequest {
            load: Load::Prepend,
            key: Some("p".to_owned())
        }
    );
    paging.landed(Load::Prepend, Ok(page(100..110, None, None)));
    assert_eq!(gids(&paging)[..2], [100, 101]);
    assert!(paging.prepend_state().end_reached());
    assert!(paging.item_shown(0).is_none());
    // A row in the middle loads nothing.
    assert!(paging.item_shown(40).is_none());
    // Nothing is left to load at the end either: the next cursor is "m".
    assert!(paging.item_shown(69).is_some());
}

#[test]
fn a_list_without_neighbours_loads_nothing() {
    let mut paging = loaded(page(0..5, None, None));
    assert!(paging.item_shown(0).is_none());
    assert!(paging.item_shown(4).is_none());
    assert!(Paging::new().item_shown(0).is_none());
}

#[test]
fn failed_loads_before_and_after_keep_the_rows_and_retry_one_at_a_time() {
    let mut paging = loaded(page(0..5, Some("p"), Some("n")));
    let request = paging.item_shown(0).unwrap();
    assert_eq!(request.load, Load::Prepend);
    paging.landed(Load::Prepend, Err(failure()));
    assert_eq!(paging.prepend_state(), &LoadState::Error(failure()));
    // A failed side does not start again by itself.
    assert!(
        paging
            .item_shown(0)
            .is_none_or(|request| request.load == Load::Append)
    );
    assert!(paging.append_state().is_loading());
    paging.landed(Load::Append, Err(LoadError::NoHits));
    assert_eq!(gids(&paging), [0, 1, 2, 3, 4]);

    let request = paging.retry().unwrap();
    assert_eq!(
        (request.load, request.key.as_deref()),
        (Load::Prepend, Some("p"))
    );
    paging.landed(Load::Prepend, Err(failure()));
    paging.landed(Load::Prepend, Ok(page(10..12, None, None)));
    let request = paging.retry().unwrap();
    assert_eq!(
        (request.load, request.key.as_deref()),
        (Load::Append, Some("n"))
    );
    assert!(paging.retry().is_none());
    paging.landed(Load::Append, Ok(page(20..22, None, None)));
    assert!(paging.retry().is_none());
}

#[test]
fn a_gallery_that_moved_between_pages_is_listed_once() {
    // A ranking shifts between two requests, so a page repeats a gallery.
    let mut paging = loaded(page(10..15, Some("p"), Some("n")));
    paging.item_shown(4).unwrap();
    paging.landed(Load::Prepend, Ok(page(8..11, Some("q"), None)));
    assert_eq!(gids(&paging), [8, 9, 10, 11, 12, 13, 14]);
    paging.item_shown(6).unwrap();
    let mut repeating = page(14..17, None, Some("m"));
    repeating.rows.extend(rows(16..18));
    paging.landed(Load::Append, Ok(repeating));
    assert_eq!(gids(&paging), (8..18).collect::<Vec<_>>());
    assert!(!paging.append_state().end_reached());

    // A page with nothing new still moves the cursor on.
    let request = paging.item_shown(9).unwrap();
    assert_eq!(request.key.as_deref(), Some("m"));
    paging.landed(Load::Append, Ok(page(8..10, None, None)));
    assert_eq!(paging.rows().len(), 10);
    assert!(paging.append_state().end_reached());
}

#[test]
fn a_reload_supersedes_loads_in_flight() {
    let mut paging = loaded(page(0..30, Some("p"), Some("n")));
    paging.item_shown(25).unwrap();
    assert!(paging.append_state().is_loading());
    paging.begin_refresh();
    assert!(!paging.append_state().is_loading());
    assert!(!paging.prepend_state().is_loading());
    assert!(paging.refresh_state().is_loading());
    assert!(paging.retry().is_none());
}
