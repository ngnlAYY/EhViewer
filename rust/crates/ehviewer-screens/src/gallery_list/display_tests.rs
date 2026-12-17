use ehviewer_domain::download::DownloadState;
use ehviewer_domain::screen::shell::destination::Destination;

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
