//! The list's query and how the list's steps change it.

use ehviewer_domain::catalog_state::{Action, Navigation, display_page};
use ehviewer_domain::screen::gallery_list::Keyword;

use crate::env::SearchOptions;
use crate::navigator::Query;

/// The mode code of the home list.
pub const HOME: i32 = 0;
/// The mode code of What's hot.
pub const WHATS_HOT: i32 = 3;
/// The mode code of the subscriptions.
pub const SUBSCRIPTION: i32 = 5;
/// The mode code of a toplist.
pub const TOPLIST: i32 = 6;

/// The query of a list in `mode` without keyword, category or paging.
#[must_use]
pub const fn blank(mode: i32) -> Query {
    Query {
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

/// The query of the toplist `keyword`.
#[must_use]
pub fn toplist(keyword: &str) -> Query {
    Query {
        keyword: Some(keyword.to_owned()),
        ..blank(TOPLIST)
    }
}

/// The query of a search for `text`, in the subscriptions or on the home
/// list, with `options`.
#[must_use]
pub fn search(text: &str, subscription: bool, options: &SearchOptions) -> Query {
    Query {
        keyword: Some(text.to_owned()),
        category: options.category,
        language: options.language,
        advanced_search: options.advanced.flags,
        minimum_rating: options.advanced.minimum_rating,
        page_from: options.advanced.page_from,
        page_to: options.advanced.page_to,
        ..blank(if subscription { SUBSCRIPTION } else { HOME })
    }
}

/// How a keyword shows to the title and the search field.
#[must_use]
pub fn shape(keyword: Option<&str>) -> Option<Keyword> {
    keyword.map(|text| {
        if text.is_empty() {
            Keyword::Empty
        } else {
            Keyword::Text(text.to_owned())
        }
    })
}

/// Applies `action` to the cursors of `query`.
pub fn navigate(query: &mut Query, action: &Action) {
    let navigation = Navigation {
        previous: query.previous.take(),
        next: query.next.take(),
        seek: query.seek.take(),
        range: query.range,
    }
    .apply(action);
    query.previous = navigation.previous;
    query.next = navigation.next;
    query.seek = navigation.seek;
    query.range = navigation.range;
}

/// The page a toplist query is on, counted from one.
#[must_use]
pub fn page(query: &Query) -> i32 {
    display_page(
        query
            .seek
            .as_deref()
            .and_then(|seek| seek.parse().ok())
            .unwrap_or(0),
    )
}

#[cfg(test)]
mod tests;
