//! What the history screen needs of the host: the paged history, its two
//! deletions and the settings the screen reads.

use ehviewer_domain::contracts::GalleryItemSummary;

use super::{Failure, Work};

/// The settings the history screen reads, as they are stored now.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Options {
    /// Whether a row shows the number of pages.
    pub show_pages: bool,
    /// Whether a row shows how far the gallery was read.
    pub show_progress: bool,
    /// Whether rows animate when the list changes.
    pub animate_items: bool,
}

/// One page of the history, newest visit first.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    /// The galleries of the page.
    pub galleries: Vec<GalleryItemSummary>,
    /// How many galleries the history, or its matches, holds.
    pub total: i32,
    /// The key of the page after this one; `None` on the last page.
    pub next: Option<i32>,
}

/// The history screen's side of the host.
pub trait Histories: Send + Sync {
    /// The settings of the screen.
    fn options(&self) -> Options;

    /// How many visits have been stored since the application started: a list
    /// read before the number moved misses the newest visits.
    fn generation(&self) -> u64;

    /// The first `size` galleries of the history, or of the galleries whose
    /// title matches `keyword`.
    fn first(&self, keyword: Option<String>, size: i32) -> Work<Result<Page, Failure>>;

    /// The `size` galleries after the page whose `next` is `key`; `total`
    /// is the count the first page gave.
    fn after(
        &self,
        keyword: Option<String>,
        key: i32,
        size: i32,
        total: i32,
    ) -> Work<Result<Page, Failure>>;

    /// Removes the gallery from the history.
    fn delete(&self, gallery_id: i64) -> Work<Result<(), Failure>>;

    /// Removes every gallery from the history.
    fn clear(&self) -> Work<Result<(), Failure>>;
}
