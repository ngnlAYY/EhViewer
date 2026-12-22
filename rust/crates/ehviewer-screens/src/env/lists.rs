//! What the gallery lists need of the host: pages, the stored search
//! options and the tag dictionary.

use ehviewer_domain::contracts::GalleryPage;
use ehviewer_net::gallery::list_url_parser::GalleryListUrlState;

use super::{Failure, Work};

/// The category mask that selects every category.
pub const ALL_CATEGORIES: i32 = 0x3ff;

/// Why a page did not load.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LoadError {
    /// The site answered with no galleries for the query.
    NoHits,
    /// The request failed; the failure's text is the reason.
    Failed(Failure),
}

/// The advanced search options of the search filter.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Advanced {
    /// The bit set of the advanced switches: show expunged galleries, only
    /// galleries with a torrent, and no language, uploader or tag filter.
    pub flags: i32,
    /// The minimum rating, 0 for none.
    pub minimum_rating: i32,
    /// The minimum page count, 0 for none.
    pub page_from: i32,
    /// The maximum page count, 0 for none.
    pub page_to: i32,
}

/// The options a new search starts with.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SearchOptions {
    /// The category mask.
    pub category: i32,
    /// The language filter: an index of the language table, -1 for any.
    pub language: i32,
    /// The advanced options.
    pub advanced: Advanced,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            category: ALL_CATEGORIES,
            language: -1,
            advanced: Advanced::default(),
        }
    }
}

/// How the lists lay out their rows: the stored display settings.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each flag is an independent stored switch of the list"
)]
pub struct ListDisplay {
    /// Whether the list shows thumbnails in a grid instead of galleries with
    /// their details.
    pub grid: bool,
    /// The number of columns of the thumbnail grid.
    pub thumb_columns: i32,
    /// Whether the columns of the list with details are the wide ones.
    pub wide_columns: bool,
    /// The size setting of a thumbnail in the list with details.
    pub thumb_size: i32,
    /// Whether a row shows the gallery's page count.
    pub show_pages: bool,
    /// Whether the page count of a read gallery starts with the page the
    /// reader stopped at.
    pub show_progress: bool,
    /// Whether a row shows the Japanese title where there is one.
    pub japanese_title: bool,
    /// Whether a gallery's tags show the account's votes and underline the
    /// solid ones.
    pub vote_status: bool,
}

impl Default for ListDisplay {
    fn default() -> Self {
        Self {
            grid: false,
            thumb_columns: 3,
            wide_columns: true,
            thumb_size: 40,
            show_pages: true,
            show_progress: false,
            japanese_title: false,
            vote_status: false,
        }
    }
}

/// The gallery lists' side of the host.
///
/// Settings the host cannot read or write behave as their defaults; the lists
/// have nothing to tell the user about them.
pub trait Lists: Send + Sync {
    /// Reads the page `query` describes: builds its URL from the stored site
    /// and session, loads it, applies the stored filters and prepares the
    /// galleries for display.
    fn load(&self, query: GalleryListUrlState) -> Work<Result<GalleryPage, LoadError>>;

    /// Whether the selected gallery site is the restricted one.
    fn ex_hentai(&self) -> bool;

    /// The toplist the toplist screen opens, as its keyword.
    fn recent_toplist(&self) -> String;

    /// Remembers the toplist the toplist screen opens.
    fn set_recent_toplist(&self, keyword: &str);

    /// The stored search options.
    fn search_options(&self) -> SearchOptions;

    /// Stores the search options.
    fn set_search_options(&self, options: SearchOptions);

    /// The translated namespace and tag of a `namespace:tag` keyword, when
    /// translations are shown and the dictionary is loaded; an untranslated
    /// part is returned as it is.
    fn translate_tag(&self, keyword: &str) -> Option<(String, String)>;

    /// A random range selector for a shuffle, in `0..100`.
    fn random_range(&self) -> i32;

    /// A random index for a shuffle, in `0..count`; `0` when `count` is zero.
    fn random_below(&self, count: usize) -> usize;

    /// The stored display settings of the lists.
    fn display(&self) -> ListDisplay;
}
