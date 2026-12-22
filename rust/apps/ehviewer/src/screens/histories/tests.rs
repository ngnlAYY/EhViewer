use std::sync::Arc;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::settings::catalog;
use ehviewer_net::gallery::detail;
use ehviewer_preferences::preferences::Value;
use ehviewer_screens::env::{Env, Histories};
use tokio::runtime::Runtime;

use super::Visits;
use crate::services::testing::{Reply, Server, routes};
use crate::services::{Desktop, Services};

const DETAIL: &str =
    include_str!("../../../../../crates/ehviewer-net/test_data/gallery_detail.html");

struct Rig {
    runtime: Runtime,
    services: Arc<Services>,
    visits: Visits,
    _server: Server,
    _root: tempfile::TempDir,
}

fn rig() -> Rig {
    let runtime = Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(|_| Reply::status(404, "")));
    let root = tempfile::tempdir().unwrap();
    let services =
        Services::start(&Desktop::new(root.path()).with_routes(routes(&server.origin()))).unwrap();
    services.wait_for_background();
    let services = Arc::new(services);
    let visits = Visits {
        data: Arc::clone(&services.data),
        settings: services.settings.clone(),
        log: services.visits.clone(),
    };
    Rig {
        runtime,
        services,
        visits,
        _server: server,
        _root: root,
    }
}

fn summary() -> GalleryItemSummary {
    detail::parse(DETAIL).expect("detail").detail.gallery_info
}

#[test]
fn the_settings_are_read_where_they_are_used() {
    let rig = rig();
    let options = rig.visits.options();
    assert!(options.show_pages);
    assert!(!options.show_progress);
    assert!(options.animate_items);
    rig.services
        .settings
        .change(|preferences| {
            preferences.set(
                catalog::SHOW_READING_PROGRESS.key.to_owned(),
                Value::Boolean(true),
            );
            preferences.set(catalog::ANIMATE_ITEMS.key.to_owned(), Value::Boolean(false));
        })
        .unwrap();
    let options = rig.visits.options();
    assert!(options.show_progress);
    assert!(!options.animate_items);
}

#[test]
fn the_history_pages_matches_deletes_and_clears() {
    let rig = rig();
    let gallery = summary();
    rig.services.data.record_history(&gallery).unwrap();
    let visits = &rig.visits;

    let first = rig.runtime.block_on(visits.first(None, 20)).unwrap();
    assert_eq!(first.total, 1);
    assert_eq!(first.galleries[0].gallery_id, gallery.gallery_id);
    assert_eq!(first.next, None);
    let word = gallery.title.split_whitespace().next().unwrap().to_owned();
    let found = rig
        .runtime
        .block_on(visits.first(Some(word.clone()), 20))
        .unwrap();
    assert_eq!(found.total, 1);
    let after = rig
        .runtime
        .block_on(visits.after(Some(word), 0, 20, found.total))
        .unwrap();
    assert_eq!(after.galleries.len(), 1);
    assert!(
        rig.runtime
            .block_on(visits.first(Some("\"".to_owned()), 20))
            .is_err()
    );

    rig.runtime
        .block_on(visits.delete(gallery.gallery_id))
        .unwrap();
    assert_eq!(
        rig.runtime.block_on(visits.first(None, 20)).unwrap().total,
        0
    );
    rig.services.data.record_history(&gallery).unwrap();
    rig.runtime.block_on(visits.clear()).unwrap();
    assert_eq!(
        rig.runtime.block_on(visits.first(None, 20)).unwrap().total,
        0
    );
}

#[test]
fn the_services_serve_the_history() {
    let rig = rig();
    let histories = Env::histories(rig.services.as_ref());
    assert!(histories.options().show_pages);
}

#[test]
fn the_generation_counts_the_stored_visits() {
    let rig = rig();
    assert_eq!(rig.visits.generation(), 0);
    rig.visits.log.record(summary());
    rig.visits.log.wait();
    assert_eq!(rig.visits.generation(), 1);
}
