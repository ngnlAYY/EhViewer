//! What the favorites screen needs of the host: the stored category, names
//! and counts, the two lists and the batch actions on a selection.

use ehviewer_domain::catalog_state::Navigation;
use ehviewer_domain::contracts::{GalleryFavoritesPage, GalleryItemSummary};
use ehviewer_domain::favorite_batch::Plan;

use super::{Failure, Work};

/// How many local favorites a page of the local list holds.
pub const LOCAL_PAGE_SIZE: usize = 20;

/// The cloud page a list asks for.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CloudQuery {
    /// The category: `-1` for every cloud favorite or a slot `0..=9`.
    pub category: i32,
    /// The search text.
    pub keyword: Option<String>,
    /// The cursors of the page.
    pub navigation: Navigation,
}

/// A page of the local favorites.
#[derive(Clone, Debug, PartialEq)]
pub struct LocalPage {
    /// The galleries of the page, newest favorite first.
    pub galleries: Vec<GalleryItemSummary>,
    /// The offset of the page after this one, when there is one.
    pub next: Option<usize>,
}

/// The favorites screen's side of the host.
pub trait Favorites: Send + Sync {
    /// Whether the user is signed in; only then the cloud favorites show.
    fn signed_in(&self) -> bool;

    /// The category the screen opens with: `-2` for the local favorites,
    /// `-1` for every cloud favorite or a slot `0..=9`.
    fn recent_category(&self) -> i32;

    /// Remembers the category the screen opens with.
    fn set_recent_category(&self, category: i32);

    /// The names of the ten cloud categories, as the site last gave them.
    fn names(&self) -> Vec<String>;

    /// The number of galleries of each of the ten cloud categories.
    fn counts(&self) -> Vec<i32>;

    /// The number of galleries of every cloud category together.
    fn cloud_count(&self) -> i32;

    /// The number of local favorites.
    fn local_count(&self) -> usize;

    /// The page of at most `limit` local favorites that starts at `offset`,
    /// narrowed to the galleries `keyword` matches when there is one.
    fn local(
        &self,
        keyword: Option<String>,
        offset: usize,
        limit: usize,
    ) -> Work<Result<LocalPage, Failure>>;

    /// One local favorite chosen at random, when there is one.
    fn random_local(&self) -> Option<GalleryItemSummary>;

    /// Reads a page of the cloud favorites.
    fn cloud(&self, query: CloudQuery) -> Work<Result<GalleryFavoritesPage, Failure>>;

    /// Stores the category names and counts a cloud page showed.
    fn remember(&self, page: &GalleryFavoritesPage);

    /// Runs the batch `plan` on the selected `galleries` of the list of
    /// category `source`; `destination` is where they go, absent for a
    /// deletion.
    fn run_batch(
        &self,
        plan: Plan,
        galleries: Vec<GalleryItemSummary>,
        source: i32,
        destination: Option<i32>,
    ) -> Work<Result<(), Failure>>;
}
