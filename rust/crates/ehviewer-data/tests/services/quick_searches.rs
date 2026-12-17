//! The saved quick searches.

use ehviewer_data::Error;
use ehviewer_data::quick_searches::Added;
use ehviewer_domain::library::QuickSearchSnapshot;
use ehviewer_domain::quick_search::NameError;
use ehviewer_storage::lists::QuickSearch;

use crate::support::Harness;

fn query(keyword: &str) -> QuickSearchSnapshot {
    QuickSearchSnapshot {
        mode: 0,
        category: 767,
        keyword: Some(keyword.to_owned()),
        advanced_search: 3,
        minimum_rating: 4,
        page_from: 5,
        page_to: 6,
    }
}

fn stored(added: Added) -> QuickSearch {
    match added {
        Added::Stored(search) => search,
        Added::Refused(error) => panic!("refused: {error:?}"),
    }
}

#[tokio::test]
async fn a_quick_search_is_stored_after_the_saved_ones_with_its_query() {
    let harness = Harness::start().await;
    let first = stored(
        harness
            .data
            .add_quick_search(&query("cats"), "  first ", false, 0)
            .unwrap(),
    );
    let second = stored(
        harness
            .data
            .add_quick_search(&query("dogs"), "second", false, 0)
            .unwrap(),
    );
    assert_eq!((first.name.as_str(), first.position), ("first", 0));
    assert_eq!(second.position, 1);
    assert!(first.id.is_some() && second.id.is_some());
    let saved = harness.data.quick_searches().unwrap();
    assert_eq!(saved, vec![first, second]);
    let search = &saved[1];
    assert_eq!(
        (search.mode, search.category, search.keyword.as_deref()),
        (0, 767, Some("dogs"))
    );
    assert_eq!(
        (
            search.advance_search,
            search.min_rating,
            search.page_from,
            search.page_to
        ),
        (3, 4, 5, 6)
    );
}

#[tokio::test]
async fn a_name_may_carry_the_progress_of_the_search() {
    let harness = Harness::start().await;
    let search = stored(
        harness
            .data
            .add_quick_search(&query("cats"), "cats", true, 1001)
            .unwrap(),
    );
    assert_eq!(search.name, "cats@1001");
}

#[tokio::test]
async fn an_empty_or_taken_name_is_refused_and_nothing_is_stored() {
    let harness = Harness::start().await;
    harness
        .data
        .add_quick_search(&query("a"), "name", false, 0)
        .unwrap();
    assert_eq!(
        harness
            .data
            .add_quick_search(&query("b"), " \t", false, 0)
            .unwrap(),
        Added::Refused(NameError::Empty)
    );
    assert_eq!(
        harness
            .data
            .add_quick_search(&query("b"), "name", false, 0)
            .unwrap(),
        Added::Refused(NameError::Duplicate)
    );
    assert_eq!(harness.data.quick_searches().unwrap().len(), 1);
}

#[tokio::test]
async fn the_check_finds_a_saved_search_that_resumes_after_the_same_gallery() {
    let harness = Harness::start().await;
    harness
        .data
        .add_quick_search(&query("cats"), "other", false, 0)
        .unwrap();
    harness
        .data
        .add_quick_search(&query("cats"), "cats", true, 101)
        .unwrap();
    let check = harness
        .data
        .check_quick_search(&query("cats"), 100)
        .unwrap();
    assert_eq!((check.next, check.duplicate), (101, Some(1)));
    let check = harness.data.check_quick_search(&query("cats"), 5).unwrap();
    assert_eq!((check.next, check.duplicate), (6, None));
    let check = harness
        .data
        .check_quick_search(&query("dogs"), 100)
        .unwrap();
    assert_eq!(check.duplicate, None);
}

#[tokio::test]
async fn a_query_that_cannot_be_saved_is_invalid_input() {
    let harness = Harness::start().await;
    let mut image_search = query("cats");
    image_search.mode = 4;
    assert!(matches!(
        harness.data.check_quick_search(&image_search, 1),
        Err(Error::InvalidInput)
    ));
}

#[tokio::test]
async fn removing_a_quick_search_closes_the_gap_in_the_positions() {
    let harness = Harness::start().await;
    let first = stored(
        harness
            .data
            .add_quick_search(&query("a"), "a", false, 0)
            .unwrap(),
    );
    let second = stored(
        harness
            .data
            .add_quick_search(&query("b"), "b", false, 0)
            .unwrap(),
    );
    harness
        .data
        .add_quick_search(&query("c"), "c", false, 0)
        .unwrap();
    harness.data.remove_quick_search(&second).unwrap();
    let saved = harness.data.quick_searches().unwrap();
    let positions: Vec<(String, i32)> =
        saved.iter().map(|s| (s.name.clone(), s.position)).collect();
    assert_eq!(positions, vec![("a".to_owned(), 0), ("c".to_owned(), 1)]);
    assert_eq!(saved[0].id, first.id);
}

#[tokio::test]
async fn a_new_order_is_stored() {
    let harness = Harness::start().await;
    let mut first = stored(
        harness
            .data
            .add_quick_search(&query("a"), "a", false, 0)
            .unwrap(),
    );
    let mut second = stored(
        harness
            .data
            .add_quick_search(&query("b"), "b", false, 0)
            .unwrap(),
    );
    first.position = 1;
    second.position = 0;
    harness
        .data
        .save_quick_search_order(&[first, second])
        .unwrap();
    let names: Vec<String> = harness
        .data
        .quick_searches()
        .unwrap()
        .into_iter()
        .map(|search| search.name)
        .collect();
    assert_eq!(names, vec!["b", "a"]);
}
