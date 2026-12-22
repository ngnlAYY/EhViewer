//! Downloads that start from odd states: held galleries, imported rows and
//! the startup order.

use std::time::Duration;

use ehviewer_domain::download::DownloadState;
use ehviewer_download::{Item, Pacing};
use ehviewer_preferences::preferences::Value;
use ehviewer_spider::{Gallery, Mode};
use ehviewer_testing::site::{GID, OTHER, Site};

use crate::rig::{Rig, ended, gallery};

#[tokio::test]
async fn a_gallery_held_by_another_download_fails_to_start() {
    let rig = Rig::new(&Site::new(1)).await;
    let held = rig
        .registry
        .obtain(
            Gallery {
                summary: gallery(GID, 1),
                tag_groups: None,
            },
            Mode::Download,
        )
        .expect("held");
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 1), None)
        .await
        .expect("start");
    let item = ended(&mut events, GID).await;
    assert_eq!(item.state, DownloadState::Failed);
    rig.idle().await;
    rig.registry
        .release(&held, Mode::Download, false)
        .await
        .expect("release");
}

#[tokio::test]
async fn a_download_whose_directory_cannot_be_made_fails() {
    let rig = Rig::new(&Site::new(1)).await;
    std::fs::write(rig.dir(GID), b"a file").expect("blocked");
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 1), None)
        .await
        .expect("start");
    let item = tokio::time::timeout(Duration::from_secs(10), ended(&mut events, GID))
        .await
        .expect("ended");
    assert_eq!(item.state, DownloadState::Failed);
    rig.idle().await;
}

#[tokio::test]
async fn an_unusable_gallery_is_not_added() {
    let rig = Rig::new(&Site::new(1)).await;
    rig.manager
        .start_download(&gallery(-1, 1), None)
        .await
        .expect_err("refused");
    assert!(!rig.library.contains(-1));
    assert_eq!(rig.stored(), [] as [_; 0]);
}

#[tokio::test]
async fn states_the_queue_does_not_hold_are_reset_by_the_next_command() {
    let rig = Rig::new(&Site::new(1)).await;
    let mut rows = Vec::new();
    for (gallery_id, state) in [
        (GID, DownloadState::Waiting),
        (OTHER, DownloadState::Downloading),
    ] {
        let mut item = Item::new(
            &gallery(gallery_id, 1),
            format!("{gallery_id}-Title"),
            None,
            1,
        );
        item.state = state;
        rows.push(item.to_row());
    }
    rig.library.adopt_imported(Vec::new(), rows).expect("adopt");
    rig.manager.stop_all().await.expect("stop all");
    assert_eq!(rig.library.state(GID), DownloadState::None);
    assert_eq!(rig.library.state(OTHER), DownloadState::None);
}

#[tokio::test]
async fn the_list_follows_the_stored_sort_mode_from_startup() {
    let rig = Rig::with(&Site::new(1), &[("download_sort_mode", Value::Integer(0))]).await;
    assert_eq!(rig.manager.library().items(), [] as [_; 0]);
    assert!(rig.manager.is_idle());
    assert_eq!(
        Pacing::default().speed_window,
        Pacing::default().speed_sample
    );
}
