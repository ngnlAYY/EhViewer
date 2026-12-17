use std::sync::Arc;

use ehviewer_data::clock::Clock;

use super::open_search_history;
use crate::services::{Desktop, Host, Layout};

struct Noon;

impl Clock for Noon {
    fn now_millis(&self) -> i64 {
        12 * 3_600_000
    }

    fn utc_offset_seconds(&self, _epoch_seconds: i64) -> i32 {
        0
    }
}

#[test]
fn a_database_that_cannot_be_opened_leaves_no_history() {
    let root = tempfile::tempdir().unwrap();
    let desktop = Desktop::new(root.path());
    let environment = desktop.environment();
    let mut layout = Layout::of(environment);
    let clock: Arc<dyn Clock> = Arc::new(Noon);

    layout.create().unwrap();
    assert!(open_search_history(&layout, environment, &clock).is_some());

    layout.search_database = root.path().join("directory");
    std::fs::create_dir(&layout.search_database).unwrap();
    assert!(open_search_history(&layout, environment, &clock).is_none());
}
