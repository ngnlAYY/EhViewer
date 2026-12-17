//! What the comments screen shows.

use ehviewer_domain::contracts::GalleryComment;
use ehviewer_domain::gallery_actions::{CommentAction, VoteFeedback};
use ehviewer_domain::text_spans::TextSpan;

use crate::env::Failure;

/// The room the list leaves below the last comment.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Padding {
    /// The open composer's height.
    Composer,
    /// The composer's smallest height.
    Minimum,
    /// None: the more button closes the list.
    None,
}

/// One voter of a comment and the vote.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Voter {
    /// The voter's name.
    pub name: String,
    /// The vote's text; empty when the site gave none.
    pub vote: String,
}

/// A dialog the screen shows; the answers are the model's inputs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Dialog {
    /// The actions on the tapped comment, in the order to list them.
    Actions(Vec<CommentAction>),
    /// Blocking the commenter is confirmed.
    ConfirmBlock {
        /// The commenter.
        commenter: String,
    },
    /// Who voted on the comment, and how.
    VoteStatus(Vec<Voter>),
}

/// A message the screen shows and forgets.
#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    /// The comment was posted.
    Posted,
    /// The comment was edited.
    Edited,
    /// The comment could not be posted.
    PostFailed(Failure),
    /// The comment could not be edited.
    EditFailed(Failure),
    /// The commenter filter was added.
    FilterAdded,
    /// The vote, or the reload after it, failed.
    VoteFailed,
    /// What the vote did.
    Voted(VoteFeedback),
}

/// What the screen shows.
#[allow(
    clippy::struct_excessive_bools,
    reason = "each flag is one independent fact the screen shows"
)]
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    /// The comments, in order.
    pub comments: Vec<GalleryComment>,
    /// Whether older comments can load: the more button shows.
    pub has_more: bool,
    /// Whether the reply button shows.
    pub offer_reply: bool,
    /// The room below the comments.
    pub padding: Padding,
    /// Whether the composer is open.
    pub commenting: bool,
    /// The draft's text.
    pub draft: String,
    /// The draft's styles, one style per span, in byte offsets.
    pub draft_spans: Vec<TextSpan>,
    /// Whether the draft edits a comment.
    pub editing: bool,
    /// Whether the more button's progress indicator shows.
    pub loading_more: bool,
    /// Whether the pull's refresh indicator shows.
    pub refreshing: bool,
    /// The dialog.
    pub dialog: Option<Dialog>,
    /// The message being shown.
    pub notice: Option<Notice>,
}
