//! What the comments screen needs of the host: loading every comment, posting
//! and editing one, voting on one and filtering a commenter.

use std::sync::Arc;

use ehviewer_domain::contracts::{GalleryCommentVote, GalleryCommentsPage, GalleryDetailPage};

use super::{Failure, Work};

/// The comments screen's side of the host.
pub trait Comments: Send + Sync {
    /// Reads every comment of the gallery, filtered as the filters and the
    /// score threshold say.
    fn load_all(
        &self,
        gallery_id: i64,
        token: String,
    ) -> Work<Result<GalleryCommentsPage, Failure>>;

    /// Posts `comment` (as `BBCode`) on the gallery, or edits the comment
    /// `comment_id`, and returns the comments the site shows afterwards.
    fn post(
        &self,
        gallery_id: i64,
        token: String,
        comment: String,
        comment_id: Option<i64>,
    ) -> Work<Result<GalleryCommentsPage, Failure>>;

    /// Votes on the comment `comment_id` of the page's gallery: up when `up` is
    /// set, else down. A vote the user already cast is withdrawn.
    fn vote(
        &self,
        page: Arc<GalleryDetailPage>,
        comment_id: i64,
        up: bool,
    ) -> Work<Result<GalleryCommentVote, Failure>>;

    /// Stores a filter that hides the commenter's comments.
    ///
    /// # Errors
    /// [`Failure`] when the filter cannot be stored.
    fn filter_commenter(&self, commenter: &str) -> Result<(), Failure>;
}
