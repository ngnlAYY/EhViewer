use std::collections::BTreeMap;
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ehviewer_archive::writer::{CbzEntry, write_generated_cbz};
use ehviewer_domain::comic_info::{GalleryInfo, encode_xml, from_gallery};
use ehviewer_domain::download::DownloadState;
use ehviewer_domain::spider_info::SpiderInfo;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_spider::{Directory, Downloads};
use ehviewer_storage::downloads;
use ehviewer_storage::lists::{self, DownloadLabel};

use crate::FilterMode;
use crate::error::Error;
use crate::event::Event;
use crate::item::{Item, state_code};
use crate::location::{HostLocation, Location};
use crate::sort_mode::{SortField, SortMode, SortOrder};
use crate::testing::{add, fixture, summary};

fn names(library: &super::Library) -> Vec<String> {
    library
        .labels()
        .into_iter()
        .map(|label| label.label)
        .collect()
}

fn order(library: &super::Library) -> Vec<i64> {
    library.items().iter().map(Item::gid).collect()
}

#[test]
fn volatile_states_become_none_when_the_library_opens() {
    let mut fixture = fixture(&[]);
    for (gid, state) in [(1, 1), (2, 2), (3, 3), (4, 4)] {
        let mut item = add(&fixture.library, gid, "T", gid);
        item.state = crate::item::state_from_code(state);
        fixture.library.persist(&item).unwrap();
    }
    fixture.reopen();
    let states: Vec<_> = fixture
        .library
        .items()
        .iter()
        .map(|item| (item.gid(), state_code(item.state)))
        .collect();
    let mut states = states;
    states.sort_unstable();
    assert_eq!(states, [(1, 0), (2, 0), (3, 3), (4, 4)]);
    let stored = downloads::downloads(&fixture.library.database.lock().unwrap()).unwrap();
    assert_eq!(stored.iter().filter(|row| row.state == 0).count(), 2);
}

#[test]
fn the_list_answers_for_its_downloads() {
    let fixture = fixture(&[]);
    let library = &fixture.library;
    add(library, 7, "Seven", 1);
    assert!(library.contains(7));
    assert!(!library.contains(8));
    assert_eq!(library.item(7).unwrap().title(false), "Seven");
    let title = |gid| library.with_item(gid, |item| item.title(false).to_owned());
    assert_eq!(title(7).as_deref(), Some("Seven"));
    assert_eq!(title(404), None);
    assert_eq!(library.state(7), DownloadState::None);
    assert_eq!(library.state(8), DownloadState::Invalid);
    assert!(library.reset_all_reading_progress().is_ok());
    assert_eq!(library.settings().unwrap().threads, 3);
}

#[test]
fn update_pages_stores_a_usable_count_that_differs() {
    let fixture = fixture(&[]);
    let library = &fixture.library;
    assert!(!library.update_pages(9, 5).unwrap());
    let _item = add(library, 1, "One", 1);
    let mut events = library.subscribe();
    assert!(!library.update_pages(1, 3).unwrap());
    assert!(!library.update_pages(1, 0).unwrap());
    assert!(library.update_pages(1, 5).unwrap());
    assert_eq!(library.item(1).unwrap().gallery.pages, 5);
    assert!(library.update_pages(1, 2).unwrap());
    assert_eq!(library.item(1).unwrap().gallery.pages, 2);
    assert!(!library.update_pages(1, 2).unwrap());
    let changes: Vec<_> = std::iter::from_fn(|| events.try_recv().ok()).collect();
    assert!(
        changes
            .iter()
            .any(|event| matches!(event, Event::Changed(item) if item.gallery.pages == 5))
    );
    assert!(
        changes
            .iter()
            .any(|event| matches!(event, Event::Changed(item) if item.gallery.pages == 2))
    );
    let stored = downloads::download_infos(&library.database.lock().unwrap()).unwrap();
    assert_eq!(stored[0].gallery.pages, 2);
}

#[test]
fn a_visit_leaves_the_page_count_of_a_download_over_a_restart() {
    let mut fixture = fixture(&[]);
    let item = add(&fixture.library, 1, "one", 1);
    let visited = ehviewer_storage::library::Gallery {
        pages: 9,
        ..item.gallery
    };
    ehviewer_storage::library::put_history(
        &mut fixture.library.database.lock().unwrap(),
        &visited,
        7,
    )
    .unwrap();

    fixture.reopen();

    assert_eq!(fixture.library.item(1).unwrap().gallery.pages, 3);
}

fn stored_label(library: &super::Library) -> Option<String> {
    let rows = downloads::downloads(&library.database.lock().unwrap()).unwrap();
    rows[0].label.clone()
}

#[test]
fn a_queue_write_keeps_a_label_assigned_after_its_copy_was_taken() {
    let fixture = fixture(&[]);
    let library = &fixture.library;
    let stale = Arc::new(add(library, 1, "One", 1));
    library.add_label(Some("a")).unwrap();
    assert!(library.change_label(&[1], Some("a")).unwrap());

    library.persist_states(&[stale]).unwrap();
    assert_eq!(stored_label(library).as_deref(), Some("a"));
}

#[test]
fn a_queue_write_succeeds_after_the_label_of_its_copy_was_renamed() {
    let fixture = fixture(&[]);
    let library = &fixture.library;
    add(library, 1, "One", 1);
    library.add_label(Some("a")).unwrap();
    assert!(library.change_label(&[1], Some("a")).unwrap());
    let stale = Arc::new(library.item(1).unwrap());
    library.rename_label("a", "b").unwrap();

    library.persist_states(&[stale]).unwrap();
    assert_eq!(stored_label(library).as_deref(), Some("b"));
}

#[test]
fn existing_download_directories_are_imported_once() {
    let mut fixture = fixture(&[]);
    let directory = fixture.downloads().join("42-Old_ title");
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("00000001.jpg"), b"0").unwrap();
    std::fs::write(directory.join("00000002.png"), b"1").unwrap();
    let spider = SpiderInfo {
        gid: 42,
        token: "abcdef1234".to_owned(),
        pages: 2,
        p_token_map: BTreeMap::default(),
        preview_per_page: -1,
    };
    std::fs::write(directory.join(".ehviewer"), spider.to_cbor()).unwrap();
    let comic = from_gallery(GalleryInfo {
        title: Some("Old title".to_owned()),
        title_jpn: Some("旧".to_owned()),
        web: "https://e-hentai.org/g/42/abcdef1234/".to_owned(),
        rating: 4.5,
        pages: 2,
        simple_language: Some("english".to_owned()),
        simple_tags: Some(vec![
            "artist:someone".to_owned(),
            "female:glasses".to_owned(),
        ]),
        tag_groups: None,
    });
    std::fs::write(directory.join("ComicInfo.xml"), encode_xml(&comic).unwrap()).unwrap();
    std::fs::write(directory.join("thumb.webp"), b"thumb").unwrap();
    let unrelated = fixture.downloads().join("notes");
    std::fs::create_dir_all(&unrelated).unwrap();
    std::fs::write(unrelated.join("readme.txt"), b"x").unwrap();
    let library = &fixture.library;
    let mut events = library.subscribe();
    assert_eq!(library.import_existing_downloads().unwrap(), 1);
    let item = library.item(42).expect("imported");
    assert_eq!(item.gallery.gid, 42);
    assert_eq!(item.gallery.token, "abcdef1234");
    assert_eq!(item.gallery.title.as_deref(), Some("Old title"));
    assert_eq!(item.gallery.title_jpn.as_deref(), Some("旧"));
    assert_eq!(item.gallery.pages, 2);
    assert_eq!(item.gallery.rating, 4.5);
    assert_eq!(item.gallery.simple_language.as_deref(), Some("english"));
    assert_eq!(item.gallery.thumb_key.as_deref(), Some("local-42.webp"));
    assert_eq!(item.artists, ["someone"]);
    assert_eq!(item.state, DownloadState::Finished);
    assert_eq!(item.dirname.as_deref(), Some("42-Old_ title"));
    assert!(matches!(
        events.try_recv(),
        Ok(Event::Changed(changed)) if changed.gid() == 42
    ));
    let stored = downloads::download_infos(&library.database.lock().unwrap()).unwrap();
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].dirname.as_deref(), Some("42-Old_ title"));
    assert_eq!(stored[0].artists, ["someone"]);
    assert_eq!(stored[0].download.state, 3);
    assert_eq!(
        downloads::dirname(&library.database.lock().unwrap(), 42)
            .unwrap()
            .unwrap()
            .dirname,
        "42-Old_ title"
    );
    assert_eq!(library.import_existing_downloads().unwrap(), 0);
    let copy = fixture.downloads().join("42-copy");
    std::fs::create_dir_all(&copy).unwrap();
    std::fs::write(copy.join(".ehviewer"), spider.to_cbor()).unwrap();
    assert_eq!(library.import_existing_downloads().unwrap(), 0);
    fixture.reopen();
    assert_eq!(fixture.library.item(42).unwrap().gallery.pages, 2);
    assert_eq!(fixture.library.import_existing_downloads().unwrap(), 0);
}

#[test]
fn existing_downloads_without_thumbnail_keys_recover_local_covers() {
    let fixture = fixture(&[]);
    let library = &fixture.library;
    let item = add(library, 43, "Old title", 1);
    let directory = fixture
        .downloads()
        .join(item.dirname.as_deref().expect("dirname"));
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("00000001.jpg"), b"page").unwrap();

    assert_eq!(library.import_existing_downloads().unwrap(), 0);

    assert_eq!(
        library.item(43).unwrap().gallery.thumb_key.as_deref(),
        Some("local-43.jpg")
    );
}

#[test]
fn an_import_fills_a_stored_gallery_without_replacing_what_it_holds() {
    let fixture = fixture(&[]);
    let directory = fixture.downloads().join("42-Folder title");
    std::fs::create_dir_all(&directory).unwrap();
    let comic = from_gallery(GalleryInfo {
        title: Some("Folder title".to_owned()),
        title_jpn: Some("旧".to_owned()),
        web: "https://e-hentai.org/g/42/abcdef1234/".to_owned(),
        rating: 1.0,
        pages: 2,
        simple_language: Some("english".to_owned()),
        simple_tags: None,
        tag_groups: None,
    });
    std::fs::write(directory.join("ComicInfo.xml"), encode_xml(&comic).unwrap()).unwrap();
    std::fs::write(directory.join("thumb.webp"), b"thumb").unwrap();
    let library = &fixture.library;
    // The row a history entry keeps.
    let stored = ehviewer_storage::library::Gallery {
        gid: 42,
        token: "stored-token".to_owned(),
        title: Some("Stored title".to_owned()),
        title_jpn: None,
        thumb_key: Some("ab/cd-key".to_owned()),
        category: 4,
        posted: Some("2020-01-02 03:04".to_owned()),
        uploader: Some("someone".to_owned()),
        rating: 4.5,
        simple_tags: Some(vec!["female:glasses".to_owned()]),
        // The site counts more pages than the directory holds.
        pages: 9,
        simple_language: Some(String::new()),
        favorite_slot: 3,
    };
    ehviewer_storage::library::put_history(&mut library.database.lock().unwrap(), &stored, 7)
        .unwrap();

    assert_eq!(library.import_existing_downloads().unwrap(), 1);

    let expected = ehviewer_storage::library::Gallery {
        title_jpn: Some("旧".to_owned()),
        pages: 2,
        simple_language: Some("english".to_owned()),
        ..stored.clone()
    };
    let row = ehviewer_storage::library::gallery(&library.database.lock().unwrap(), 42)
        .unwrap()
        .unwrap();
    assert_eq!(row, expected);
    assert_eq!(library.item(42).unwrap().gallery, expected);
}

#[test]
fn a_listed_download_without_a_cover_keeps_an_empty_thumbnail_key() {
    let fixture = fixture(&[]);
    let library = &fixture.library;
    let directory = |item: &Item| {
        fixture
            .downloads()
            .join(item.dirname.as_deref().expect("dirname"))
    };
    add(library, 44, "No directory", 1);
    let empty = add(library, 45, "Empty directory", 2);
    std::fs::create_dir_all(directory(&empty)).unwrap();
    let unfinished = add(library, 46, "Unfinished page", 3);
    std::fs::create_dir_all(directory(&unfinished)).unwrap();
    std::fs::write(directory(&unfinished).join("00000001.tmp"), b"part").unwrap();

    assert_eq!(library.import_existing_downloads().unwrap(), 0);

    for gid in [44, 45, 46] {
        let key = library.item(gid).unwrap().gallery.thumb_key;
        assert!(key.is_none_or(|key| key.is_empty()), "download {gid}");
    }
}

#[test]
fn existing_downloads_use_web_identity_and_download_metadata() {
    let fixture = fixture(&[]);
    let renamed = fixture.downloads().join("renamed");
    std::fs::create_dir_all(&renamed).unwrap();
    std::fs::write(renamed.join("00000001.jpg"), b"0").unwrap();
    let comic = from_gallery(GalleryInfo {
        title: Some("Web title".to_owned()),
        title_jpn: None,
        web: "https://e-hentai.org/g/77/fedcba9876/".to_owned(),
        rating: 3.0,
        pages: 2,
        simple_language: Some("english".to_owned()),
        simple_tags: None,
        tag_groups: None,
    });
    std::fs::write(renamed.join("ComicInfo.xml"), encode_xml(&comic).unwrap()).unwrap();
    let metadata_only = fixture.downloads().join("88-Old directory");
    std::fs::create_dir_all(&metadata_only).unwrap();
    std::fs::write(metadata_only.join("00000001.webp"), b"page").unwrap();
    let spider = SpiderInfo {
        gid: 88,
        token: "0123456789".to_owned(),
        pages: 1,
        p_token_map: BTreeMap::default(),
        preview_per_page: -1,
    };
    std::fs::write(metadata_only.join(".ehviewer"), spider.to_cbor()).unwrap();
    let library = &fixture.library;
    assert_eq!(library.import_existing_downloads().unwrap(), 2);
    let partial = library.item(77).expect("web import");
    assert_eq!(partial.gallery.gid, 77);
    assert_eq!(partial.gallery.token, "fedcba9876");
    assert_eq!(partial.gallery.title.as_deref(), Some("Web title"));
    assert_eq!(partial.gallery.pages, 2);
    assert_eq!(partial.gallery.thumb_key.as_deref(), Some("local-77.jpg"));
    assert_eq!(partial.state, DownloadState::None);
    assert_eq!(partial.dirname.as_deref(), Some("renamed"));
    let local = library.item(88).expect("metadata import");
    assert_eq!(local.gallery.gid, 88);
    assert_eq!(local.gallery.token, "0123456789");
    assert_eq!(local.gallery.title.as_deref(), Some("Old directory"));
    assert_eq!(local.gallery.pages, 1);
    assert_eq!(local.gallery.thumb_key.as_deref(), Some("local-88.webp"));
    assert_eq!(local.gallery.simple_tags, None);
    assert_eq!(local.state, DownloadState::Finished);
}

#[test]
fn an_archive_only_directory_imports_from_its_name_and_archive() {
    let fixture = fixture(&[]);
    let directory = fixture.downloads().join("99-Archive only");
    std::fs::create_dir_all(&directory).unwrap();
    let entries = vec![
        CbzEntry::new("00000001.jpg", std::io::Cursor::new(b"page".to_vec())),
        CbzEntry::new(
            "ComicInfo.xml",
            std::io::Cursor::new(b"<ComicInfo><PageCount>1</PageCount></ComicInfo>".to_vec()),
        ),
    ];
    let bytes = write_generated_cbz(Vec::new(), entries, 1).unwrap();
    std::fs::write(directory.join("99.cbz"), bytes).unwrap();
    let library = &fixture.library;
    assert_eq!(library.import_existing_downloads().unwrap(), 1);
    let item = library.item(99).expect("archive import");
    assert_eq!(item.gallery.gid, 99);
    assert_eq!(item.gallery.token, "");
    assert_eq!(item.gallery.title.as_deref(), Some("Archive only"));
    assert_eq!(item.gallery.pages, 1);
    assert_eq!(item.gallery.thumb_key.as_deref(), Some("local-99.jpg"));
    assert_eq!(item.state, DownloadState::Finished);
    assert_eq!(item.dirname.as_deref(), Some("99-Archive only"));
}

#[test]
fn labels_are_added_once_and_the_default_group_is_not_a_label() {
    let fixture = fixture(&[]);
    let library = &fixture.library;
    assert!(library.add_label(None).unwrap().is_none());
    let first = library.add_label(Some("a")).unwrap().unwrap();
    assert_eq!((first.label.as_str(), first.position), ("a", 0));
    assert!(first.id.is_some());
    assert!(library.add_label(Some("a")).unwrap().is_none());
    assert_eq!(library.add_label(Some("b")).unwrap().unwrap().position, 1);
    let stored = lists::download_labels(&fixture.library.database.lock().unwrap()).unwrap();
    assert_eq!(stored.len(), 2);
}

#[test]
fn downloads_change_labels_only_to_existing_ones() {
    let fixture = fixture(&[]);
    let library = &fixture.library;
    add(library, 1, "One", 1);
    add(library, 2, "Two", 2);
    library.add_label(Some("a")).unwrap();
    assert!(!library.change_label(&[1], Some("missing")).unwrap());
    assert_eq!(library.item(1).unwrap().label, None);
    assert!(library.change_label(&[1, 99], Some("a")).unwrap());
    assert_eq!(library.item(1).unwrap().label.as_deref(), Some("a"));
    assert_eq!(library.item(2).unwrap().label, None);
    let stored = downloads::downloads(&library.database.lock().unwrap()).unwrap();
    assert_eq!(
        stored
            .iter()
            .filter(|row| row.label.as_deref() == Some("a"))
            .count(),
        1
    );
    assert!(library.change_label(&[1], None).unwrap());
    assert_eq!(library.item(1).unwrap().label, None);
}

#[test]
fn renaming_a_label_moves_its_downloads_and_an_unknown_name_changes_nothing() {
    let fixture = fixture(&[]);
    let library = &fixture.library;
    add(library, 1, "One", 1);
    library.add_label(Some("a")).unwrap();
    library.add_label(Some("b")).unwrap();
    library.change_label(&[1], Some("a")).unwrap();
    library.rename_label("nothing", "x").unwrap();
    library.rename_label("a", "c").unwrap();
    assert_eq!(names(library), ["c", "b"]);
    assert_eq!(library.item(1).unwrap().label.as_deref(), Some("c"));
    let stored = downloads::downloads(&library.database.lock().unwrap()).unwrap();
    assert_eq!(stored[0].label.as_deref(), Some("c"));
    assert!(matches!(
        library.rename_label("c", "b"),
        Err(Error::Storage(_))
    ));
    assert_eq!(names(library), ["c", "b"]);
    assert_eq!(library.item(1).unwrap().label.as_deref(), Some("c"));
}

#[test]
fn deleting_a_label_closes_the_gap_and_frees_its_downloads() {
    let fixture = fixture(&[]);
    let library = &fixture.library;
    add(library, 1, "One", 1);
    for name in ["a", "b", "c"] {
        library.add_label(Some(name)).unwrap();
    }
    library.change_label(&[1], Some("b")).unwrap();
    library.delete_label("b").unwrap();
    assert_eq!(names(library), ["a", "c"]);
    let positions: Vec<i32> = library
        .labels()
        .iter()
        .map(|label| label.position)
        .collect();
    assert_eq!(positions, [0, 1]);
    assert_eq!(library.item(1).unwrap().label, None);
    let stored = lists::download_labels(&library.database.lock().unwrap()).unwrap();
    assert_eq!(
        stored
            .iter()
            .map(|label| (label.label.as_str(), label.position))
            .collect::<Vec<_>>(),
        [("a", 0), ("c", 1)]
    );
    assert!(matches!(
        library.delete_label("b"),
        Err(Error::UnknownLabel(_))
    ));
}

#[test]
fn labels_move_and_store_the_positions_between() {
    let fixture = fixture(&[]);
    let library = &fixture.library;
    for name in ["a", "b", "c", "d"] {
        library.add_label(Some(name)).unwrap();
    }
    library.move_label(0, 2).unwrap();
    assert_eq!(names(library), ["b", "c", "a", "d"]);
    library.move_label(1, 1).unwrap();
    library.move_label(3, 0).unwrap();
    assert_eq!(names(library), ["d", "b", "c", "a"]);
    let stored = lists::download_labels(&library.database.lock().unwrap()).unwrap();
    assert_eq!(
        stored
            .iter()
            .map(|label| label.label.as_str())
            .collect::<Vec<_>>(),
        ["d", "b", "c", "a"]
    );
    assert!(matches!(library.move_label(0, 4), Err(Error::InvalidInput)));
    assert!(matches!(library.move_label(9, 9), Err(Error::InvalidInput)));
}

#[test]
fn the_list_sorts_by_the_mode_and_inserts_in_the_settings_order() {
    let fixture = fixture(&[("download_sort_mode", Value::Integer(0))]);
    let library = &fixture.library;
    add(library, 3, "c", 10);
    add(library, 1, "a", 30);
    add(library, 2, "b", 20);
    assert_eq!(order(library), [1, 2, 3]);
    library
        .sort(SortMode {
            field: SortField::Time,
            order: SortOrder::Descending,
            group: false,
        })
        .unwrap();
    assert_eq!(order(library), [1, 2, 3]);
    library
        .sort(SortMode {
            field: SortField::Title,
            order: SortOrder::Descending,
            group: false,
        })
        .unwrap();
    assert_eq!(order(library), [3, 2, 1]);
}

#[test]
fn the_filter_matches_labels_states_artists_and_keywords() {
    let fixture = fixture(&[]);
    let library = &fixture.library;
    add(library, 1, "Alpha", 1);
    add(library, 2, "Beta", 2);
    library.add_label(Some("a")).unwrap();
    library.change_label(&[1], Some("a")).unwrap();
    library.artists_written(2, &["someone".to_owned()]);
    let all = |mode, label: Option<&str>, state, keyword: &str| {
        let mut found = library.filter(mode, label, state, keyword);
        found.sort_unstable();
        found
    };
    assert_eq!(all(FilterMode::Custom, Some("a"), None, ""), [1]);
    assert_eq!(all(FilterMode::Custom, None, None, ""), [2]);
    assert_eq!(all(FilterMode::Custom, Some(""), Some(0), "alp"), [1]);
    assert_eq!(
        all(FilterMode::Custom, Some(""), Some(3), ""),
        Vec::<i64>::new()
    );
    assert_eq!(all(FilterMode::Artist, Some("someone"), None, ""), [2]);
    assert_eq!(all(FilterMode::Artist, None, None, ""), [1]);
}

#[test]
fn imported_downloads_and_labels_join_the_list() {
    let source = fixture(&[]);
    add(&source.library, 5, "Five", 5);
    let row = source.library.item(5).unwrap().to_row();
    let target = fixture(&[]);
    add(&target.library, 6, "Six", 6);
    target
        .library
        .adopt_imported(
            vec![DownloadLabel {
                label: "x".to_owned(),
                position: 0,
                id: Some(1),
            }],
            vec![row],
        )
        .unwrap();
    assert_eq!(names(&target.library), ["x"]);
    assert_eq!(order(&target.library), [6, 5]);
    target
        .library
        .adopt_imported(Vec::new(), Vec::new())
        .unwrap();
    assert_eq!(order(&target.library), [6, 5]);
}

#[test]
fn a_gallery_directory_is_named_once_and_found_again() {
    let fixture = fixture(&[]);
    let library = &fixture.library;
    let mut gallery = summary(42, "A: title?");
    let directory = library.directory(&gallery, false).unwrap();
    assert!(directory.is_none());
    assert!(library.directory(&gallery, true).unwrap().is_some());
    assert!(fixture.downloads().join("42-A_ title_").is_dir());
    gallery.title = "Renamed".to_owned();
    assert_eq!(library.dirname(&gallery).unwrap(), "42-A_ title_");
    assert!(library.directory(&gallery, false).unwrap().is_some());
    let stored = downloads::dirname(&library.database.lock().unwrap(), 42)
        .unwrap()
        .unwrap();
    assert_eq!(stored.dirname, "42-A_ title_");
}

#[test]
fn a_thumbnail_key_is_stored_in_the_gallery_row_and_the_list() {
    let fixture = fixture(&[]);
    let library = &fixture.library;
    add(library, 9, "Nine", 1);
    library.set_thumbnail_key(9, "ab/cd/new.png").unwrap();
    assert_eq!(
        library.item(9).unwrap().gallery.thumb_key.as_deref(),
        Some("ab/cd/new.png")
    );
    let stored = ehviewer_storage::library::gallery(&library.database.lock().unwrap(), 9)
        .unwrap()
        .unwrap();
    assert_eq!(stored.thumb_key.as_deref(), Some("ab/cd/new.png"));
    assert!(matches!(
        library.set_thumbnail_key(10, "x.png"),
        Err(Error::InvalidInput)
    ));
}

#[test]
fn the_japanese_title_names_the_directory_when_it_is_preferred() {
    let fixture = fixture(&[("show_jpn_title", Value::Boolean(true))]);
    let mut gallery = summary(43, "English");
    gallery.title_japanese = Some("日本語".to_owned());
    assert_eq!(fixture.library.dirname(&gallery).unwrap(), "43-日本語");
}

#[test]
fn a_download_location_that_is_a_file_is_an_io_error() {
    let fixture = fixture(&[("show_jpn_title", Value::Integer(1))]);
    let gallery = summary(44, "T");
    assert!(
        fixture
            .library
            .directory(&gallery, false)
            .unwrap()
            .is_none()
    );
    std::fs::remove_dir_all(fixture.downloads()).unwrap();
    std::fs::write(fixture.downloads(), b"file").unwrap();
    assert!(fixture.library.directory(&gallery, true).is_err());
}

#[test]
fn artists_are_stored_only_for_downloads_in_the_list() {
    let fixture = fixture(&[]);
    let library = &fixture.library;
    add(library, 1, "One", 1);
    let mut events = library.subscribe();
    library.artists_written(9, &["ignored".to_owned()]);
    assert!(events.try_recv().is_err());
    library.artists_written(1, &["x".to_owned(), "y".to_owned()]);
    assert!(
        matches!(events.try_recv(), Ok(Event::Changed(item)) if item.gid() == 1 && item.artists == ["x", "y"])
    );
    assert_eq!(library.item(1).unwrap().artists, ["x", "y"]);
    let stored = downloads::download_infos(&library.database.lock().unwrap()).unwrap();
    assert_eq!(stored[0].artists, ["x", "y"]);
    library.artists_written(1, &[]);
    assert_eq!(library.item(1).unwrap().artists, Vec::<String>::new());
}

#[test]
fn removing_downloads_reports_them_and_their_files_go_on_request() {
    let fixture = fixture(&[]);
    let library = &fixture.library;
    let one = add(library, 1, "One", 1);
    add(library, 2, "Two", 2);
    let mut events = library.subscribe();
    library.directory(&one.summary(), true).unwrap();
    assert!(fixture.downloads().join("1-One").is_dir());
    let removed = library.remove(&[1, 99]).unwrap();
    assert_eq!(removed.len(), 1);
    assert_eq!(order(library), [2]);
    assert!(matches!(events.try_recv(), Ok(Event::Removed(item)) if item.gid() == 1));
    assert!(events.try_recv().is_err());
    library.remove_files(&removed[0]).unwrap();
    assert!(!fixture.downloads().join("1-One").exists());
    assert!(
        downloads::dirname(&library.database.lock().unwrap(), 1)
            .unwrap()
            .is_none()
    );
    library.remove_files(&removed[0]).unwrap();
    let mut nameless = removed[0].clone();
    nameless.dirname = None;
    library.remove_files(&nameless).unwrap();
}

/// The host's location, which looks a directory up while it removes one, and on
/// request has a removal begin during a lookup.
struct Watched {
    host: HostLocation,
    library: std::sync::OnceLock<std::sync::Weak<super::Library>>,
    /// What lookups during removals found, and whether the next removal fails.
    found: std::sync::Mutex<Vec<bool>>,
    fail: AtomicBool,
    removal_begins: AtomicBool,
}

impl Watched {
    fn finds(&self) -> bool {
        let library = self.library.get().and_then(std::sync::Weak::upgrade);
        library
            .unwrap()
            .directory(&summary(1, "One"), false)
            .unwrap()
            .is_some()
    }
}

impl Location for Watched {
    fn root(&self) -> io::Result<Option<Arc<dyn Directory>>> {
        self.host.root()
    }

    fn directories(&self) -> io::Result<Vec<String>> {
        self.host.directories()
    }

    fn directory(&self, dirname: &str, create: bool) -> io::Result<Option<Arc<dyn Directory>>> {
        if self.removal_begins.swap(false, Ordering::SeqCst) {
            let library = self.library.get().and_then(std::sync::Weak::upgrade);
            library.unwrap().removals.lock().unwrap().push(1);
        }
        self.host.directory(dirname, create)
    }

    fn remove(&self, dirname: &str) -> io::Result<()> {
        let found = self.finds();
        self.found.lock().unwrap().push(found);
        if self.fail.swap(false, Ordering::SeqCst) {
            return Err(io::Error::other("refused"));
        }
        self.host.remove(dirname)
    }
}

#[test]
fn a_directory_that_is_being_removed_is_not_found() {
    let fixture = fixture(&[]);
    let location = Arc::new(Watched {
        host: HostLocation::new(fixture.downloads()),
        library: std::sync::OnceLock::new(),
        found: std::sync::Mutex::default(),
        fail: AtomicBool::new(true),
        removal_begins: AtomicBool::new(false),
    });
    let library = super::Library::open(
        crate::testing::writer(&fixture.temp.path().join("eh.db")),
        location.clone(),
        SharedPreferences::deferred(fixture.temp.path().join("settings.preferences_pb")),
        Arc::new(|| 0),
    )
    .unwrap();
    location.library.set(Arc::downgrade(&library)).unwrap();
    let item = add(&library, 1, "One", 1);
    library.directory(&item.summary(), true).unwrap();
    let item = library.item(1).unwrap();

    // A removal that fails ends the mark too.
    assert!(library.remove_files(&item).is_err());
    assert!(location.finds());
    library.remove_files(&item).unwrap();
    assert_eq!(*location.found.lock().unwrap(), [false, false]);

    library.directory(&item.summary(), true).unwrap();
    assert!(location.finds());
    location.removal_begins.store(true, Ordering::SeqCst);
    assert!(!location.finds());
}

#[test]
fn metadata_fills_missing_pages_tags_and_artists_from_the_files() {
    let fixture = fixture(&[]);
    let library = &fixture.library;
    for gid in [1, 2, 3] {
        let mut item = add(library, gid, "T", gid);
        item.gallery.pages = 0;
        item.gallery.simple_tags = None;
        library.persist(&item).unwrap();
        library.discard(gid);
        library.insert(item).unwrap();
    }
    let one = library.directory(&summary(1, "T"), true).unwrap().unwrap();
    one.write_file(
        "ComicInfo.xml",
        b"<ComicInfo><Penciller>p, q</Penciller><PageCount>7</PageCount><Tags>a, b</Tags></ComicInfo>",
    )
    .unwrap();
    let two = library.directory(&summary(2, "T"), true).unwrap().unwrap();
    let info = ehviewer_domain::spider_info::SpiderInfo {
        gid: 2,
        token: "abcdef1234".to_owned(),
        pages: 9,
        preview_per_page: 20,
        p_token_map: std::collections::BTreeMap::new(),
    };
    two.write_file(".ehviewer", &info.to_cbor()).unwrap();
    let mut events = library.subscribe();
    library.read_metadata_from_local().unwrap();
    let changed: Vec<_> = std::iter::from_fn(|| events.try_recv().ok()).collect();
    assert!(changed.iter().any(
        |event| matches!(event, Event::Changed(item) if item.gid() == 1 && item.artists == ["p", "q"])
    ));
    // A download whose page count alone was filled is announced too.
    assert!(
        changed
            .iter()
            .any(|event| matches!(event, Event::Changed(item) if item.gid() == 2))
    );
    let one = library.item(1).unwrap();
    assert_eq!(one.gallery.pages, 7);
    assert_eq!(one.artists, ["p", "q"]);
    assert!(one.gallery.simple_tags.is_some());
    assert_eq!(library.item(2).unwrap().gallery.pages, 9);
    assert_eq!(library.item(3).unwrap().gallery.pages, 0);
    let stored = downloads::download_infos(&library.database.lock().unwrap()).unwrap();
    let stored = stored.iter().find(|row| row.gallery.gid == 1).unwrap();
    assert_eq!(
        (stored.gallery.pages, stored.artists.clone()),
        (7, vec!["p".to_owned(), "q".to_owned()])
    );
}

#[test]
fn a_metadata_step_whose_download_changed_is_dropped() {
    let fixture = fixture(&[]);
    let library = &fixture.library;
    let mut item = add(library, 1, "T", 1);
    item.gallery.pages = 0;
    library.discard(1);
    library.insert(item).unwrap();
    let directory = library.directory(&summary(1, "T"), true).unwrap().unwrap();
    directory
        .write_file(
            "ComicInfo.xml",
            b"<ComicInfo><PageCount>7</PageCount></ComicInfo>",
        )
        .unwrap();
    let pinned = vec![super::metadata::Pinned::new(library.item(1).unwrap())];
    let patches = vec![ehviewer_domain::download_metadata::Patch {
        index: 0,
        pages: Some(7),
        update_tags: false,
        simple_tags: None,
        artists: None,
        persist_gallery: true,
        persist_artists: false,
    }];
    library.lists().items[0].gallery.pages = 5;
    library.apply_patches(&pinned, &patches).unwrap();
    assert_eq!(library.item(1).unwrap().gallery.pages, 5);
    library.discard(1);
    library.apply_patches(&pinned, &patches).unwrap();
}

#[test]
fn unreadable_settings_surface_as_errors() {
    let fixture = fixture(&[("download_delay_3", Value::Integer(-1))]);
    assert!(matches!(fixture.library.settings(), Err(Error::Setting(_))));
    assert!(fixture.library.sort(crate::sort_mode::DEFAULT).is_err());
    assert!(
        fixture
            .library
            .insert(Item::new(&summary(1, "T"), "1-T".to_owned(), None, 1))
            .is_err()
    );
}

#[test]
fn unreadable_settings_still_let_imported_downloads_join_the_lists() {
    let fixture = fixture(&[("download_delay_3", Value::Integer(-1))]);
    let row = Item::new(&summary(5, "Five"), "5-Five".to_owned(), None, 5).to_row();
    assert!(matches!(
        fixture.library.adopt_imported(Vec::new(), vec![row]),
        Err(Error::Setting(_))
    ));
    assert!(fixture.library.item(5).is_some());
}

fn platform() -> ehviewer_storage::writer::Platform {
    ehviewer_storage::writer::Platform {
        journal: ehviewer_storage::writer::JournalMode::WriteAheadLogging,
        page_size: 4096,
        locale: "en_US".to_owned(),
    }
}

#[test]
fn an_exported_database_imports_into_another_library() {
    let source = fixture(&[]);
    add(&source.library, 11, "Eleven", 5);
    source.library.add_label(Some("Mine")).unwrap();
    let mut copy = Vec::new();
    let written = source.library.export_database(&mut copy).unwrap();
    assert_eq!(usize::try_from(written).unwrap(), copy.len());

    let target = fixture(&[]);
    let scratch = target.temp.path().join("tmp.db");
    target
        .library
        .import_database(&mut copy.as_slice(), &scratch, &platform())
        .unwrap();

    assert!(target.library.contains(11));
    assert!(names(&target.library).contains(&"Mine".to_owned()));
    assert!(!scratch.exists());
}

#[test]
fn an_import_restores_the_label_and_place_of_a_download_listed_anew() {
    let source = fixture(&[]);
    add(&source.library, 11, "Eleven", 5);
    source.library.add_label(Some("Mine")).unwrap();
    source.library.change_label(&[11], Some("Mine")).unwrap();
    source.library.artists_written(11, &["someone".to_owned()]);
    add(&source.library, 12, "Twelve", 7);
    let mut copy = Vec::new();
    source.library.export_database(&mut copy).unwrap();
    // Listed anew, later and without labels or artists.
    let mut target = fixture(&[]);
    add(&target.library, 12, "Twelve", 100);
    add(&target.library, 11, "Eleven", 101);
    let listed_anew = order(&target.library);
    let mut events = target.library.subscribe();
    let scratch = target.temp.path().join("tmp.db");

    target
        .library
        .import_database(&mut copy.as_slice(), &scratch, &platform())
        .unwrap();

    let restored = |library: &super::Library| {
        let item = library.item(11).unwrap();
        assert_eq!((item.label.as_deref(), item.time), (Some("Mine"), 5));
        assert_eq!(item.artists, ["someone"]);
        let item = library.item(12).unwrap();
        assert_eq!((item.label.as_deref(), item.time), (None, 7));
    };
    restored(&target.library);
    let reordered = order(&target.library);
    assert_ne!(reordered, listed_anew);
    let mut changed: Vec<i64> = std::iter::from_fn(|| events.try_recv().ok())
        .filter_map(|event| match event {
            Event::Changed(item) => Some(item.gid()),
            _ => None,
        })
        .collect();
    changed.sort_unstable();
    assert_eq!(changed, [11, 12]);
    target.reopen();
    restored(&target.library);
}

#[test]
fn a_backup_download_holds_the_backup_page_count_over_a_history_row() {
    let source = fixture(&[]);
    let item = add(&source.library, 11, "Eleven", 5);
    let mut copy = Vec::new();
    source.library.export_database(&mut copy).unwrap();
    let mut target = fixture(&[]);
    let visited = ehviewer_storage::library::Gallery {
        pages: 9,
        ..item.gallery
    };
    ehviewer_storage::library::put_history(
        &mut target.library.database.lock().unwrap(),
        &visited,
        7,
    )
    .unwrap();
    let scratch = target.temp.path().join("tmp.db");

    target
        .library
        .import_database(&mut copy.as_slice(), &scratch, &platform())
        .unwrap();

    assert_eq!(target.library.item(11).unwrap().gallery.pages, 3);
    target.reopen();
    assert_eq!(target.library.item(11).unwrap().gallery.pages, 3);
}

#[test]
fn an_import_of_a_file_that_is_no_database_is_an_io_error() {
    let target = fixture(&[]);
    let scratch = target.temp.path().join("tmp.db");
    let error = target
        .library
        .import_database(&mut &b"not a database"[..], &scratch, &platform())
        .unwrap_err();
    assert!(matches!(error, Error::Io(_)), "{error}");
    assert_eq!(target.library.items(), Vec::new());
}

#[test]
fn an_import_reads_its_source_with_the_database_free() {
    struct Probe<'a>(&'a super::Library, &'a [u8]);
    impl std::io::Read for Probe<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            assert!(self.0.database.try_lock().is_ok());
            self.1.read(buffer)
        }
    }
    let source = fixture(&[]);
    add(&source.library, 11, "Eleven", 5);
    let mut copy = Vec::new();
    source.library.export_database(&mut copy).unwrap();
    let target = fixture(&[]);
    let scratch = target.temp.path().join("tmp.db");
    target
        .library
        .import_database(&mut Probe(&target.library, &copy), &scratch, &platform())
        .unwrap();
    assert!(target.library.contains(11));
    assert!(!scratch.exists());
    assert!(!scratch.with_extension("source").exists());
}

#[test]
fn an_import_of_a_source_that_cannot_be_read_changes_nothing() {
    struct Broken;
    impl std::io::Read for Broken {
        fn read(&mut self, _buffer: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::from(std::io::ErrorKind::ConnectionReset))
        }
    }
    let target = fixture(&[]);
    let scratch = target.temp.path().join("tmp.db");
    let error = target
        .library
        .import_database(&mut Broken, &scratch, &platform())
        .unwrap_err();
    assert!(matches!(error, Error::Io(_)), "{error}");
    assert!(!scratch.exists());
    assert!(!scratch.with_extension("source").exists());
}

#[test]
fn an_import_cannot_use_the_library_database_as_its_scratch_copy() {
    let target = fixture(&[]);
    let current = target.temp.path().join("eh.db");
    let error = target
        .library
        .import_database(&mut &b""[..], &current, &platform())
        .unwrap_err();
    assert!(matches!(error, Error::InvalidInput));
}

#[test]
fn an_export_that_cannot_be_written_is_an_io_error() {
    struct Refusing;
    impl std::io::Write for Refusing {
        fn write(&mut self, _bytes: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let source = fixture(&[]);
    let error = source.library.export_database(&mut Refusing).unwrap_err();
    assert!(matches!(error, Error::Io(_)), "{error}");
}

#[test]
fn a_stored_favorite_is_shown_on_its_download_only() {
    let fixture = fixture(&[]);
    add(&fixture.library, 1, "One", 1);
    let mut events = fixture.library.subscribe();
    fixture.library.set_favorite_slot(2, 4);
    assert!(events.try_recv().is_err());
    fixture.library.set_favorite_slot(1, 4);
    assert_eq!(fixture.library.item(1).unwrap().gallery.favorite_slot, 4);
    assert!(matches!(events.try_recv(), Ok(Event::Changed(item)) if item.gid() == 1));
}

#[test]
fn a_download_removed_without_its_files_stays_removed() {
    let mut fixture = fixture(&[]);
    add(&fixture.library, 42, "Kept", 1);
    let name = fixture.library.item(42).unwrap().dirname.unwrap();
    let directory = fixture.downloads().join(name);
    std::fs::create_dir_all(&directory).unwrap();
    let spider = SpiderInfo {
        gid: 42,
        token: "abcdef1234".to_owned(),
        pages: 2,
        p_token_map: BTreeMap::default(),
        preview_per_page: -1,
    };
    std::fs::write(directory.join(".ehviewer"), spider.to_cbor()).unwrap();
    fixture.library.remove(&[42]).unwrap();
    assert_eq!(fixture.library.import_existing_downloads().unwrap(), 0);
    fixture.reopen();
    assert_eq!(fixture.library.import_existing_downloads().unwrap(), 0);
    assert!(directory.join(".ehviewer").exists());
}

#[test]
fn a_gallery_only_read_is_imported_when_its_directory_appears() {
    let fixture = fixture(&[]);
    let gallery = summary(42, "Read");
    let looked_up = fixture.library.directory(&gallery, false).unwrap();
    assert!(looked_up.is_none());
    let directory = fixture.downloads().join("42-Read");
    std::fs::create_dir_all(&directory).unwrap();
    let spider = SpiderInfo {
        gid: 42,
        token: "abcdef1234".to_owned(),
        pages: 2,
        p_token_map: BTreeMap::default(),
        preview_per_page: -1,
    };
    std::fs::write(directory.join(".ehviewer"), spider.to_cbor()).unwrap();
    assert_eq!(fixture.library.import_existing_downloads().unwrap(), 1);
}

#[test]
fn the_writes_of_a_download_keep_the_favorite_another_writer_stored() {
    let fixture = fixture(&[]);
    let library = &fixture.library;
    let item = add(library, 1, "One", 1);
    let mut other = crate::testing::writer(&fixture.temp.path().join("eh.db"));
    ehviewer_storage::library::update_favorite_slot(&mut other, 1, 3).unwrap();
    let stored = || {
        downloads::download_infos(&other).unwrap()[0]
            .gallery
            .clone()
    };

    library
        .persist_states(&[std::sync::Arc::new(item)])
        .unwrap();
    assert_eq!(stored().favorite_slot, 3);
    library.update_pages(1, 5).unwrap();
    library.set_thumbnail_key(1, "key").unwrap();
    let gallery = stored();
    assert_eq!(
        (
            gallery.favorite_slot,
            gallery.pages,
            gallery.thumb_key.as_deref()
        ),
        (3, 5, Some("key"))
    );
}

#[test]
fn a_metadata_step_that_cannot_be_stored_is_listed_and_reported() {
    let fixture = fixture(&[]);
    let library = &fixture.library;
    add(library, 1, "One", 1);
    // Artists cannot be stored for a download without a row.
    library
        .insert(Item::new(&summary(2, "Two"), "2-Two".to_owned(), None, 2))
        .unwrap();
    let pinned: Vec<_> = [1, 2]
        .map(|gid| super::metadata::Pinned::new(library.item(gid).unwrap()))
        .into();
    let pages = ehviewer_domain::download_metadata::Patch {
        index: 0,
        pages: Some(7),
        update_tags: false,
        simple_tags: None,
        artists: None,
        persist_gallery: true,
        persist_artists: false,
    };
    let artists = ehviewer_domain::download_metadata::Patch {
        index: 1,
        pages: None,
        update_tags: false,
        simple_tags: None,
        artists: Some(vec!["a".to_owned()]),
        persist_gallery: false,
        persist_artists: true,
    };
    let mut events = library.subscribe();
    assert!(library.apply_patches(&pinned, &[pages, artists]).is_err());
    assert_eq!(library.item(1).unwrap().gallery.pages, 7);
    assert_eq!(library.item(2).unwrap().artists, ["a"]);
    for gid in [1, 2] {
        assert!(matches!(events.try_recv(), Ok(Event::Changed(item)) if item.gid() == gid));
    }
    assert!(events.try_recv().is_err());
}

#[test]
fn artists_that_cannot_be_stored_are_listed_and_reported() {
    let fixture = fixture(&[]);
    let library = &fixture.library;
    library
        .insert(Item::new(&summary(1, "One"), "1-One".to_owned(), None, 1))
        .unwrap();
    let mut events = library.subscribe();
    library.artists_written(1, &["x".to_owned()]);
    assert_eq!(library.item(1).unwrap().artists, ["x"]);
    assert!(matches!(events.try_recv(), Ok(Event::Changed(_))));
}

#[test]
fn a_listed_gallery_is_not_listed_twice() {
    let fixture = fixture(&[]);
    let library = &fixture.library;
    let item = add(library, 1, "One", 1);
    library.insert(item.clone()).unwrap();
    let mut events = library.subscribe();
    library
        .adopt_imported(Vec::new(), vec![item.to_row()])
        .unwrap();
    assert_eq!(order(library), [1]);
    assert!(events.try_recv().is_err());
    let row = Item::new(&summary(2, "Two"), "2-Two".to_owned(), None, 2).to_row();
    library.adopt_imported(Vec::new(), vec![row]).unwrap();
    assert!(matches!(events.try_recv(), Ok(Event::Changed(item)) if item.gid() == 2));
}

#[test]
fn a_directory_made_for_a_listed_download_is_named_in_the_list() {
    let fixture = fixture(&[]);
    let library = &fixture.library;
    let mut item = Item::new(&summary(1, "One"), String::new(), None, 1);
    item.dirname = None;
    library.persist(&item).unwrap();
    library.insert(item).unwrap();
    library.directory(&summary(1, "One"), true).unwrap();
    let item = library.item(1).unwrap();
    assert_eq!(item.dirname.as_deref(), Some("1-One"));
    library.remove_files(&item).unwrap();
    assert!(!fixture.downloads().join("1-One").exists());
}

#[test]
fn a_removal_keeps_the_lists_locked_over_its_write() {
    let fixture = fixture(&[]);
    let library = &fixture.library;
    add(library, 1, "One", 1);
    let (release, released) = std::sync::mpsc::channel::<()>();
    let (held, holding) = std::sync::mpsc::channel();
    let holder = std::thread::spawn({
        let library = Arc::clone(library);
        move || {
            library.write(|_| {
                held.send(()).unwrap();
                let _ = released.recv();
                Ok(())
            })
        }
    });
    holding.recv().unwrap();
    let remover = std::thread::spawn({
        let library = Arc::clone(library);
        move || library.remove(&[1])
    });
    let started = std::time::Instant::now();
    while library.lists.try_lock().is_ok() {
        assert!(started.elapsed() < std::time::Duration::from_secs(10));
        std::thread::yield_now();
    }
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert!(library.lists.try_lock().is_err());
    release.send(()).unwrap();
    holder.join().unwrap().unwrap();
    assert_eq!(remover.join().unwrap().unwrap().len(), 1);
}

#[test]
fn an_import_announces_its_downloads_when_the_settings_cannot_be_read() {
    let fixture = fixture(&[("download_delay_3", Value::Integer(-1))]);
    let directory = fixture.downloads().join("42-Title");
    std::fs::create_dir_all(&directory).unwrap();
    let spider = SpiderInfo {
        gid: 42,
        token: "abcdef1234".to_owned(),
        pages: 1,
        p_token_map: BTreeMap::default(),
        preview_per_page: -1,
    };
    std::fs::write(directory.join(".ehviewer"), spider.to_cbor()).unwrap();
    let mut events = fixture.library.subscribe();
    assert!(matches!(
        fixture.library.import_existing_downloads(),
        Err(Error::Setting(_))
    ));
    assert!(matches!(events.try_recv(), Ok(Event::Changed(item)) if item.gid() == 42));
}

#[test]
fn a_bad_backup_is_reported_before_unreadable_settings() {
    let target = fixture(&[("download_delay_3", Value::Integer(-1))]);
    let scratch = target.temp.path().join("tmp.db");
    let error = target
        .library
        .import_database(&mut &b"not a database"[..], &scratch, &platform())
        .unwrap_err();
    assert!(matches!(error, Error::Io(_)), "{error}");
}

#[test]
fn an_export_writes_its_sink_with_the_database_free() {
    struct Probe<'a>(&'a super::Library, usize);
    impl std::io::Write for Probe<'_> {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            assert!(self.0.database.try_lock().is_ok());
            self.1 += bytes.len();
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let source = fixture(&[]);
    let mut probe = Probe(&source.library, 0);
    let written = source.library.export_database(&mut probe).unwrap();
    assert!(written > 0);
    assert_eq!(u64::try_from(probe.1).unwrap(), written);
}

/// The host's location, under which download 43 leaves the list while its
/// directory is looked up.
struct Vanishing {
    host: HostLocation,
    library: std::sync::OnceLock<std::sync::Weak<super::Library>>,
}

impl Location for Vanishing {
    fn root(&self) -> io::Result<Option<Arc<dyn Directory>>> {
        self.host.root()
    }

    fn directories(&self) -> io::Result<Vec<String>> {
        self.host.directories()
    }

    fn directory(&self, dirname: &str, create: bool) -> io::Result<Option<Arc<dyn Directory>>> {
        if let Some(library) = self.library.get().and_then(std::sync::Weak::upgrade) {
            library.remove(&[43]).unwrap();
        }
        self.host.directory(dirname, create)
    }

    fn remove(&self, dirname: &str) -> io::Result<()> {
        self.host.remove(dirname)
    }
}

#[test]
fn a_download_removed_while_its_cover_is_recovered_does_not_end_the_import() {
    let fixture = fixture(&[]);
    let location = Arc::new(Vanishing {
        host: HostLocation::new(fixture.downloads()),
        library: std::sync::OnceLock::new(),
    });
    let library = super::Library::open(
        crate::testing::writer(&fixture.temp.path().join("eh.db")),
        location.clone(),
        SharedPreferences::deferred(fixture.temp.path().join("settings.preferences_pb")),
        Arc::new(|| 0),
    )
    .unwrap();
    let item = add(&library, 43, "Old title", 1);
    let directory = fixture
        .downloads()
        .join(item.dirname.as_deref().expect("dirname"));
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("00000001.jpg"), b"page").unwrap();
    location.library.set(Arc::downgrade(&library)).unwrap();
    assert_eq!(library.import_existing_downloads().unwrap(), 0);
    assert!(!library.contains(43));
}
