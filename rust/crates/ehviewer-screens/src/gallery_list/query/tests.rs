use ehviewer_domain::catalog_state::Action;
use ehviewer_domain::screen::gallery_list::Keyword;

use super::{
    HOME, SUBSCRIPTION, TOPLIST, WHATS_HOT, blank, navigate, page, search, shape, toplist,
};
use crate::env::{Advanced, SearchOptions};

#[test]
fn a_blank_query_has_no_filters_and_no_cursors() {
    let query = blank(WHATS_HOT);
    assert_eq!((query.mode, query.category, query.language), (3, -1, -1));
    assert_eq!(
        (
            query.advanced_search,
            query.minimum_rating,
            query.page_from,
            query.page_to
        ),
        (-1, -1, -1, -1)
    );
    assert_eq!(
        (query.previous, query.next, query.seek, query.range),
        (None, None, None, 0)
    );
    assert_eq!(toplist("13").keyword.as_deref(), Some("13"));
    assert_eq!(toplist("13").mode, TOPLIST);
}

#[test]
fn a_search_carries_the_stored_options() {
    let options = SearchOptions {
        category: 5,
        language: 2,
        advanced: Advanced {
            flags: 3,
            minimum_rating: 4,
            page_from: 10,
            page_to: 90,
        },
    };
    let query = search("cats", false, &options);
    assert_eq!((query.mode, query.keyword.as_deref()), (HOME, Some("cats")));
    assert_eq!((query.category, query.language), (5, 2));
    assert_eq!(
        (
            query.advanced_search,
            query.minimum_rating,
            query.page_from,
            query.page_to
        ),
        (3, 4, 10, 90)
    );
    assert_eq!(search("", true, &options).mode, SUBSCRIPTION);
}

#[test]
fn a_keyword_is_empty_or_text_and_a_page_counts_from_one() {
    assert_eq!(shape(None), None);
    assert_eq!(shape(Some("")), Some(Keyword::Empty));
    assert_eq!(shape(Some("a")), Some(Keyword::Text("a".to_owned())));

    let mut query = toplist("11");
    assert_eq!(page(&query), 1);
    navigate(&mut query, &Action::Page(4));
    assert_eq!((query.seek.as_deref(), page(&query)), (Some("3"), 4));
    navigate(&mut query, &Action::Range(7));
    assert_eq!((query.seek, query.range), (None, 7));
    query.seek = Some("junk".to_owned());
    assert_eq!(page(&query), 1);
}
