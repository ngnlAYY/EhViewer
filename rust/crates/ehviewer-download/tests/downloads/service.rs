//! The service decisions over a running manager.

use ehviewer_download::service::{Command, Keep};
use ehviewer_download::{Event, Service};
use ehviewer_testing::site::{GID, Site};
use ehviewer_testing::until;

use crate::rig::{Rig, gallery};

#[tokio::test]
async fn the_service_keeps_running_while_downloads_run_and_stops_when_they_end() {
    let rig = Rig::new(&Site::new(2)).await;
    let service = Service::new(rig.manager.clone());
    assert_eq!(service.created().keep, Keep::Hold);
    assert!(service.manager().is_idle());
    let mut events = rig.library.subscribe();
    let keep = service
        .handle(Command::Start {
            gallery: Box::new(gallery(GID, 2)),
            label: None,
        })
        .await
        .expect("start");
    assert_eq!(keep, Keep::Hold);
    let mut operations = 0;
    until(&mut events, |event| {
        operations += service.on_event(event).operations.len();
        matches!(event, Event::Finished(_)).then_some(())
    })
    .await;
    assert!(operations > 0);
    rig.idle().await;
    assert_eq!(service.keep(), Keep::Release);
    assert_eq!(
        service.handle(Command::Clear).await.expect("clear"),
        Keep::Release
    );
    assert_eq!(
        service
            .handle(Command::StartRange(vec![GID]))
            .await
            .expect("range"),
        Keep::Hold
    );
    service.handle(Command::StopAll).await.expect("stop");
    // The stopped fetcher is released in the background and the service stays until then.
    rig.idle().await;
    assert_eq!(service.keep(), Keep::Release);
    assert_eq!(
        service.handle(Command::StartAll).await.expect("all"),
        Keep::Hold
    );
    service.handle(Command::StopAll).await.expect("stop");
    // The stopped fetcher is released in the background and the service stays until then.
    rig.idle().await;
    assert_eq!(service.keep(), Keep::Release);
}
