//! The gallery comments' decisions.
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
//! Tapping a comment offers its actions ([`ehviewer_domain::gallery_actions::comment_menu`] lists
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
//! Nothing is kept between steps: each action carries the facts its step
//! reads. The comments, the draft and the gallery stay with the caller.

/// What happened on the comments, or to an effect the caller ran.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// The screen shows.
    ScreenShown {
        /// Whether the user is signed in.
        signed_in: bool,
        /// Whether a comment is being written.
        commenting: bool,
        /// Whether older comments can load.
        has_more: bool,
    },
    /// The reply button.
    ReplyTapped {
        /// Whether the draft is an edit.
        editing: bool,
    },
    /// Back was pressed while the composer was open.
    ComposerDismissed,
    /// The send button.
    SendTapped,
    /// The post ran.
    CommentPosted {
        /// Whether the draft was an edit.
        editing: bool,
        /// Whether the post failed.
        failed: bool,
    },
    /// A comment was tapped.
    CommentTapped,
    /// Copy was picked.
    CopyPicked,
    /// Block was picked; `named` says whether the comment has an author.
    BlockPicked {
        /// Whether the comment has an author.
        named: bool,
    },
    /// Edit was picked.
    EditPicked,
    /// A vote, or withdrawing one, was picked.
    VotePicked,
    /// The vote ran.
    VoteCast {
        /// Whether it failed.
        failed: bool,
    },
    /// The comments reloaded after a vote.
    VoteReloaded {
        /// Whether the reload failed.
        failed: bool,
    },
    /// The vote details were picked.
    VoteStatusPicked,
    /// The more button.
    MoreTapped,
    /// The list was pulled down.
    Pulled,
    /// An author's name was tapped.
    AuthorTapped,
    /// A link was tapped.
    LinkTapped(Link),
    /// The link is not one of this gallery's pages.
    ReaderDeclined,
    /// No screen of the app opens the link.
    AppDeclined,
}

/// What a tapped link points at.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Link {
    /// A link that anchors no comment.
    Other,
    /// A link that anchors a comment.
    Anchor {
        /// Whether that comment is listed.
        found: bool,
    },
}

/// What the caller runs, in order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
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
    /// Post the draft, as an edit when it is one; report [`Action::CommentPosted`].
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
    /// Cast the picked vote; report [`Action::VoteCast`].
    CastVote,
    /// Reload every comment and show them; report [`Action::VoteReloaded`].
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
    /// otherwise report [`Action::ReaderDeclined`].
    OpenInReader,
    /// Open the app's screen for the link; report [`Action::AppDeclined`] when none
    /// does.
    OpenInApp,
    /// Open the link in the browser.
    OpenInBrowser,
}

/// The effects to run for one action, in order.
#[must_use]
pub fn update(action: Action) -> Vec<Effect> {
    use Effect::{
        CastVote, ClearDraft, ClearFocus, CloseComposer, ConfirmBlock, CopyText, HideCommenter,
        HideLoadingMore, HideRefreshing, ListUploads, LoadDraft, OpenComposer, OpenInApp,
        OpenInBrowser, OpenInReader, PickAction, PostComment, ReloadAfterVote, ReloadAll,
        RememberFilter, SayEditFailed, SayEdited, SayFilterAdded, SayPostFailed, SayPosted,
        SayVoteFailed, SayVoted, ScrollToComment, ShowComments, ShowLoadingMore, ShowRefreshing,
        ShowVoteStatus,
    };
    match action {
        Action::ScreenShown {
            signed_in,
            commenting,
            has_more,
        } => screen_shown(signed_in, commenting, has_more),
        Action::ReplyTapped { editing: true } => vec![ClearDraft, OpenComposer],
        Action::ReplyTapped { editing: false } => vec![OpenComposer],
        Action::ComposerDismissed => vec![CloseComposer],
        Action::SendTapped => vec![CloseComposer, ClearFocus, PostComment],
        Action::CommentPosted { editing, failed } => match (failed, editing) {
            (true, true) => vec![SayEditFailed],
            (true, false) => vec![SayPostFailed],
            (false, true) => vec![ClearDraft, ShowComments, SayEdited],
            (false, false) => vec![ClearDraft, ShowComments, SayPosted],
        },
        Action::CommentTapped => vec![PickAction],
        Action::CopyPicked => vec![CopyText],
        Action::BlockPicked { named: true } => {
            vec![ConfirmBlock, RememberFilter, HideCommenter, SayFilterAdded]
        }
        Action::EditPicked => vec![LoadDraft, OpenComposer],
        Action::VotePicked => vec![CastVote],
        Action::VoteCast { failed: true } | Action::VoteReloaded { failed: true } => {
            vec![SayVoteFailed]
        }
        Action::VoteCast { failed: false } => vec![ReloadAfterVote],
        Action::VoteReloaded { failed: false } => vec![SayVoted],
        Action::VoteStatusPicked => vec![ShowVoteStatus],
        Action::MoreTapped => vec![ShowLoadingMore, ReloadAll, HideLoadingMore],
        Action::Pulled => vec![ShowRefreshing, ReloadAll, HideRefreshing],
        Action::AuthorTapped => vec![ListUploads],
        Action::LinkTapped(Link::Anchor { found: true }) => vec![ScrollToComment],
        Action::LinkTapped(Link::Other) => vec![OpenInReader],
        Action::ReaderDeclined => vec![OpenInApp],
        Action::AppDeclined => vec![OpenInBrowser],
        // A comment without an author has no one to block, and an anchor to
        // a comment that is not listed goes nowhere.
        Action::BlockPicked { named: false }
        | Action::LinkTapped(Link::Anchor { found: false }) => Vec::new(),
    }
}

/// The reply button and the room below the comments.
fn screen_shown(signed_in: bool, commenting: bool, has_more: bool) -> Vec<Effect> {
    use Effect::{OfferReply, PadForComposer, PadMinimum};
    let mut effects = Vec::with_capacity(2);
    if signed_in && !commenting {
        effects.push(OfferReply);
    }
    if commenting {
        effects.push(PadForComposer);
    } else if !has_more {
        effects.push(PadMinimum);
    }
    effects
}

#[cfg(test)]
mod tests;
