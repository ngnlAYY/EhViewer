//! The comments screen's side of the host over memory.

use std::sync::Mutex;

use ehviewer_domain::contracts::{
    GalleryComment, GalleryCommentVote, GalleryCommentsPage, GalleryDetailPage,
};

use super::details::answer;
use super::{Queue, lock};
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
        lock(&self.posted).push((comment, comment_id));
        answer(&self.posts)
    }

    fn vote(
        &self,
        _page: GalleryDetailPage,
        comment_id: i64,
        up: bool,
    ) -> Work<Result<GalleryCommentVote, Failure>> {
        lock(&self.voted).push((comment_id, up));
        answer(&self.votes)
    }

    fn filter_commenter(&self, commenter: &str) -> Result<(), Failure> {
        lock(&self.filters).push(commenter.to_owned());
        lock(&self.filter_failure).clone().map_or(Ok(()), Err)
    }
}
