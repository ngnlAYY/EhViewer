//! What the filter screen needs of the host: the stored filters and their
//! three changes.

use ehviewer_domain::screen::filter::{Mode, StoredFilter};

use super::{Failure, Work};

/// The filter screen's side of the host.
pub trait Filters: Send + Sync {
    /// The stored filters, in the store's order.
    fn load(&self) -> Work<Result<Vec<StoredFilter>, Failure>>;

    /// Stores a filter that matches `text` in `mode`, enabled. Answers its
    /// id, or `None` when the store already holds that text for that mode.
    fn add(&self, mode: Mode, text: String) -> Work<Result<Option<i64>, Failure>>;

    /// Flips the filter `id` and stores it. Answers whether it applies now.
    fn toggle(&self, id: i64) -> Work<Result<bool, Failure>>;

    /// Deletes the filter `id`.
    fn delete(&self, id: i64) -> Work<Result<(), Failure>>;
}
