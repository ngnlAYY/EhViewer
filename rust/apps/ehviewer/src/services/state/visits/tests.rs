use std::fs;
use std::sync::Arc;

use ehviewer_data::Data;
use ehviewer_data::clock::UtcClock;
use ehviewer_database::schema::Database;
use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_storage::writer::{self, JournalMode, Platform};

use super::VisitLog;
use crate::services::testing::{closed_origin, download, engine, start};

fn gallery(gallery_id: i64) -> GalleryItemSummary {
    download(gallery_id, 0).gallery.into()
}

#[test]
fn visits_are_listed_at_once_and_reach_the_history() {
    let root = tempfile::tempdir().unwrap();
    let services = start(root.path()).unwrap();

    services.visits.record(gallery(1));
    services.visits.record(gallery(2));
    assert!(services.data.listed(2).is_some());
    services.visits.wait();

    assert_eq!(services.visits.stored(), 2);
    let page = services.data.history_first(None, 10).unwrap();
    let mut visited: Vec<_> = page
        .galleries
        .iter()
        .map(|shown| shown.gallery_id)
        .collect();
    visited.sort_unstable();
    assert_eq!(visited, [1, 2]);
}

#[test]
fn a_visit_the_history_cannot_store_is_logged_and_does_not_count() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("eh.db");
    let platform = Platform {
        journal: JournalMode::Truncate,
        page_size: 4096,
        locale: "en_US".to_owned(),
    };
    let data = Arc::new(Data::new(
        engine(&closed_origin()),
        writer::open_or_create(&path, Database::Eh, &platform).unwrap(),
        SharedPreferences::deferred(root.path().join("settings")),
        Arc::new(UtcClock),
    ));
    let visits = VisitLog::new(Arc::clone(&data));
    fs::write(&path, [0x5a_u8; 4096]).unwrap();

    visits.record(gallery(1));
    visits.wait();

    assert_eq!(visits.stored(), 0);
    assert!(data.listed(1).is_some());
}
