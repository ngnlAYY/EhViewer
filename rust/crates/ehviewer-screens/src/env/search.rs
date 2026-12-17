//! What the search screens need of the host: recorded searches, tag
//! suggestions, the quick searches and the fingerprint of a picked image.

use ehviewer_domain::library::QuickSearchSnapshot;
use ehviewer_domain::screen::search_bar::LoadedTag;

use super::{Failure, Work};

/// A saved quick search.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuickSearch {
    /// The store's id.
    pub id: i64,
    /// The name, which may end in `@progress`.
    pub name: String,
    /// The place in the list of quick searches.
    pub position: i32,
    /// The query it opens.
    pub query: QuickSearchSnapshot,
}

/// The search screens' side of the host.
///
/// Stores the host cannot read behave as empty ones and a write it cannot
/// make is lost; the screens have nothing to tell the user about them.
pub trait Searches: Send + Sync {
    /// Up to `limit` recorded searches that start with `prefix`, newest
    /// first; the most recent ones while `prefix` is blank.
    fn history(&self, prefix: String, limit: u32) -> Work<Vec<String>>;

    /// Records `query` as the newest search.
    fn record(&self, query: String) -> Work<()>;

    /// Deletes the recorded search `query`.
    fn delete(&self, query: String) -> Work<()>;

    /// The tags the dictionary suggests for `term`, translated when
    /// translations are shown; none while no dictionary is loaded.
    fn tags(&self, term: &str) -> Vec<LoadedTag>;

    /// The saved quick searches in their order.
    fn quick_searches(&self) -> Work<Vec<QuickSearch>>;

    /// Saves `query` as a quick search named `input` (with `@next` appended
    /// when `save_progress` is set) after the saved ones; `None` when the
    /// store refuses it.
    fn add_quick_search(
        &self,
        query: QuickSearchSnapshot,
        input: String,
        save_progress: bool,
        next: i64,
    ) -> Work<Option<QuickSearch>>;

    /// Deletes a quick search; the ones after it move up by one place.
    fn remove_quick_search(&self, search: QuickSearch) -> Work<()>;

    /// Stores the order and fields of quick searches as they are given.
    fn save_quick_search_order(&self, searches: Vec<QuickSearch>) -> Work<()>;

    /// Whether the name dialog starts with its save-progress box checked.
    fn save_progress(&self) -> bool;

    /// Remembers the name dialog's save-progress choice.
    fn set_save_progress(&self, save: bool);

    /// The fingerprint of the image at `image` that the site searches by.
    fn image_hash(&self, image: String) -> Work<Result<String, Failure>>;
}
