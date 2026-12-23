use std::sync::Arc;

use ehviewer_data::Error;
use ehviewer_domain::session::Failure;
use ehviewer_i18n::Locale;
use ehviewer_net::gallery::list_url_parser::GalleryListUrlState;
use ehviewer_preferences::preferences::Value;
use ehviewer_screens::env::{Advanced, Env, ListDisplay, Lists, LoadError, SearchOptions};
use tokio::runtime::Runtime;

use super::{Library, failed, translated};
use crate::services::tags::Source;
use crate::services::testing::{Reply, Server, closed_origin, engine, routes};
use crate::services::{Desktop, Services, TagDatabase};

const LIST: &str = include_str!("../../../../../crates/ehviewer-net/test_data/gallery_list.html");

struct Rig {
    runtime: Runtime,
    services: Arc<Services>,
    server: Server,
    _root: tempfile::TempDir,
}

fn rig() -> Rig {
    let runtime = Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(|request| {
        let target = request.target.as_str();
        if target.starts_with("/?") || target == "/" {
            Reply::ok(LIST.replace("ir irr", "ir"))
        } else {
            Reply::status(404, "")
        }
    }));
    let root = tempfile::tempdir().unwrap();
    let services =
        Services::start(&Desktop::new(root.path()).with_routes(routes(&server.origin()))).unwrap();
    services.wait_for_background();
    Rig {
        runtime,
        services: Arc::new(services),
        server,
        _root: root,
    }
}

fn query(mode: i32) -> GalleryListUrlState {
    GalleryListUrlState {
        mode,
        previous: None,
        next: None,
        seek: None,
        range: 0,
        category: -1,
        keyword: None,
        image_hash: None,
        language: -1,
        advanced_search: -1,
        minimum_rating: -1,
        page_from: -1,
        page_to: -1,
    }
}

fn store(rig: &Rig, key: &str, value: Value) {
    rig.services
        .settings
        .change(|preferences| preferences.set(key.to_owned(), value))
        .unwrap();
}

#[test]
fn a_list_loads_from_the_stored_site_as_a_guest() {
    let rig = rig();
    let page = rig
        .runtime
        .block_on(rig.services.lists().load(query(0)))
        .unwrap();
    assert_ne!(page.items, [] as [_; 0]);
    assert!(rig.server.targets().contains(&"/?f_cats=767".to_owned()));
}

#[test]
fn a_query_without_its_keyword_fails_with_a_reason() {
    let rig = rig();
    let lists = rig.services.lists();
    for query in [query(1), query(7)] {
        let Err(LoadError::Failed(failure)) = rig.runtime.block_on(lists.load(query)) else {
            panic!("the query cannot be built");
        };
        assert_ne!(failure.message(), "");
    }
}

#[test]
fn an_unreachable_site_is_a_failure_and_an_empty_result_is_no_hits() {
    let root = tempfile::tempdir().unwrap();
    let services =
        Services::start(&Desktop::new(root.path()).with_routes(routes(&closed_origin()))).unwrap();
    services.wait_for_background();
    let services = Arc::new(services);
    let loaded = services.handle().block_on(services.lists().load(query(0)));
    assert!(matches!(loaded, Err(LoadError::Failed(_))));
    assert_eq!(
        failed(Error::Engine(ehviewer_engine::Error::Failure(
            Failure::NoHits
        ))),
        LoadError::NoHits
    );
}

#[test]
fn the_selected_site_is_the_stored_one() {
    let rig = rig();
    assert!(!rig.services.lists().ex_hentai());
    store(&rig, "gallery_site_2", Value::Integer(1));
    assert!(rig.services.lists().ex_hentai());
}

#[test]
fn the_toplist_is_remembered_in_the_settings() {
    let rig = rig();
    let lists = rig.services.lists();
    assert_eq!(lists.recent_toplist(), "11");
    lists.set_recent_toplist("15");
    assert_eq!(lists.recent_toplist(), "15");
    assert_eq!(
        rig.services
            .settings
            .with(Clone::clone)
            .unwrap()
            .get("recent_toplist"),
        Some(&Value::String("15".to_owned()))
    );
    store(&rig, "recent_toplist", Value::Integer(1));
    assert_eq!(lists.recent_toplist(), "11");
}

#[test]
fn the_search_options_keep_the_language_in_the_settings_and_the_rest_in_the_remembered_file() {
    let rig = rig();
    let lists = rig.services.lists();
    assert_eq!(lists.search_options(), SearchOptions::default());
    let options = SearchOptions {
        category: 5,
        language: 3,
        advanced: Advanced {
            flags: 2,
            minimum_rating: 4,
            page_from: 10,
            page_to: 20,
        },
    };
    lists.set_search_options(options);
    assert_eq!(rig.services.lists().search_options(), options);
    assert_eq!(
        rig.services
            .settings
            .with(Clone::clone)
            .unwrap()
            .get("language_filter"),
        Some(&Value::Integer(3))
    );
    store(&rig, "language_filter", Value::Boolean(true));
    assert_eq!(lists.search_options().language, -1);
}

#[test]
fn the_category_and_the_page_range_outlive_the_process_but_the_flags_do_not() {
    let rig = rig();
    let options = SearchOptions {
        category: 0x2ff,
        language: -1,
        advanced: Advanced {
            flags: 2,
            minimum_rating: 4,
            page_from: 10,
            page_to: 20,
        },
    };
    rig.services.lists().set_search_options(options);
    rig.services.flush();

    // Another process reads the file the screens' state is kept in.
    let file = ehviewer_data::remembered::Remembered::new(
        ehviewer_preferences::shared::SharedPreferences::deferred(&rig.services.layout.remembered),
    );
    assert_eq!(file.search_category().unwrap(), Some(0x2ff));
    assert_eq!(
        file.advanced_search().unwrap(),
        Some(ehviewer_data::remembered::AdvancedSearch {
            min_rating: 4,
            from_page: 10,
            to_page: 20,
        })
    );

    let restarted = Library {
        data: Arc::clone(&rig.services.data),
        session: Arc::clone(&rig.services.session),
        settings: rig.services.settings.clone(),
        tags: Arc::clone(&rig.services.tags),
        remembered: Arc::new(file),
        flags: Arc::default(),
    };
    let read = restarted.search_options();
    assert_eq!((read.category, read.advanced.minimum_rating), (0x2ff, 4));
    assert_eq!(read.advanced.flags, 0);
}

#[test]
fn tags_are_translated_only_when_shown_and_the_dictionary_is_loaded() {
    let rig = rig();
    let lists = rig.services.lists();
    assert_eq!(lists.translate_tag("female:cat"), None);
    store(&rig, "show_tag_translations", Value::Boolean(true));
    assert_eq!(lists.translate_tag("female:cat"), None);
    store(&rig, "show_tag_translations", Value::Integer(1));
    assert_eq!(lists.translate_tag("female:cat"), None);
}

#[test]
fn a_loaded_dictionary_translates_the_namespace_and_the_tag() {
    const DATASET: &str = r#"{"data":[{"namespace":"rows","data":{"female":{"name":"F"}}},{"namespace":"female","data":{"aa":{"name":"hint"}}}]}"#;
    let rig = rig();
    let dictionary = rig
        .runtime
        .block_on(Server::start(|request| match request.target.as_str() {
            "/sha" => Reply::ok("one"),
            "/data" => Reply::ok(DATASET),
            _ => Reply::status(404, ""),
        }));
    let origin = dictionary.origin();
    let directory = tempfile::tempdir().unwrap();
    let tags = Arc::new(TagDatabase::new(
        directory.path(),
        Source {
            checksum_file: "tags.sha1".to_owned(),
            checksum_url: format!("{origin}/sha"),
            data_file: "tags.json".to_owned(),
            data_url: format!("{origin}/data"),
            max_bytes: 1024,
            idle_limit: std::time::Duration::from_secs(10),
        },
    ));
    rig.runtime.block_on(tags.refresh(&engine(&origin)));
    let lists = Library {
        data: Arc::clone(&rig.services.data),
        session: Arc::clone(&rig.services.session),
        settings: rig.services.settings.clone(),
        tags,
        remembered: Arc::clone(&rig.services.remembered),
        flags: Arc::default(),
    };
    store(&rig, "show_tag_translations", Value::Boolean(true));
    for language in [Locale::Base, Locale::Ja] {
        lists.tags.follow_locale(language);
        assert_eq!(lists.translate_tag("female:aa"), None, "{language:?}");
    }
    for language in [Locale::ZhCn, Locale::ZhHk, Locale::ZhTw] {
        lists.tags.follow_locale(language);
        assert_eq!(
            lists.translate_tag("female:aa"),
            Some(("F".to_owned(), "hint".to_owned())),
            "{language:?}"
        );
    }
}

#[test]
fn a_translation_keeps_what_the_dictionary_does_not_know() {
    let known = |prefix: &str, tag: &str| match (prefix, tag) {
        ("n", "female") => Some("女性".to_owned()),
        ("f", "cat") => Some("猫".to_owned()),
        _ => None,
    };
    assert_eq!(
        translated("female:cat", known),
        ("女性".to_owned(), "猫".to_owned())
    );
    assert_eq!(
        translated("female:dog", known),
        ("女性".to_owned(), "dog".to_owned())
    );
    assert_eq!(
        translated("unknown:cat", known),
        ("unknown".to_owned(), "cat".to_owned())
    );
    assert_eq!(translated("cat", known), (String::new(), "cat".to_owned()));
}

#[test]
fn a_shuffle_picks_a_range_below_a_hundred() {
    let rig = rig();
    let lists = rig.services.lists();
    for _ in 0..50 {
        assert!((0..100).contains(&lists.random_range()));
        assert!(lists.random_below(3) < 3);
        assert_eq!(lists.random_below(0), 0);
    }
}

#[test]
fn the_display_follows_the_stored_settings() {
    let rig = rig();
    let lists = rig.services.lists();
    assert_eq!(lists.display(), ListDisplay::default());
    store(&rig, "list_mode_2", Value::Integer(1));
    store(&rig, "thumb_columns", Value::Integer(4));
    store(&rig, "detail_size_2", Value::Integer(1));
    store(&rig, "list_tile_size", Value::Integer(50));
    store(&rig, "show_gallery_pages", Value::Boolean(false));
    store(&rig, "show_reading_progress", Value::Boolean(true));
    store(&rig, "show_jpn_title", Value::Boolean(true));
    store(&rig, "show_vote_status", Value::Boolean(true));
    assert_eq!(
        lists.display(),
        ListDisplay {
            grid: true,
            thumb_columns: 4,
            wide_columns: false,
            thumb_size: 50,
            show_pages: false,
            show_progress: true,
            japanese_title: true,
            vote_status: true,
        }
    );
    store(&rig, "list_mode_2", Value::Boolean(true));
    assert!(!lists.display().grid);
}
