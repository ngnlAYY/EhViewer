use ehviewer_domain::download::DownloadState;
use ehviewer_screen_rules::shell::destination::Destination;

use super::tests::list;
use crate::env::{Download, ListDisplay};
use crate::testing::Host;

#[tokio::test(start_paused = true)]
async fn the_display_is_the_stored_one_and_the_grid_choice_is_stored() {
    let host = Host::new();
    let mut list = list(&host, &Destination::HomePage);
    assert_eq!(list.display(), ListDisplay::default());
    list.set_grid(true);
    assert!(list.display().grid);
    assert!(host.lists.display.lock().unwrap().grid);
    list.set_grid(false);
    assert!(!list.display().grid);
}

fn downloaded(host: &Host, state: DownloadState) {
    *host.details.download.lock().unwrap() = Some(Download {
        state,
        dirname: None,
        pages: 10,
    });
}

#[tokio::test(start_paused = true)]
async fn a_gallery_read_past_its_first_page_has_its_progress() {
    let host = Host::new();
    let list = list(&host, &Destination::HomePage);
    assert_eq!(list.read_progress(1), None);
    *host.details.read.lock().unwrap() = 7;
    assert_eq!(list.read_progress(1), Some(8));
}

#[tokio::test(start_paused = true)]
async fn a_gallery_in_the_download_list_is_downloaded() {
    let host = Host::new();
    let list = list(&host, &Destination::HomePage);
    assert!(!list.downloaded(1));
    downloaded(&host, DownloadState::Finished);
    assert!(list.downloaded(1));
    downloaded(&host, DownloadState::Invalid);
    assert!(!list.downloaded(1));
}

#[tokio::test(start_paused = true)]
async fn row_meta_caches_download_and_reading_progress_when_enabled() {
    use super::tests::pumped;
    use crate::testing::page;

    let host = Host::new();
    host.lists.display.lock().unwrap().show_progress = true;
    *host.details.read.lock().unwrap() = 4;
    downloaded(&host, DownloadState::Finished);
    let first = host.lists.pages.expect();
    let mut list = list(&host, &Destination::HomePage);
    crate::testing::settle().await;
    first.send(Ok(page(1..3, None, None))).unwrap();
    pumped(&mut list).await;
    assert!(list.downloaded_cached(1));
    assert_eq!(list.read_progress_cached(1), Some(5));

    host.lists.display.lock().unwrap().show_progress = false;
    let reload = host.lists.pages.expect();
    let mut list2 = super::tests::list(&host, &Destination::HomePage);
    crate::testing::settle().await;
    reload.send(Ok(page(1..2, None, None))).unwrap();
    pumped(&mut list2).await;
    assert_eq!(list2.read_progress_cached(1), None);
}
