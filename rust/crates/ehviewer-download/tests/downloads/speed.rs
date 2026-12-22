//! The speed of a download that is held open mid-body.

use ehviewer_domain::download::DownloadState;
use ehviewer_download::Event;
use ehviewer_testing::site::{GID, Site, image_bytes};
use ehviewer_testing::{Reply, until};
use std::sync::Arc;

use crate::rig::{Rig, gallery};

#[tokio::test]
async fn the_speed_of_a_held_transfer_is_reported_until_the_download_stops() {
    let mut site = Site::new(1);
    site.image = Arc::new(|index, _| Reply::ok(image_bytes(index)).stalling_after(3));
    let rig = Rig::tuned(&site, &[], |config| config.timeout_speed_level = 3).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 1), None)
        .await
        .expect("start");
    let item = until(&mut events, |event| match event {
        Event::Progress(item) if item.speed >= 0 => Some(item.clone()),
        _ => None,
    })
    .await;
    assert_eq!(item.state, DownloadState::Downloading);
    assert_eq!(item.finished, 0);
    rig.manager.stop_all().await.expect("stop");
    rig.idle().await;
}
