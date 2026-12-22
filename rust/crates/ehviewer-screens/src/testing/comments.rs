//! The comments screen's side of the host over memory.

use std::sync::{Arc, Mutex};

use ehviewer_domain::contracts::{
    GalleryComment, GalleryCommentVote, GalleryCommentsPage, GalleryDetailPage,
};
use ehviewer_locks::Locked;

use super::Queue;
use super::details::answer;
use crate::env::{Comments, Failure, Work};

/// A comment by `user` with the capabilities of a signed-in reader.
pub(crate) fn comment(id: i64, user: &str) -> GalleryComment {
    GalleryComment {
        id,
        score: 0,
        editable: false,
        can_vote_up: true,
        voted_up: false,
        can_vote_down: true,
        voted_down: false,
        uploader: false,
        vote_state: None,
        posted_at: 1_000,
        user: Some(user.to_owned()),
        body_html: format!("comment <b>{id}</b>"),
        last_edited_at: 0,
    }
}

/// The comments of the host: the answers a test releases one by one and the
/// calls it records.
#[derive(Default)]
pub(crate) struct ScriptedComments {
    pub loads: Queue<Result<GalleryCommentsPage, Failure>>,
    pub posts: Queue<Result<GalleryCommentsPage, Failure>>,
    pub votes: Queue<Result<GalleryCommentVote, Failure>>,
    pub posted: Mutex<Vec<(String, Option<i64>)>>,
    pub voted: Mutex<Vec<(i64, bool)>>,
    pub filters: Mutex<Vec<String>>,
    pub filter_failure: Mutex<Option<Failure>>,
}

impl Comments for ScriptedComments {
    fn load_all(
        &self,
        _gallery_id: i64,
        _token: String,
    ) -> Work<Result<GalleryCommentsPage, Failure>> {
        answer(&self.loads)
    }

    fn post(
        &self,
        _gallery_id: i64,
        _token: String,
        comment: String,
        comment_id: Option<i64>,
    ) -> Work<Result<GalleryCommentsPage, Failure>> {
        self.posted.locked().push((comment, comment_id));
        answer(&self.posts)
    }

    fn vote(
        &self,
        _page: Arc<GalleryDetailPage>,
        comment_id: i64,
        up: bool,
    ) -> Work<Result<GalleryCommentVote, Failure>> {
        self.voted.locked().push((comment_id, up));
        answer(&self.votes)
    }

    fn filter_commenter(&self, commenter: &str) -> Result<(), Failure> {
        self.filters.locked().push(commenter.to_owned());
        self.filter_failure.locked().clone().map_or(Ok(()), Err)
    }
}
