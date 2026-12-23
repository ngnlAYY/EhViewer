use std::sync::Arc;

use ehviewer_domain::library::QuickSearchSnapshot;
use ehviewer_effects::event::channel;
use ehviewer_effects::recorder::Recorder;
use ehviewer_i18n::Locale;
use ehviewer_preferences::preferences::Value;
use ehviewer_screens::env::{Env, QuickSearch, Searches, Work};

use super::Stores;
use crate::services::Services;
use crate::services::testing::{
    Reply, Server, TAG_DATASET, closed_origin, engine, start_at, tag_database,
};

fn start() -> (tempfile::TempDir, Arc<Services>) {
    let root = tempfile::tempdir().unwrap();
    let services = start_at(root.path(), &closed_origin()).unwrap();
    (root, Arc::new(services))
}

fn run<T>(services: &Services, work: Work<T>) -> T {
    services.handle().block_on(work)
}

fn snapshot(keyword: &str) -> QuickSearchSnapshot {
    QuickSearchSnapshot {
        mode: 0,
        category: 0x3ff,
        keyword: Some(keyword.to_owned()),
        advanced_search: 0,
        minimum_rating: 0,
        page_from: 0,
        page_to: 0,
    }
}

#[test]
fn recorded_searches_are_suggested_newest_first_and_deleted() {
    let (_root, services) = start();
    let searches = services.searches();
    assert_eq!(
        run(&services, searches.history(String::new(), 10)),
        Vec::<String>::new()
    );
    for query in ["apple", "banana", "apricot"] {
        run(&services, searches.record(query.to_owned()));
        // Searches are ordered by the millisecond they were recorded in.
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    assert_eq!(
        run(&services, searches.history(String::new(), 10)),
        ["apricot", "banana", "apple"]
    );
    assert_eq!(
        run(&services, searches.history("ap".to_owned(), 10)),
        ["apricot", "apple"]
    );
    run(&services, searches.delete("apricot".to_owned()));
    assert_eq!(
        run(&services, searches.history("ap".to_owned(), 10)),
        ["apple"]
    );
    assert!(services.layout.search_database.is_file());
}

#[test]
fn a_host_without_the_history_database_has_no_suggestions() {
    let (_root, services) = start();
    let stores = Stores {
        data: Arc::clone(&services.data),
        history: None,
        tags: Arc::clone(&services.tags),
        settings: services.settings.clone(),
        effects: Arc::clone(&services.effects),
    };
    run(&services, stores.record("apple".to_owned()));
    run(&services, stores.delete("apple".to_owned()));
    assert_eq!(
        run(&services, stores.history(String::new(), 10)),
        Vec::<String>::new()
    );
}

#[test]
fn quick_searches_are_added_removed_and_reordered() {
    let (_root, services) = start();
    let searches = services.searches();
    assert_eq!(run(&services, searches.quick_searches()), [] as [_; 0]);

    let first = run(
        &services,
        searches.add_quick_search(snapshot("one"), " one ".to_owned(), true, 7),
    )
    .expect("stored");
    let second = run(
        &services,
        searches.add_quick_search(snapshot("two"), "two".to_owned(), false, 7),
    )
    .expect("stored");
    assert_eq!((first.name.as_str(), first.position), ("one@7", 0));
    assert_eq!((second.name.as_str(), second.position), ("two", 1));
    assert_eq!(first.query, snapshot("one"));
    assert!(
        run(
            &services,
            searches.add_quick_search(snapshot("again"), "two".to_owned(), false, 7)
        )
        .is_none()
    );
    assert!(
        run(
            &services,
            searches.add_quick_search(snapshot("blank"), " ".to_owned(), false, 7)
        )
        .is_none()
    );

    let swapped = vec![
        QuickSearch {
            position: 0,
            ..second.clone()
        },
        QuickSearch {
            position: 1,
            ..first.clone()
        },
    ];
    run(&services, searches.save_quick_search_order(swapped));
    let names: Vec<String> = run(&services, searches.quick_searches())
        .into_iter()
        .map(|search| search.name)
        .collect();
    assert_eq!(names, ["two", "one@7"]);

    run(
        &services,
        searches.remove_quick_search(QuickSearch {
            position: 0,
            ..second
        }),
    );
    let rest = run(&services, searches.quick_searches());
    assert_eq!(rest.len(), 1);
    assert_eq!((rest[0].name.as_str(), rest[0].position), ("one@7", 0));
}

#[test]
fn the_save_progress_choice_is_a_setting_that_starts_on() {
    let (_root, services) = start();
    let searches = services.searches();
    assert!(searches.save_progress());
    searches.set_save_progress(false);
    assert!(!searches.save_progress());
    assert_eq!(
        services
            .settings
            .with(Clone::clone)
            .unwrap()
            .get("qs_save_progress"),
        Some(&Value::Boolean(false))
    );
    services
        .settings
        .change(|preferences| preferences.set("qs_save_progress".to_owned(), Value::Integer(1)))
        .unwrap();
    assert!(searches.save_progress());
}

#[test]
fn no_tags_are_suggested_before_the_dictionary_loads() {
    let (_root, services) = start();
    assert_eq!(services.searches().tags("cat"), [] as [_; 0]);
}

#[test]
fn the_fingerprint_is_the_sha1_of_the_picked_file() {
    let (root, services) = start();
    let (sink, _events) = channel();
    let recorder = Arc::new(Recorder::new(sink));
    let stores = Stores {
        data: Arc::clone(&services.data),
        history: None,
        tags: Arc::clone(&services.tags),
        settings: services.settings.clone(),
        effects: recorder.clone(),
    };
    let image = root.path().join("image.bin");
    std::fs::write(&image, b"abc").unwrap();
    recorder.set_document_file(Some(image));
    let hash = services
        .handle()
        .block_on(stores.image_hash("content://image/1".to_owned()));
    assert_eq!(
        hash.as_deref(),
        Ok("a9993e364706816aba3e25717850c26c9cd0d89d")
    );

    recorder.set_document_file(None);
    assert!(
        services
            .handle()
            .block_on(stores.image_hash("content://image/1".to_owned()))
            .is_err()
    );
    // The test host has no way to read a picked document.
    assert!(
        services
            .handle()
            .block_on(
                services
                    .searches()
                    .image_hash("content://image/1".to_owned())
            )
            .is_err()
    );
}

#[test]
fn a_loaded_dictionary_suggests_tags_with_their_hints() {
    let (_root, services) = start();
    let dictionary =
        services
            .handle()
            .block_on(Server::start(|request| match request.target.as_str() {
                "/sha" => Reply::ok("one"),
                "/data" => Reply::ok(TAG_DATASET),
                _ => Reply::status(404, ""),
            }));
    let origin = dictionary.origin();
    let directory = tempfile::tempdir().unwrap();
    let tags = tag_database(&origin, directory.path());
    services.handle().block_on(tags.refresh(&engine(&origin)));
    let stores = Stores {
        data: Arc::clone(&services.data),
        history: None,
        tags,
        settings: services.settings.clone(),
        effects: Arc::clone(&services.effects),
    };
    let found = stores.tags("aa");
    assert_ne!(found, [] as [_; 0]);
    assert!(found.iter().any(|tag| tag.tag.contains("aa")));
    stores
        .settings
        .change(|preferences| {
            preferences.set("show_tag_translations".to_owned(), Value::Boolean(true));
        })
        .unwrap();
    let hinted = |language| {
        stores.tags.follow_locale(language);
        stores.tags("aa").iter().any(|tag| tag.hint.is_some())
    };
    assert!(!hinted(Locale::Base));
    assert!(hinted(Locale::ZhTw));
}

#[test]
fn a_row_without_an_id_is_not_a_quick_search() {
    let row = ehviewer_storage::lists::QuickSearch {
        id: None,
        name: "one".to_owned(),
        mode: 0,
        category: 0,
        keyword: None,
        advance_search: 0,
        min_rating: 0,
        page_from: 0,
        page_to: 0,
        position: 0,
    };
    assert!(super::stored(row).is_none());
}

#[test]
fn a_failing_store_is_logged_and_gives_nothing() {
    let error = ehviewer_data::Error::SettingType("key".to_owned());
    assert_eq!(super::logged::<()>("what", Err(error)), None);
    assert_eq!(super::logged("what", Ok(1)), Some(1));
}

#[test]
fn unreadable_settings_fall_back_to_the_defaults() {
    let (root, services) = start();
    let directory = root.path().join("settings-directory");
    std::fs::create_dir(&directory).unwrap();
    let settings = ehviewer_preferences::shared::SharedPreferences::deferred(&directory);
    let stores = Stores {
        data: Arc::clone(&services.data),
        history: None,
        tags: Arc::clone(&services.tags),
        settings,
        effects: Arc::clone(&services.effects),
    };
    assert!(stores.save_progress());
    stores.set_save_progress(false);
    assert!(stores.save_progress());
}

#[tokio::test]
#[should_panic(expected = "store failed")]
async fn a_store_call_that_panics_panics_the_caller() {
    super::blocking(|| -> () { panic!("store failed") }).await;
}
