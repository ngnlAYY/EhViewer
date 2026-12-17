//! Fixtures of the unit tests: a temporary database, settings and download
//! location behind a library.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use ehviewer_database::schema::Database;
use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::store::PreferencesFile;
use ehviewer_storage::writer::{self, JournalMode, Platform, Writer};
use tempfile::TempDir;

use crate::clock::Clock;
use crate::item::Item;
use crate::library::Library;
use crate::location::HostLocation;

/// A clock that moves one second per reading.
pub(crate) struct StepClock(AtomicI64);

impl Clock for StepClock {
    fn now_millis(&self) -> i64 {
        self.0.fetch_add(1000, Ordering::SeqCst)
    }
}

/// A library over temporary files.
pub(crate) struct Fixture {
    pub(crate) temp: TempDir,
    pub(crate) library: Arc<Library>,
}

impl Fixture {
    /// The root of the download directories.
    pub(crate) fn downloads(&self) -> PathBuf {
        self.temp.path().join("download")
    }

    /// Opens the library again over the same files.
    pub(crate) fn reopen(&mut self) {
        self.library = open(self.temp.path(), &[]);
    }
}

/// A database writer on a new file.
pub(crate) fn writer(path: &std::path::Path) -> Writer {
    if !path.exists() {
        std::fs::write(path, []).expect("database file");
    }
    let platform = Platform {
        journal: JournalMode::WriteAheadLogging,
        page_size: 4096,
        locale: "en_US".to_owned(),
    };
    writer::open(path, Database::Eh, &platform).expect("database")
}

fn open(root: &std::path::Path, settings: &[(&str, Value)]) -> Arc<Library> {
    std::fs::create_dir_all(root.join("download")).expect("download root");
    let mut file = PreferencesFile::new(root.join("settings.preferences_pb"));
    let current = file.read().expect("settings");
    let mut next = current.clone();
    for (key, value) in settings {
        next.set((*key).to_owned(), value.clone());
    }
    file.update(&current, &next).expect("settings");
    Library::open(
        writer(&root.join("eh.db")),
        Arc::new(HostLocation::new(root.join("download"))),
        file,
        Arc::new(StepClock(AtomicI64::new(1_700_000_000_000))),
    )
    .expect("library")
}

/// A library with `settings` stored.
pub(crate) fn fixture(settings: &[(&str, Value)]) -> Fixture {
    let temp = tempfile::tempdir().expect("temp dir");
    let library = open(temp.path(), settings);
    Fixture { temp, library }
}

/// A listed gallery.
pub(crate) fn summary(gallery_id: i64, title: &str) -> GalleryItemSummary {
    GalleryItemSummary {
        gallery_id,
        title: title.to_owned(),
        token: "abcdef1234".to_owned(),
        title_japanese: None,
        thumbnail_key: String::new(),
        category: 0,
        posted: String::new(),
        uploader: None,
        disowned: false,
        rating: 4.5,
        rated: false,
        tags: vec!["female:glasses".to_owned()],
        page_count: 3,
        thumbnail_width: 0,
        thumbnail_height: 0,
        language: Some("english".to_owned()),
        favorite_slot: -2,
        favorite_name: None,
        favorite_note: None,
    }
}

/// Stores a download of `gallery_id` and adds it to the list.
pub(crate) fn add(library: &Library, gallery_id: i64, title: &str, time: i64) -> Item {
    let gallery = summary(gallery_id, title);
    let dirname = library.dirname(&gallery).expect("dirname");
    let item = Item::new(&gallery, dirname, None, time);
    library.persist(&item).expect("persist");
    library.insert(item.clone()).expect("insert");
    item
}
