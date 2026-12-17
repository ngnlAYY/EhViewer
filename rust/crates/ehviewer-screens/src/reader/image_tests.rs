use std::sync::Arc;

use ehviewer_reader::page::PageStatus;

use super::tests::{body, reading};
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
async fn nothing_is_pinned_before_the_pages_open() {
    let host = Host::new();
    let _answer = host.readers.galleries.expect();
    let mut model = crate::reader::ReaderModel::new(
        &super::tests::context(&host),
        &super::tests::target(0),
        None,
    );
    assert!(model.page_image(0).is_none());
    model.page_released(0);
    model.page_visible(0);
}
