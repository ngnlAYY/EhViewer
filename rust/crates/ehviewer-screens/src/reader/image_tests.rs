use std::sync::Arc;

use ehviewer_reader::page::PageStatus;
use ehviewer_reader::picture::Size;

use super::tests::{body, lock_pages, reading, reading_pages};
use crate::testing::{Host, decoded};

#[tokio::test(start_paused = true)]
async fn a_visible_page_is_requested_and_its_image_stays_pinned_until_released() {
    let host = Host::new();
    let (mut model, loader) = reading(&host, 4, 0).await;
    assert!(model.page_image(2).is_none());
    model.page_visible(2);
    loader.notify_source_ready(2);
    decoded(&loader, 2).await;

    let image = model.page_image(2).expect("the page is decoded");
    assert_eq!((image.width(), image.height()), (1, 1));
    assert_eq!(image.users(), 2);
    let again = model.page_image(2).expect("the same image");
    assert!(Arc::ptr_eq(&image, &again));
    assert_eq!(image.users(), 2);
    assert!(model.page_image(9).is_none());

    model.page_released(2);
    assert_eq!(image.users(), 1);
    model.page_released(2);
    assert!(matches!(body(&model).pages[2].status, PageStatus::Ready(_)));
}

#[tokio::test(start_paused = true)]
async fn pinning_and_pixels_require_the_ready_image_identity() {
    let host = Host::new();
    let (mut model, loader) = reading(&host, 3, 0).await;
    loader.notify_source_ready(1);
    decoded(&loader, 1).await;
    let image = match loader.pages()[1].status() {
        PageStatus::Ready(image) => image,
        _ => panic!("the page is decoded"),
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
    let (mut model, loader) = reading(&host, 3, 0).await;
    loader.notify_source_ready(1);
    decoded(&loader, 1).await;
    let first = model.page_image(1).expect("decoded");
    model.retry(1, false);
    loader.notify_source_ready(1);
    decoded(&loader, 1).await;
    let second = model.page_image(1).expect("decoded again");
    assert_ne!(first.id(), second.id());
    assert_eq!(first.users(), 0);
    assert_eq!(second.users(), 2);
}

#[tokio::test(start_paused = true)]
async fn releasing_the_last_user_of_an_evicted_image_lets_the_page_wait_again() {
    let host = Host::new();
    let (mut model, loader) = reading(&host, 3, 0).await;
    loader.notify_source_ready(0);
    decoded(&loader, 0).await;
    let image = model.page_image(0).expect("decoded");
    loader.restart();
    assert!(matches!(body(&model).pages[0].status, PageStatus::Wait));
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
    let (mut model, loader) = reading(&host, 3, 0).await;
    model.page_visible(1);
    loader.notify_source_ready(1);
    decoded(&loader, 1).await;
    let first = model.page_image(1).expect("decoded");
    model.image_released(1, first.id() + 1);
    assert_eq!(first.users(), 2, "another image's release leaves the pin");

    model.retry(1, false);
    loader.notify_source_ready(1);
    model.image_released(1, first.id());
    assert_eq!(first.users(), 0);
    decoded(&loader, 1).await;
    let second = model.page_image(1).expect("decoded again");
    assert_ne!(first.id(), second.id());
    model.image_released(9, second.id());
}

#[tokio::test(start_paused = true)]
async fn a_page_that_leaves_the_viewer_cancels_its_decode_and_is_requested_when_it_returns() {
    let host = Host::new();
    let (mut model, loader, pages) = reading_pages(&host, 3, 0).await;
    model.page_visible(2);
    loader.notify_source_ready(2);
    model.page_released(2);
    assert!(matches!(
        body(&model).pages[2].status,
        PageStatus::Failed(None)
    ));
    model.page_visible(2);
    assert!(matches!(body(&model).pages[2].status, PageStatus::Wait));
    assert_eq!(
        lock_pages(&pages.fetched)
            .iter()
            .filter(|(index, ..)| *index == 2)
            .count(),
        2
    );
}

#[tokio::test(start_paused = true)]
async fn a_page_keeps_its_size_while_its_image_is_away() {
    let host = Host::new();
    let (mut model, loader) = reading(&host, 3, 0).await;
    assert_eq!(body(&model).pages[1].size, None);
    model.page_visible(1);
    loader.notify_source_ready(1);
    decoded(&loader, 1).await;
    let size = Some(Size {
        width: 1,
        height: 1,
    });
    assert_eq!(body(&model).pages[1].size, size);
    loader.restart();
    assert!(matches!(body(&model).pages[1].status, PageStatus::Wait));
    assert_eq!(body(&model).pages[1].size, size);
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
    assert!(model.page_image(0).is_none());
    model.image_released(0, 1);
    model.page_released(0);
    model.page_visible(0);
}
