//! Downloads that start from odd states: held galleries, imported rows and
//! the startup order.

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::time::Duration;

use ehviewer_domain::download::DownloadState;
use ehviewer_download::sort_mode::{SortField, SortMode, SortOrder};
use ehviewer_download::{HostLocation, Item, Library, Manager};
use ehviewer_engine::Engine;
use ehviewer_http::{Config, MemoryJar};
use ehviewer_net::gallery::GallerySite;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_spider::{Gallery, Mode};
use ehviewer_storage::downloads;
use ehviewer_testing::Reply;
use ehviewer_testing::site::{GID, OTHER, Site, preview_html};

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
    let by_title = SortMode {
        field: SortField::Title,
        order: SortOrder::Ascending,
        group: false,
    };
    let rig = Rig::with(
        &Site::new(1),
        &[("download_sort_mode", Value::Integer(by_title.encode()))],
    )
    .await;
    let path = rig.temp.path().join("eh.db");
    let mut database = crate::rig::database(&path);
    // The database lists the newest first, which is not the order of titles.
    for (gallery_id, title, time) in [(GID, "a", 1), (OTHER, "b", 2)] {
        let mut summary = gallery(gallery_id, 1);
        title.clone_into(&mut summary.title);
        let item = Item::new(&summary, format!("{gallery_id}-{title}"), None, time);
        downloads::put_download_info_keeping_favorite(&mut database, &item.to_row()).expect("row");
    }
    let library = Library::open(
        database,
        Arc::new(HostLocation::new(rig.temp.path().join("download"))),
        SharedPreferences::deferred(rig.temp.path().join("settings.preferences_pb")),
        Arc::new({
            let now = AtomicI64::new(1_700_000_000_000);
            move || now.fetch_add(1000, Ordering::SeqCst)
        }),
    )
    .expect("library");
    let order = |library: &Library| library.items().iter().map(Item::gid).collect::<Vec<_>>();
    assert_eq!(order(&library), [OTHER, GID]);
    let engine =
        Engine::new(Config::new("141.0.7390.122"), Arc::new(MemoryJar::new())).expect("engine");
    let manager = Manager::new(
        library,
        Arc::clone(&rig.registry),
        engine,
        Arc::new(|| GallerySite::Public),
        crate::rig::pacing(),
    )
    .expect("manager");
    assert_eq!(order(manager.library()), [GID, OTHER]);
}

#[tokio::test]
async fn a_visit_and_a_restart_leave_an_update_to_the_user() {
    let total = Arc::new(AtomicUsize::new(2));
    let mut site = Site::new(2);
    let per = site.per_preview;
    let shown = Arc::clone(&total);
    site.previews = Arc::new(move |page, _| {
        Reply::ok(preview_html(shown.load(Ordering::SeqCst), per, page, GID))
    });
    let rig = Rig::new(&site).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 2), None)
        .await
        .expect("start");
    ended(&mut events, GID).await;
    rig.idle().await;

    // The site counts another page, and a visit records that.
    total.store(3, Ordering::SeqCst);
    let path = rig.temp.path().join("eh.db");
    let visited = Item::new(&gallery(GID, 3), String::new(), None, 0).gallery;
    ehviewer_storage::library::put_history(&mut crate::rig::database(&path), &visited, 1)
        .expect("visit");

    let library = Library::open(
        crate::rig::database(&path),
        Arc::new(HostLocation::new(rig.temp.path().join("download"))),
        SharedPreferences::deferred(rig.temp.path().join("settings.preferences_pb")),
        Arc::new(|| 1_800_000_000_000),
    )
    .expect("library");
    assert_eq!(library.item(GID).expect("item").gallery.pages, 2);
    let engine =
        Engine::new(Config::new("141.0.7390.122"), Arc::new(MemoryJar::new())).expect("engine");
    let manager = Manager::new(
        Arc::clone(&library),
        Arc::clone(&rig.registry),
        engine,
        Arc::new(|| GallerySite::Public),
        crate::rig::pacing(),
    )
    .expect("manager");
    let images = || {
        rig.server
            .paths()
            .into_iter()
            .filter(|path| path.starts_with("/img/"))
            .count()
    };

    // Starting it again from the downloads fetches nothing more.
    let mut events = library.subscribe();
    manager.start_range(&[GID]).await.expect("start again");
    assert_eq!(ended(&mut events, GID).await.gallery.pages, 2);
    assert_eq!(images(), 2);

    // The update fetches the added page only.
    manager
        .start_download(&gallery(GID, 3), None)
        .await
        .expect("update");
    assert_eq!(ended(&mut events, GID).await.gallery.pages, 3);
    assert_eq!(images(), 3);
}
