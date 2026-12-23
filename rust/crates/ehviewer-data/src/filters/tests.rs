use std::sync::Arc;

use ehviewer_database::schema::Database;
use ehviewer_domain::contracts::GalleryComment;
use ehviewer_domain::gallery_filter::Mode;
use ehviewer_engine::Engine;
use ehviewer_http::{Config, MemoryJar};
use ehviewer_locks::Locked;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_storage::lists::Filter;
use ehviewer_storage::writer::{self, JournalMode, Platform};
use ehviewer_testing::scratch;

use crate::clock::UtcClock;
use crate::data::Data;

fn data() -> Data {
    let directory = scratch();
    let database = directory.join("eh.db");
    std::fs::write(&database, []).expect("database file");
    let platform = Platform {
        journal: JournalMode::WriteAheadLogging,
        page_size: 4096,
        locale: "en_US".to_owned(),
    };
    let writer = writer::open(&database, Database::Eh, &platform).expect("database");
    let engine =
        Engine::new(Config::new("141.0.7390.122"), Arc::new(MemoryJar::new())).expect("engine");
    let preferences = SharedPreferences::deferred(directory.join("settings.preferences_pb"));
    Data::new(engine, writer, preferences, Arc::new(UtcClock))
}

#[test]
fn every_comment_filter_keeps_its_compiled_pattern() {
    let data = data();
    for n in 0..65 {
        let filter = Filter {
            mode: Mode::Comment,
            text: format!("spam{n}"),
            enable: true,
            id: None,
        };
        data.add_filter(&filter).expect("filter");
    }
    let comment = GalleryComment {
        body_html: "hello".to_owned(),
        ..GalleryComment::default()
    };
    let kept = data
        .filter_comments(vec![comment.clone()])
        .expect("comments");
    assert_eq!(kept, [comment]);
    assert_eq!(data.handles().comment_patterns.locked().len(), 65);
}
