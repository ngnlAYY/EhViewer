use ehviewer_domain::download::DownloadState;
use ehviewer_preferences::preferences::Value;
use ehviewer_spider::Downloads;
use ehviewer_storage::downloads;
use ehviewer_storage::lists::{self, DownloadLabel};

use crate::error::Error;
use crate::event::Event;
use crate::filter_mode::FilterMode;
use crate::item::{Item, state_code};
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
    assert_eq!(library.state(7), DownloadState::None);
    assert_eq!(library.state(8), DownloadState::Invalid);
    assert!(library.reset_all_reading_progress().is_ok());
    assert_eq!(library.settings().unwrap().threads, 3);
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
    assert!(library.contains_label(Some("b")));
    assert!(!library.contains_label(Some("c")));
    assert!(!library.contains_label(None));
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
    assert!(
        matches!(events.try_recv(), Ok(Event::Changed(item)) if item.gid() == 1 && item.artists == ["p", "q"])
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
