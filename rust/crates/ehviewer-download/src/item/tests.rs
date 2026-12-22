use ehviewer_domain::download::DownloadState;
use ehviewer_domain::download::progress::DownloadProgressSnapshot;
use ehviewer_storage::downloads::{Download, DownloadInfo};
use ehviewer_storage::library::Gallery;

use super::{Item, state_code, state_from_code};
use crate::testing::summary;

fn item() -> Item {
    Item::new(
        &summary(5, "Title"),
        "5-Title".to_owned(),
        Some("x".to_owned()),
        99,
    )
}

#[test]
fn state_codes_round_trip_and_unknown_codes_are_invalid() {
    for state in [
        DownloadState::Invalid,
        DownloadState::None,
        DownloadState::Waiting,
        DownloadState::Downloading,
        DownloadState::Finished,
        DownloadState::Failed,
    ] {
        assert_eq!(state_from_code(state_code(state)), state);
    }
    assert_eq!(state_from_code(77), DownloadState::Invalid);
}

#[test]
fn a_new_item_is_idle_with_unknown_progress() {
    let item = item();
    assert_eq!(item.gid(), 5);
    assert_eq!(item.state, DownloadState::None);
    assert_eq!((item.speed, item.remaining, item.total), (-1, -1, -1));
    assert_eq!((item.time, item.label.as_deref()), (99, Some("x")));
    assert_eq!(item.dirname.as_deref(), Some("5-Title"));
}

#[test]
fn an_item_round_trips_through_its_row() {
    let mut item = item();
    item.state = DownloadState::Finished;
    item.legacy = 4;
    item.artists = vec!["a".to_owned()];
    let again = Item::from_row(item.to_row());
    assert_eq!(again.gallery, item.gallery);
    assert_eq!(
        (
            again.state,
            again.legacy,
            again.time,
            again.label.as_deref()
        ),
        (DownloadState::Finished, 4, 99, Some("x"))
    );
    assert_eq!(again.artists, ["a"]);
    let odd = Item::from_row(DownloadInfo {
        download: Download {
            state: 12,
            ..item.to_row().download
        },
        ..item.to_row()
    });
    assert_eq!(odd.state, DownloadState::Invalid);
}

#[test]
fn counters_and_the_directory_leave_the_place_in_the_list_and_other_facts_move_it() {
    let item = item();
    let mut counted = item.clone();
    counted.dirname = None;
    counted.speed = 7;
    counted.remaining = 8;
    counted.finished = 1;
    counted.downloaded = 2;
    counted.total = 3;
    counted.legacy = 4;
    assert!(item.listed_like(&counted));
    let moved: [fn(&mut Item); 5] = [
        |item| item.state = DownloadState::Finished,
        |item| item.time = 1,
        |item| item.label = None,
        |item| item.artists = vec!["a".to_owned()],
        |item| item.gallery.pages = 77,
    ];
    for change in moved {
        let mut other = item.clone();
        change(&mut other);
        assert!(!item.listed_like(&other));
    }
}

#[test]
fn the_title_follows_the_preferred_language() {
    let mut item = item();
    assert_eq!(item.title(true), "Title");
    item.gallery.title_jpn = Some("日本".to_owned());
    assert_eq!(item.title(true), "日本");
    assert_eq!(item.title(false), "Title");
    item.gallery.title_jpn = Some(String::new());
    assert_eq!(item.title(true), "Title");
    item.gallery.title = None;
    assert_eq!(item.title(false), "");
}

#[test]
fn the_summary_carries_what_the_row_stores() {
    let item = item();
    let summary = item.summary();
    assert_eq!(summary.gallery_id, 5);
    assert_eq!(summary.title, "Title");
    assert_eq!(summary.tags, ["female:glasses"]);
    assert_eq!(summary.page_count, 3);
    assert_eq!(Gallery::from(&summary), item.gallery);
    let mut bare = item.clone();
    bare.gallery.title = None;
    bare.gallery.simple_tags = None;
    assert!(bare.summary().title.is_empty() && bare.summary().tags.is_empty());
}

#[test]
fn progress_snapshots_move_between_the_item_and_the_planner() {
    let mut item = item();
    let snapshot = DownloadProgressSnapshot {
        state: DownloadState::Downloading,
        speed_bytes_per_second: 10,
        remaining_milliseconds: 20,
        finished: 1,
        downloaded: 2,
        total: 3,
        page_counter: 4,
    };
    item.apply(&snapshot);
    assert_eq!(item.progress(), snapshot);
    assert_eq!(item.legacy, 4);
    let entry = item.catalog_entry();
    assert_eq!((entry.gallery_id, entry.state, entry.pages), (5, 2, 3));
}
