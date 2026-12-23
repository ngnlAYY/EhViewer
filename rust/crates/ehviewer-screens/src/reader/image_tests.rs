use std::sync::Arc;

use ehviewer_reader::page::PageStatus;
use ehviewer_reader::picture::{Image, Size};

use super::ReaderModel;
use super::tests::{body, lock_pages, reading_pages, target};
use crate::navigator::{Context, EntryId, Model as _};
use crate::testing::{Host, decoded, gallery, loader, opened, settle};
use crate::view::{Changes, Since};

/// The image the viewer draws of page `index`: the one it shows, pinned.
fn page_image(model: &mut ReaderModel, index: usize) -> Option<Arc<Image>> {
    let PageStatus::Ready(image) = model.pages().get(index)?.status() else {
        return None;
    };
    model.pin_image(index, image.id()).then_some(image)
}

#[tokio::test(start_paused = true)]
async fn a_visible_page_is_requested_and_its_image_stays_pinned_until_released() {
    let host = Host::new();
    let (mut model, loader, pages) = reading_pages(&host, 4, 0).await;
    assert!(page_image(&mut model, 2).is_none());
    model.page_visible(2);
    pages.store(&loader, 2);
    decoded(&loader, 2).await;

    let image = page_image(&mut model, 2).expect("the page is decoded");
    assert_eq!((image.size().width, image.size().height), (1, 1));
    assert_eq!(image.users(), 2);
    let again = page_image(&mut model, 2).expect("the same image");
    assert!(Arc::ptr_eq(&image, &again));
    assert_eq!(image.users(), 2);
    assert!(page_image(&mut model, 9).is_none());

    model.page_released(2);
    assert_eq!(image.users(), 1);
    model.page_released(2);
    assert!(matches!(model.pages()[2].status(), PageStatus::Ready(_)));
}

#[tokio::test(start_paused = true)]
async fn a_page_decoded_ahead_changes_the_screen_and_asking_for_it_changes_nothing() {
    let host = Host::new();
    let (loader, pages) = loader(4, Some(5), 0);
    let answer = host.readers.galleries.expect();
    let changes = Changes::new();
    let context = Context {
        id: EntryId::new(1),
        env: host.clone(),
        changes: changes.clone(),
    };
    let mut model = ReaderModel::new(&context, &target(-1), None);
    assert!(answer.send(opened(loader.clone(), gallery(5))).is_ok());
    settle().await;
    model.pump();
    pages.store(&loader, 0);
    decoded(&loader, 0).await;
    settle().await;
    model.pump();
    let shown = changes.revision();

    // The loader decodes the page after the shown one before the viewer asks.
    pages.store(&loader, 1);
    decoded(&loader, 1).await;
    settle().await;
    model.pump();
    let ahead = changes.revision();
    assert!(ahead > shown);
    assert!(matches!(model.pages()[1].status(), PageStatus::Ready(_)));

    model.page_visible(1);
    settle().await;
    model.pump();
    assert_eq!(changes.revision(), ahead);
}

#[tokio::test(start_paused = true)]
async fn pinning_and_pixels_require_the_ready_image_identity() {
    let host = Host::new();
    let (mut model, loader, pages) = reading_pages(&host, 3, 0).await;
    pages.store(&loader, 1);
    decoded(&loader, 1).await;
    let PageStatus::Ready(image) = loader.pages()[1].status() else {
        panic!("the page is decoded")
    };
    let id = image.id();

    assert!(!model.pin_image(1, id + 1));
    assert!(model.pinned_image(1, id).is_none());
    assert_eq!(image.users(), 1);

    assert!(model.pin_image(1, id));
    assert!(model.pinned_image(1, id).is_some());
    assert_eq!(image.users(), 2);
    model.page_released(1);
    assert_eq!(image.users(), 1);
    assert!(model.pinned_image(1, id).is_none());
}

#[tokio::test(start_paused = true)]
async fn a_new_image_of_a_page_replaces_the_pinned_one() {
    let host = Host::new();
    let (mut model, loader, pages) = reading_pages(&host, 3, 0).await;
    pages.store(&loader, 1);
    decoded(&loader, 1).await;
    let first = page_image(&mut model, 1).expect("decoded");
    model.retry(1, false);
    pages.store(&loader, 1);
    decoded(&loader, 1).await;
    let second = page_image(&mut model, 1).expect("decoded again");
    assert_ne!(first.id(), second.id());
    assert_eq!(first.users(), 0);
    assert_eq!(second.users(), 2);
}

#[tokio::test(start_paused = true)]
async fn releasing_the_last_user_of_an_evicted_image_lets_the_page_wait_again() {
    let host = Host::new();
    let (mut model, loader, pages) = reading_pages(&host, 3, 0).await;
    pages.store(&loader, 0);
    decoded(&loader, 0).await;
    let image = page_image(&mut model, 0).expect("decoded");
    pages.stored.lock().unwrap().clear();
    loader.restart();
    assert!(matches!(model.pages()[0].status(), PageStatus::Wait));
    assert_eq!(image.users(), 1);
    model.page_released(0);
    assert_eq!(image.users(), 0);
}

#[tokio::test(start_paused = true)]
async fn showing_a_page_moves_the_slider_and_requests_nothing() {
    let host = Host::new();
    let (mut model, _loader, pages) = reading_pages(&host, 6, 0).await;
    assert_eq!(lock_pages(&pages.fetched), [(0, false, false)]);
    model.page_shown(3);
    assert_eq!(body(&model).slider, 4);
    assert_eq!(lock_pages(&pages.fetched), [(0, false, false)]);
}

#[tokio::test(start_paused = true)]
async fn an_image_released_in_the_viewer_keeps_the_decode_of_the_next_one() {
    let host = Host::new();
    let (mut model, loader, pages) = reading_pages(&host, 3, 0).await;
    model.page_visible(1);
    pages.store(&loader, 1);
    decoded(&loader, 1).await;
    let first = page_image(&mut model, 1).expect("decoded");
    model.image_released(1, first.id() + 1);
    assert_eq!(first.users(), 2, "another image's release leaves the pin");

    model.retry(1, false);
    pages.store(&loader, 1);
    model.image_released(1, first.id());
    assert_eq!(first.users(), 0);
    decoded(&loader, 1).await;
    let second = page_image(&mut model, 1).expect("decoded again");
    assert_ne!(first.id(), second.id());
    model.image_released(9, second.id());
}

#[tokio::test(start_paused = true)]
async fn a_page_that_left_the_viewer_is_decoded_when_it_returns() {
    let host = Host::new();
    let (mut model, loader, pages) = reading_pages(&host, 4, 0).await;
    model.page_visible(3);
    model.page_released(3);
    // Nobody holds the page and the reader is not near it.
    pages.store(&loader, 3);
    assert!(matches!(model.pages()[3].status(), PageStatus::Wait));
    model.page_visible(3);
    decoded(&loader, 3).await;
    assert_eq!(
        lock_pages(&pages.fetched)
            .iter()
            .filter(|(index, ..)| *index == 3)
            .count(),
        2
    );
}

#[tokio::test(start_paused = true)]
async fn a_page_keeps_its_size_while_its_image_is_away_and_lends_it_to_the_pages_never_decoded() {
    let host = Host::new();
    let (mut model, loader, pages) = reading_pages(&host, 3, 0).await;
    assert_eq!(model.page_size(1), None);
    model.page_visible(1);
    pages.store(&loader, 1);
    decoded(&loader, 1).await;
    model.pump();
    let size = Some(Size {
        width: 1,
        height: 1,
    });
    assert_eq!(model.page_size(1), size);
    assert_eq!(model.page_size(0), size);
    assert_eq!(model.page_size(2), size);
    pages.stored.lock().unwrap().clear();
    loader.restart();
    assert!(matches!(model.pages()[1].status(), PageStatus::Wait));
    assert_eq!(model.page_size(1), size);
}

#[tokio::test(start_paused = true)]
async fn a_page_change_marks_that_page_and_those_it_lends_its_size_to() {
    let host = Host::new();
    let (mut model, loader, pages) = reading_pages(&host, 4, 0).await;
    model.pump();
    let held = model.row_changes().revision();
    loader.notify_percent(0, 0.5);
    model.pump();
    assert_eq!(model.row_changes().since(held), Since::Rows(vec![0]));

    let held = model.row_changes().revision();
    model.page_visible(1);
    pages.store(&loader, 1);
    decoded(&loader, 1).await;
    model.pump();
    // The first decoded size is every page's.
    assert_eq!(
        model.row_changes().since(held),
        Since::Rows(vec![0, 1, 2, 3])
    );
}

#[tokio::test(start_paused = true)]
async fn nothing_is_pinned_before_the_pages_open() {
    let host = Host::new();
    let _answer = host.readers.galleries.expect();
    let mut model = crate::reader::ReaderModel::new(
        &super::tests::context(&host),
        &super::tests::target(0),
        None,
    );
    assert!(page_image(&mut model, 0).is_none());
    model.image_released(0, 1);
    model.page_released(0);
    model.page_visible(0);
}
