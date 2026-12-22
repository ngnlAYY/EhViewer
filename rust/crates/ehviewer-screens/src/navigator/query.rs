//! The list modes and the list query without arguments.

use ehviewer_net::gallery::list_url::GalleryListMode;

use super::Query;

/// The mode code of the home list.
pub const HOME: i32 = GalleryListMode::Normal.code();
/// The mode code of the galleries of one uploader.
pub const UPLOADER: i32 = GalleryListMode::Uploader.code();
/// The mode code of the galleries of one tag.
pub const TAG: i32 = GalleryListMode::Tag.code();
/// The mode code of What's hot.
pub const WHATS_HOT: i32 = GalleryListMode::WhatsHot.code();
/// The mode code of the subscriptions.
pub const SUBSCRIPTION: i32 = GalleryListMode::Subscription.code();
/// The mode code of a toplist.
pub const TOPLIST: i32 = GalleryListMode::Toplist.code();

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
