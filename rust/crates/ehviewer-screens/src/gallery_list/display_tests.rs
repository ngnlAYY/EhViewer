use std::sync::Arc;

use ehviewer_domain::destination::Destination;
use ehviewer_domain::download::DownloadState;

use super::GalleryListModel;
use super::tests::{list, pumped};
use crate::env::{Download, FavoriteChange, ListDisplay};
use crate::testing::{Host, page, settle};
use crate::view::Since;

#[tokio::test(start_paused = true)]
async fn the_display_is_the_stored_one() {
    let host = Host::new();
    let list = list(&host, &Destination::HomePage);
    assert_eq!(list.display(), ListDisplay::default());
    host.lists.display.lock().unwrap().grid = true;
    assert!(list.display().grid);
}

fn downloaded(host: &Host, state: DownloadState) {
    *host.details.download.lock().unwrap() = Some(Download {
        state,
        dirname: None,
        pages: 10,
    });
}

/// The home list with galleries `1` and `2` loaded.
async fn two_rows(host: &Arc<Host>) -> GalleryListModel {
    let first = host.lists.pages.expect();
    let mut list = list(host, &Destination::HomePage);
    settle().await;
    first.send(Ok(page(1..3, None, None))).unwrap();
    pumped(&mut list).await;
    list
}

#[tokio::test(start_paused = true)]
async fn a_row_has_the_download_and_the_reading_progress_of_its_gallery() {
    let host = Host::new();
    host.lists.display.lock().unwrap().show_progress = true;
    *host.details.read.lock().unwrap() = 4;
    downloaded(&host, DownloadState::Finished);
    let list = two_rows(&host).await;
    assert!(list.downloaded(1));
    assert_eq!(list.read_progress(1), Some(5));

    host.lists.display.lock().unwrap().show_progress = false;
    let list = two_rows(&host).await;
    assert_eq!(list.read_progress(1), None);
}

#[tokio::test(start_paused = true)]
async fn a_favorite_change_marks_only_its_row() {
    let host = Host::new();
    let mut list = two_rows(&host).await;
    let held = list.row_changes().revision();
    host.details.publish(&FavoriteChange {
        gallery_id: 2,
        slot: 4,
        name: None,
        note: None,
    });
    pumped(&mut list).await;
    assert_eq!(list.row_changes().since(held), Since::Rows(vec![1]));
}
