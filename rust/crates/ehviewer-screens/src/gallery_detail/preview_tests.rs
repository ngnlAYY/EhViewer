use std::collections::VecDeque;
use std::sync::Arc;

use ehviewer_domain::contracts::GalleryPreviewPage;

use ehviewer_domain::preview_paging::Load;
use ehviewer_thumbnail::request::Decode;
use tokio::sync::oneshot;

use super::previews::{Landed, Previews};
use super::tests::{fetched, loaded, pumped};
use super::{Body, Detail, GalleryDetailModel, LoadState};
use crate::env::Failure;
use crate::testing::{Host, previews, settle};
use crate::view::Since;

fn grid(model: &GalleryDetailModel) -> (Vec<bool>, LoadState) {
    let Body::Content(content) = model.view().body else {
        panic!("content")
    };
    let Detail::Loaded(loaded) = content.detail else {
        panic!("loaded")
    };
    let items = (0..model.preview_count())
        .map(|position| {
            model
                .preview(position)
                .is_some_and(|item| item.thumbnail.is_some())
        })
        .collect();
    (items, loaded.previews_state)
}

fn page(first: i32, count: i32) -> GalleryPreviewPage {
    GalleryPreviewPage {
        previews: previews(first, count),
        total: 10,
    }
}

async fn open(host: &Arc<Host>) -> GalleryDetailModel {
    loaded(host).await
}

#[tokio::test(start_paused = true)]
async fn the_grid_has_every_position_and_the_first_page_loaded() {
    let host = Host::new();
    let model = open(&host).await;
    let (items, state) = grid(&model);
    assert_eq!(items.len(), 10);
    assert_eq!(items.iter().filter(|loaded| **loaded).count(), 4);
    assert_eq!(state, LoadState::Idle);
}

#[tokio::test(start_paused = true)]
async fn a_preview_without_its_page_loads_the_pages_of_its_window() {
    let host = Host::new();
    host.details.settings.lock().unwrap().threads = 5;
    let mut model = open(&host).await;
    let (first, second) = (
        host.details.previews.expect(),
        host.details.previews.expect(),
    );
    model.preview_shown(9);
    settle().await;
    assert_eq!(*host.details.previewed.lock().unwrap(), [1, 2]);
    assert_eq!(grid(&model).1, LoadState::Loading);

    let held = model.preview_changes().revision();
    second.send(Ok(page(8, 2))).unwrap();
    first.send(Ok(page(4, 4))).unwrap();
    pumped(&mut model).await;
    let (items, state) = grid(&model);
    assert!(items.iter().all(|loaded| *loaded));
    assert_eq!(state, LoadState::Idle);
    assert_eq!(
        model.preview_changes().since(held),
        Since::Rows((4..10).collect())
    );
    assert_eq!(model.preview(10), None);
    assert!(host.details.warmed.lock().unwrap().is_empty());
}

#[tokio::test(start_paused = true)]
async fn the_download_threads_limit_how_many_pages_load_at_once() {
    let host = Host::new();
    host.details.settings.lock().unwrap().threads = 1;
    let mut model = open(&host).await;
    let (first, second) = (
        host.details.previews.expect(),
        host.details.previews.expect(),
    );
    model.preview_shown(9);
    settle().await;
    assert_eq!(*host.details.previewed.lock().unwrap(), [1]);
    first.send(Ok(page(4, 4))).unwrap();
    pumped(&mut model).await;
    assert_eq!(grid(&model).1, LoadState::Loading);
    settle().await;
    assert_eq!(*host.details.previewed.lock().unwrap(), [1, 2]);
    second.send(Ok(page(8, 2))).unwrap();
    pumped(&mut model).await;
    assert!(grid(&model).0.iter().all(|loaded| *loaded));
}

#[tokio::test(start_paused = true)]
async fn a_fast_scroll_reads_the_threads_and_then_only_near_the_last_position() {
    let host = Host::new();
    host.details.settings.lock().unwrap().threads = 2;
    let mut model = long(&host).await;

    let answers = (0..20).map(|_| host.details.previews.expect()).collect();
    for preview_page in 1..20 {
        model.previews_in_view(preview_page * 4, preview_page * 4);
        model.preview_shown(preview_page * 4);
    }
    settle().await;
    assert_eq!(*host.details.previewed.lock().unwrap(), [1, 2]);

    answer_every_read(&host, &mut model, answers).await;
    let read = host.details.previewed.lock().unwrap().clone();
    assert!(read[2..].iter().all(|page| *page >= 17), "{read:?}");
    assert!(read.contains(&19));
    assert_eq!(grid(&model).1, LoadState::Idle);
}

/// Answers each read of a grid of four to a page until none is left.
async fn answer_every_read(
    host: &Host,
    model: &mut GalleryDetailModel,
    mut answers: VecDeque<oneshot::Sender<Result<GalleryPreviewPage, Failure>>>,
) {
    settle().await;
    let mut answered = 0;
    loop {
        let next = host
            .details
            .previewed
            .lock()
            .unwrap()
            .get(answered)
            .copied();
        let Some(preview_page) = next else { break };
        let answer = answers.pop_front().unwrap();
        answer.send(Ok(page(preview_page * 4, 4))).unwrap();
        answered += 1;
        pumped(model).await;
        settle().await;
    }
}

/// A grid of 80 positions, four to a preview page.
async fn long(host: &Arc<Host>) -> GalleryDetailModel {
    let mut model = open(host).await;
    let mut next = fetched();
    Arc::make_mut(&mut next.page).previews.total = 80;
    let refreshed = host.details.fetches.expect();
    model.refresh();
    refreshed.send(Ok(next)).unwrap();
    pumped(&mut model).await;
    model
}

#[tokio::test(start_paused = true)]
async fn every_page_of_the_positions_in_view_is_read() {
    let host = Host::new();
    host.details.settings.lock().unwrap().threads = 1;
    let mut model = long(&host).await;
    let answers = (0..20).map(|_| host.details.previews.expect()).collect();
    model.previews_in_view(40, 59);
    for position in 40..60 {
        model.preview_shown(position);
    }
    answer_every_read(&host, &mut model, answers).await;
    assert!(grid(&model).0[40..60].iter().all(|loaded| *loaded));
    assert_eq!(grid(&model).1, LoadState::Idle);
}

#[tokio::test(start_paused = true)]
async fn a_panic_inside_a_read_fails_its_page_and_the_queue_goes_on() {
    let host = Host::new();
    host.details.settings.lock().unwrap().threads = 1;
    let mut model = open(&host).await;
    let (first, second) = (
        host.details.previews.expect(),
        host.details.previews.expect(),
    );
    model.preview_shown(9);
    settle().await;
    // The scripted read panics when its answer is gone.
    drop(first);
    pumped(&mut model).await;
    settle().await;
    assert_eq!(*host.details.previewed.lock().unwrap(), [1, 2]);
    second.send(Ok(page(8, 2))).unwrap();
    pumped(&mut model).await;
    assert!(matches!(grid(&model).1, LoadState::Failed(_)));

    let again = host.details.previews.expect();
    model.retry_previews();
    settle().await;
    again.send(Ok(page(4, 4))).unwrap();
    pumped(&mut model).await;
    let (items, state) = grid(&model);
    assert!(items.iter().all(|loaded| *loaded));
    assert_eq!(state, LoadState::Idle);
}

#[tokio::test(start_paused = true)]
async fn aggressive_preloading_stores_each_new_preview_in_the_disk_cache() {
    let host = Host::new();
    let mut model = open(&host).await;
    let answer = host.details.previews.expect();
    model.preview_shown(5);
    settle().await;
    host.details.settings.lock().unwrap().aggressive = true;
    answer.send(Ok(page(4, 4))).unwrap();
    pumped(&mut model).await;
    settle().await;
    let warmed = host.details.warmed.lock().unwrap().clone();
    assert_eq!(warmed.len(), 4);
    assert!(
        warmed
            .iter()
            .all(|request| request.decode == Decode::Discard)
    );
}

#[tokio::test(start_paused = true)]
async fn a_failed_load_shows_and_a_retry_reads_the_window_again() {
    let host = Host::new();
    let mut model = open(&host).await;
    let answer = host.details.previews.expect();
    model.preview_shown(5);
    settle().await;
    answer.send(Err(Failure::new("offline"))).unwrap();
    pumped(&mut model).await;
    assert_eq!(grid(&model).1, LoadState::Failed(Failure::new("offline")));

    let again = host.details.previews.expect();
    model.retry_previews();
    settle().await;
    again.send(Ok(page(4, 4))).unwrap();
    pumped(&mut model).await;
    assert_eq!(grid(&model).1, LoadState::Idle);
    let drawn = model.base.changes().revision();
    model.retry_previews();
    model.preview_shown(0);
    settle().await;
    assert_eq!(model.base.changes().revision(), drawn);
    assert_eq!(host.details.previewed.lock().unwrap().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn every_failed_window_stays_failed_until_a_retry_reads_them_all() {
    let host = Host::new();
    host.details.settings.lock().unwrap().threads = 1;
    let mut model = open(&host).await;
    let first = host.details.previews.expect();
    model.preview_shown(5);
    settle().await;
    let second = host.details.previews.expect();
    model.preview_shown(9);
    settle().await;
    first.send(Err(Failure::new("offline"))).unwrap();
    pumped(&mut model).await;
    second.send(Ok(page(8, 2))).unwrap();
    pumped(&mut model).await;
    assert_eq!(grid(&model).1, LoadState::Failed(Failure::new("offline")));

    let again = host.details.previews.expect();
    model.retry_previews();
    settle().await;
    again.send(Ok(page(4, 4))).unwrap();
    pumped(&mut model).await;
    let (items, state) = grid(&model);
    assert!(items.iter().all(|loaded| *loaded));
    assert_eq!(state, LoadState::Idle);
}

#[tokio::test(start_paused = true)]
async fn a_load_of_the_replaced_grid_does_not_land_in_the_new_one() {
    let host = Host::new();
    let mut model = open(&host).await;
    let old = host.details.previews.expect();
    model.preview_shown(5);
    settle().await;

    let refreshed = host.details.fetches.expect();
    model.refresh();
    let mut next = fetched();
    Arc::make_mut(&mut next.page).previews.previews = previews(0, 3);
    refreshed.send(Ok(next)).unwrap();
    pumped(&mut model).await;

    old.send(Ok(page(4, 4))).unwrap();
    pumped(&mut model).await;
    let (items, _) = grid(&model);
    assert_eq!(items.iter().filter(|loaded| **loaded).count(), 3);
}

#[tokio::test(start_paused = true)]
async fn a_preview_near_the_edge_loads_the_next_page_and_pages_in_flight_are_not_read_twice() {
    let host = Host::new();
    let mut model = open(&host).await;
    let answer = host.details.previews.expect();
    model.preview_shown(3);
    model.preview_shown(3);
    settle().await;
    assert_eq!(*host.details.previewed.lock().unwrap(), [1]);
    answer.send(Ok(page(4, 4))).unwrap();
    pumped(&mut model).await;

    let last = host.details.previews.expect();
    model.preview_shown(4);
    model.preview_shown(7);
    settle().await;
    last.send(Ok(page(8, 2))).unwrap();
    pumped(&mut model).await;
    assert!(grid(&model).0.iter().all(|loaded| *loaded));
    assert_eq!(*host.details.previewed.lock().unwrap(), [1, 2]);

    model.preview_shown(7);
    model.preview_shown(-1);
    model.preview_shown(10);
    settle().await;
    assert_eq!(host.details.previewed.lock().unwrap().len(), 2);
}

#[test]
fn the_previews_before_a_shown_one_load_when_there_is_a_gap() {
    let mut loaded = Previews::new(&page(0, 4));
    assert!(loaded.is_of(&page(0, 4)));
    loaded.landed(Landed {
        grid: 0,
        page: 2,
        result: Ok(previews(8, 2)),
    });
    assert_eq!(loaded.wanted(8), [(Load::Prepend, 8)]);
    assert_eq!(loaded.wanted(5), [(Load::Refresh, 3)]);
    assert_eq!(loaded.pages_of(Load::Prepend, 8), [1]);
    assert_eq!(loaded.failed_pages(), [] as [i32; 0]);
}

#[tokio::test(start_paused = true)]
async fn the_previews_around_a_shown_one_are_prefetched() {
    let host = Host::new();
    let mut model = open(&host).await;
    let (first, second) = (
        host.details.previews.expect(),
        host.details.previews.expect(),
    );
    model.preview_shown(9);
    settle().await;
    first.send(Ok(page(4, 4))).unwrap();
    second.send(Ok(page(8, 2))).unwrap();
    pumped(&mut model).await;
    let keys = |index| {
        model
            .prefetch(index)
            .into_iter()
            .map(|request| request.url)
            .collect::<Vec<_>>()
    };
    assert_eq!(keys(2), ["https://t/0.jpg", "https://t/8.jpg"]);
    assert_eq!(keys(9), ["https://t/3.jpg", "https://t/9.jpg"]);
    assert_eq!(keys(20).len(), 1);
}
