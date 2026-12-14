//! The gallery comments: the original `GalleryCommentsScreen.kt`.
//!
//! The reply button shows while the user is signed in and no comment is
//! being written. Below the comments the list leaves room for the composer
//! while it is open; otherwise, once every comment shows, it leaves the
//! composer's smallest height free, and while older comments can load the
//! more button closes the list.
//!
//! The reply button opens the composer; when the draft was an edit it is
//! emptied first, so a reply never edits. Going back closes the composer.
//! Sending closes it, clears the focus and posts the draft. A post that
//! went through empties the draft, shows the comments the site sent back
//! and says the comment was posted, or edited; one that failed keeps the
//! draft and says so, with the reason.
//!
//! Tapping a comment offers its actions (`ehviewer_domain::gallery_actions` lists
//! them) and runs the one picked: copy the text; block the commenter (only
//! a comment with an author) once confirmed, which stores the filter, hides
//! their comments and says so; edit, which loads the comment into the draft
//! and opens the composer; vote, which casts the vote, then reloads every
//! comment, then says what the vote did, and says the vote failed when
//! either step failed; show the vote details.
//!
//! The more button and a pull reload every comment while their indicator
//! shows; a failed load changes nothing. An author's name lists their
//! uploads. A tapped link that anchors a comment scrolls to it, or does
//! nothing when that comment is not listed; any other link opens the reader
//! when it is one of this gallery's pages, else the app's screen for it,
//! else the browser.
//!
//! Nothing is kept between steps: each request carries the facts its step
//! reads. The comments, the draft and the gallery stay on Android.

use serde::{Deserialize, Serialize};

use crate::contracts::{ApiEnvelope, RustError};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "galleryCommentsScreen";
/// The largest request accepted, in CBOR bytes: a request is a few flags.
pub const MAX_REQUEST_BYTES: usize = 1024;
const INVALID_REQUEST: &str = "Invalid gallery comments request";

/// What happened on the comments, or to an effect Android ran.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CommentsAction {
    /// The screen shows: whether the user is `signedIn`, a comment is being
    /// written (`commenting`) and older comments can load (`hasMore`).
    ScreenShown,
    /// The reply button; `editing` says whether the draft is an edit.
    ReplyTapped,
    /// Back was pressed while the composer was open.
    ComposerDismissed,
    /// The send button.
    SendTapped,
    /// The post ran: whether the draft was an edit (`editing`) and whether
    /// the post `failed`.
    CommentPosted,
    /// A comment was tapped.
    CommentTapped,
    /// Copy was picked.
    CopyPicked,
    /// Block was picked; `named` says whether the comment has an author.
    BlockPicked,
    /// Edit was picked.
    EditPicked,
    /// A vote, or withdrawing one, was picked.
    VotePicked,
    /// The vote ran; `failed` says whether it did.
    VoteCast,
    /// The comments reloaded after a vote; `failed` says whether they did.
    VoteReloaded,
    /// The vote details were picked.
    VoteStatusPicked,
    /// The more button.
    MoreTapped,
    /// The list was pulled down.
    Pulled,
    /// An author's name was tapped.
    AuthorTapped,
    /// A link was tapped: whether it anchors a comment (`anchor`) and, if
    /// so, whether that comment is listed (`found`).
    LinkTapped,
    /// The link is not one of this gallery's pages.
    ReaderDeclined,
    /// No screen of the app opens the link.
    AppDeclined,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Each flag is a fact only some actions carry."
)]
pub struct CommentsRequest {
    /// Protocol version.
    pub version: u8,
    /// What happened.
    pub action: CommentsAction,
    /// `screenShown`: whether the user is signed in.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub signed_in: bool,
    /// `screenShown`: whether a comment is being written.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub commenting: bool,
    /// `screenShown`: whether older comments can load.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_more: bool,
    /// `replyTapped`, `commentPosted`: whether the draft is an edit.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub editing: bool,
    /// `commentPosted`, `voteCast`, `voteReloaded`: whether the step
    /// failed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub failed: bool,
    /// `blockPicked`: whether the comment has an author.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub named: bool,
    /// `linkTapped`: whether the link anchors a comment.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub anchor: bool,
    /// `linkTapped` with `anchor`: whether the anchored comment is listed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub found: bool,
}

/// What Android runs, in order.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CommentsEffect {
    /// Show the reply button.
    OfferReply,
    /// Leave room below the comments for the open composer.
    PadForComposer,
    /// Leave the composer's smallest height free below the comments.
    PadMinimum,
    /// Empty the draft; it edits no comment any more.
    ClearDraft,
    /// Open the composer.
    OpenComposer,
    /// Close the composer.
    CloseComposer,
    /// Clear the focus.
    ClearFocus,
    /// Post the draft, as an edit when it is one; report `commentPosted`.
    PostComment,
    /// Show the comments the post got back.
    ShowComments,
    /// Say the comment was posted.
    SayPosted,
    /// Say the comment was edited.
    SayEdited,
    /// Say the comment could not be posted, and why.
    SayPostFailed,
    /// Say the comment could not be edited, and why.
    SayEditFailed,
    /// Offer the comment's actions; report the one picked.
    PickAction,
    /// Copy the comment's text.
    CopyText,
    /// Ask to block the commenter; go on once confirmed.
    ConfirmBlock,
    /// Store a filter for the commenter.
    RememberFilter,
    /// Hide the commenter's comments.
    HideCommenter,
    /// Say the filter was added.
    SayFilterAdded,
    /// Load the comment into the draft, which then edits it.
    LoadDraft,
    /// Cast the picked vote; report `voteCast`.
    CastVote,
    /// Reload every comment and show them; report `voteReloaded`.
    ReloadAfterVote,
    /// Say what the vote did.
    SayVoted,
    /// Say the vote failed.
    SayVoteFailed,
    /// Show who voted on the comment, and how.
    ShowVoteStatus,
    /// Show the more button's progress indicator.
    ShowLoadingMore,
    /// Reload every comment and show them; a failed load changes nothing.
    ReloadAll,
    /// Hide the more button's progress indicator.
    HideLoadingMore,
    /// Show the pull's refresh indicator.
    ShowRefreshing,
    /// Hide the pull's refresh indicator.
    HideRefreshing,
    /// List the author's uploads.
    ListUploads,
    /// Scroll to the anchored comment.
    ScrollToComment,
    /// Open the reader at the link's page when it is one of this gallery's;
    /// otherwise report `readerDeclined`.
    OpenInReader,
    /// Open the app's screen for the link; report `appDeclined` when none
    /// does.
    OpenInApp,
    /// Open the link in the browser.
    OpenInBrowser,
}

/// A V1 answer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommentsPlan {
    /// What Android runs, in order.
    pub effects: Vec<CommentsEffect>,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &CommentsRequest) -> ApiEnvelope<CommentsPlan> {
    match plan(request) {
        Some(plan) => ApiEnvelope::ok(API_VERSION, MODULE, plan),
        None => ApiEnvelope::err(
            API_VERSION,
            MODULE,
            RustError::Error(INVALID_REQUEST.to_owned()),
        ),
    }
}

/// Whether `request` carries only the facts its action reads.
fn carries_only_its_facts(request: &CommentsRequest) -> bool {
    use CommentsAction::{
        BlockPicked, CommentPosted, LinkTapped, ReplyTapped, ScreenShown, VoteCast, VoteReloaded,
    };
    let action = request.action;
    (action == ScreenShown || !(request.signed_in || request.commenting || request.has_more))
        && (matches!(action, ReplyTapped | CommentPosted) || !request.editing)
        && (matches!(action, CommentPosted | VoteCast | VoteReloaded) || !request.failed)
        && (action == BlockPicked || !request.named)
        && (action == LinkTapped || !request.anchor)
        && (request.anchor || !request.found)
}

fn plan(request: &CommentsRequest) -> Option<CommentsPlan> {
    use CommentsAction as Action;
    use CommentsEffect::{
        CastVote, ClearDraft, ClearFocus, CloseComposer, ConfirmBlock, CopyText, HideCommenter,
        HideLoadingMore, HideRefreshing, ListUploads, LoadDraft, OpenComposer, OpenInApp,
        OpenInBrowser, OpenInReader, PickAction, PostComment, ReloadAfterVote, ReloadAll,
        RememberFilter, SayEditFailed, SayEdited, SayFilterAdded, SayPostFailed, SayPosted,
        SayVoteFailed, SayVoted, ScrollToComment, ShowComments, ShowLoadingMore, ShowRefreshing,
        ShowVoteStatus,
    };
    if request.version != API_VERSION || !carries_only_its_facts(request) {
        return None;
    }
    let effects = match request.action {
        Action::ScreenShown => screen_shown(request),
        Action::ReplyTapped if request.editing => vec![ClearDraft, OpenComposer],
        Action::ReplyTapped => vec![OpenComposer],
        Action::ComposerDismissed => vec![CloseComposer],
        Action::SendTapped => vec![CloseComposer, ClearFocus, PostComment],
        Action::CommentPosted => match (request.failed, request.editing) {
            (true, true) => vec![SayEditFailed],
            (true, false) => vec![SayPostFailed],
            (false, true) => vec![ClearDraft, ShowComments, SayEdited],
            (false, false) => vec![ClearDraft, ShowComments, SayPosted],
        },
        Action::CommentTapped => vec![PickAction],
        Action::CopyPicked => vec![CopyText],
        Action::BlockPicked if request.named => {
            vec![ConfirmBlock, RememberFilter, HideCommenter, SayFilterAdded]
        }
        // A comment without an author has no one to block.
        Action::BlockPicked => Vec::new(),
        Action::EditPicked => vec![LoadDraft, OpenComposer],
        Action::VotePicked => vec![CastVote],
        Action::VoteCast | Action::VoteReloaded if request.failed => vec![SayVoteFailed],
        Action::VoteCast => vec![ReloadAfterVote],
        Action::VoteReloaded => vec![SayVoted],
        Action::VoteStatusPicked => vec![ShowVoteStatus],
        Action::MoreTapped => vec![ShowLoadingMore, ReloadAll, HideLoadingMore],
        Action::Pulled => vec![ShowRefreshing, ReloadAll, HideRefreshing],
        Action::AuthorTapped => vec![ListUploads],
        Action::LinkTapped if request.found => vec![ScrollToComment],
        // An anchor to a comment that is not listed goes nowhere.
        Action::LinkTapped if request.anchor => Vec::new(),
        Action::LinkTapped => vec![OpenInReader],
        Action::ReaderDeclined => vec![OpenInApp],
        Action::AppDeclined => vec![OpenInBrowser],
    };
    Some(CommentsPlan { effects })
}

/// The reply button and the room below the comments.
fn screen_shown(request: &CommentsRequest) -> Vec<CommentsEffect> {
    use CommentsEffect::{OfferReply, PadForComposer, PadMinimum};
    let mut effects = Vec::with_capacity(2);
    if request.signed_in && !request.commenting {
        effects.push(OfferReply);
    }
    if request.commenting {
        effects.push(PadForComposer);
    } else if !request.has_more {
        effects.push(PadMinimum);
    }
    effects
}

#[cfg(test)]
mod tests;
