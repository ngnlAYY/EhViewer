use super::{Action, Effect, Link, update};

use Action::{
    AppDeclined, AuthorTapped, CommentTapped, ComposerDismissed, CopyPicked, EditPicked,
    MoreTapped, Pulled, ReaderDeclined, SendTapped, VotePicked, VoteStatusPicked,
};
use Effect::{
    CastVote, ClearDraft, ClearFocus, CloseComposer, ConfirmBlock, CopyText, HideCommenter,
    HideLoadingMore, HideRefreshing, ListUploads, LoadDraft, OfferReply, OpenComposer, OpenInApp,
    OpenInBrowser, OpenInReader, PadForComposer, PadMinimum, PickAction, PostComment,
    ReloadAfterVote, ReloadAll, RememberFilter, SayEditFailed, SayEdited, SayFilterAdded,
    SayPostFailed, SayPosted, SayVoteFailed, SayVoted, ScrollToComment, ShowComments,
    ShowLoadingMore, ShowRefreshing, ShowVoteStatus,
};
const fn shown(signed_in: bool, commenting: bool, has_more: bool) -> Action {
    Action::ScreenShown {
        signed_in,
        commenting,
        has_more,
    }
}

const fn reply(editing: bool) -> Action {
    Action::ReplyTapped { editing }
}

const fn posted(editing: bool, failed: bool) -> Action {
    Action::CommentPosted { editing, failed }
}

const fn block(named: bool) -> Action {
    Action::BlockPicked { named }
}

const fn cast(failed: bool) -> Action {
    Action::VoteCast { failed }
}

const fn reloaded(failed: bool) -> Action {
    Action::VoteReloaded { failed }
}

const fn link(anchor: bool, found: bool) -> Action {
    Action::LinkTapped(if anchor {
        Link::Anchor { found }
    } else {
        Link::Other
    })
}

#[test]
fn the_reply_button_shows_while_signed_in_and_not_writing() {
    assert_eq!(update(shown(true, false, true)), vec![OfferReply]);
    assert_eq!(
        update(shown(true, false, false)),
        vec![OfferReply, PadMinimum]
    );
    assert_eq!(update(shown(false, false, true)), Vec::new());
    assert_eq!(update(shown(false, false, false)), vec![PadMinimum]);
    assert_eq!(update(shown(true, true, true)), vec![PadForComposer]);
    assert_eq!(update(shown(false, true, false)), vec![PadForComposer]);
}

#[test]
fn a_reply_never_edits_and_sending_posts_the_draft() {
    assert_eq!(update(reply(false)), vec![OpenComposer]);
    assert_eq!(update(reply(true)), vec![ClearDraft, OpenComposer]);
    assert_eq!(update(ComposerDismissed), vec![CloseComposer]);
    assert_eq!(
        update(SendTapped),
        vec![CloseComposer, ClearFocus, PostComment]
    );
}

#[test]
fn a_post_shows_the_comments_or_keeps_the_draft() {
    assert_eq!(
        update(posted(false, false)),
        vec![ClearDraft, ShowComments, SayPosted]
    );
    assert_eq!(
        update(posted(true, false)),
        vec![ClearDraft, ShowComments, SayEdited]
    );
    assert_eq!(update(posted(false, true)), vec![SayPostFailed]);
    assert_eq!(update(posted(true, true)), vec![SayEditFailed]);
}

#[test]
fn a_tapped_comment_runs_the_action_picked() {
    assert_eq!(update(CommentTapped), vec![PickAction]);
    assert_eq!(update(CopyPicked), vec![CopyText]);
    assert_eq!(
        update(block(true)),
        vec![ConfirmBlock, RememberFilter, HideCommenter, SayFilterAdded]
    );
    assert_eq!(update(block(false)), Vec::new());
    assert_eq!(update(EditPicked), vec![LoadDraft, OpenComposer]);
    assert_eq!(update(VoteStatusPicked), vec![ShowVoteStatus]);
}

#[test]
fn a_vote_reloads_every_comment_before_it_says_what_it_did() {
    assert_eq!(update(VotePicked), vec![CastVote]);
    assert_eq!(update(cast(false)), vec![ReloadAfterVote]);
    assert_eq!(update(reloaded(false)), vec![SayVoted]);
    assert_eq!(update(cast(true)), vec![SayVoteFailed]);
    assert_eq!(update(reloaded(true)), vec![SayVoteFailed]);
}

#[test]
fn more_and_a_pull_reload_every_comment() {
    assert_eq!(
        update(MoreTapped),
        vec![ShowLoadingMore, ReloadAll, HideLoadingMore]
    );
    assert_eq!(
        update(Pulled),
        vec![ShowRefreshing, ReloadAll, HideRefreshing]
    );
}

#[test]
fn a_link_scrolls_to_its_comment_or_opens_the_first_screen_that_takes_it() {
    assert_eq!(update(AuthorTapped), vec![ListUploads]);
    assert_eq!(update(link(true, true)), vec![ScrollToComment]);
    assert_eq!(update(link(true, false)), Vec::new());
    assert_eq!(update(link(false, false)), vec![OpenInReader]);
    assert_eq!(update(ReaderDeclined), vec![OpenInApp]);
    assert_eq!(update(AppDeclined), vec![OpenInBrowser]);
}
