use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use ehviewer_database::schema::Database;
use ehviewer_storage::writer::{self, JournalMode, Platform};

use super::SearchHistory;
use crate::clock::Clock;

struct Ticking(AtomicI64);

impl Clock for Ticking {
    fn now_millis(&self) -> i64 {
        self.0.fetch_add(1, Ordering::Relaxed)
    }

    fn utc_offset_seconds(&self, _epoch_seconds: i64) -> i32 {
        0
    }
}

fn history() -> SearchHistory {
    let directory = std::env::temp_dir().join(format!(
        "ehviewer-data-search-history-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("search_database.db");
    let _ = std::fs::remove_file(&path);
    std::fs::write(&path, []).unwrap();
    let platform = Platform {
        journal: JournalMode::WriteAheadLogging,
        page_size: 4096,
        locale: "en_US".to_owned(),
    };
    let writer = writer::open(&path, Database::Search, &platform).unwrap();
    SearchHistory::new(writer, Arc::new(Ticking(AtomicI64::new(1))))
}

#[test]
fn searches_are_recorded_newest_first_and_a_repeat_moves_up() {
    let history = history();
    assert_eq!(history.suggestions("", 10).unwrap(), Vec::<String>::new());
    for query in ["apple", "banana", "apricot", "apple", ""] {
        history.record(query).unwrap();
    }
    assert_eq!(
        history.suggestions("  ", 10).unwrap(),
        ["apple", "apricot", "banana"]
    );
    assert_eq!(history.suggestions("ap", 10).unwrap(), ["apple", "apricot"]);
    assert_eq!(history.suggestions("ap", 1).unwrap(), ["apple"]);
}

#[test]
fn a_search_is_deleted_and_the_history_cleared() {
    let history = history();
    history.record("one").unwrap();
    history.record("two").unwrap();
    history.delete("one").unwrap();
    assert_eq!(history.suggestions("", 10).unwrap(), ["two"]);
    history.clear().unwrap();
    assert_eq!(history.suggestions("", 10).unwrap(), Vec::<String>::new());
}
