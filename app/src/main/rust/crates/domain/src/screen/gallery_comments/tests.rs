use super::{CommentsAction, CommentsEffect, CommentsPlan, CommentsRequest, build_envelope};
use crate::contracts::RustError;
use std::fmt::Write as _;

use CommentsAction::{
    AppDeclined, AuthorTapped, BlockPicked, CommentPosted, CommentTapped, ComposerDismissed,
    CopyPicked, EditPicked, LinkTapped, MoreTapped, Pulled, ReaderDeclined, ReplyTapped,
    ScreenShown, SendTapped, VoteCast, VotePicked, VoteReloaded, VoteStatusPicked,
};
use CommentsEffect::{
    CastVote, ClearDraft, ClearFocus, CloseComposer, ConfirmBlock, CopyText, HideCommenter,
    HideLoadingMore, HideRefreshing, ListUploads, LoadDraft, OfferReply, OpenComposer, OpenInApp,
    OpenInBrowser, OpenInReader, PadForComposer, PadMinimum, PickAction, PostComment,
    ReloadAfterVote, ReloadAll, RememberFilter, SayEditFailed, SayEdited, SayFilterAdded,
    SayPostFailed, SayPosted, SayVoteFailed, SayVoted, ScrollToComment, ShowComments,
    ShowLoadingMore, ShowRefreshing, ShowVoteStatus,
};

const fn request(action: CommentsAction) -> CommentsRequest {
    CommentsRequest {
        version: 1,
        action,
        signed_in: false,
        commenting: false,
        has_more: false,
        editing: false,
        failed: false,
        named: false,
        anchor: false,
        found: false,
    }
}

const fn shown(signed_in: bool, commenting: bool, has_more: bool) -> CommentsRequest {
    CommentsRequest {
        signed_in,
        commenting,
        has_more,
        ..request(ScreenShown)
    }
}

const fn editing(action: CommentsAction) -> CommentsRequest {
    CommentsRequest {
        editing: true,
        ..request(action)
    }
}

const fn failed(request: &CommentsRequest) -> CommentsRequest {
    CommentsRequest {
        failed: true,
        ..*request
    }
}

const fn named() -> CommentsRequest {
    CommentsRequest {
        named: true,
        ..request(BlockPicked)
    }
}

const fn link(anchor: bool, found: bool) -> CommentsRequest {
    CommentsRequest {
        anchor,
        found,
        ..request(LinkTapped)
    }
}

fn effects(request: &CommentsRequest) -> Vec<CommentsEffect> {
    let envelope = build_envelope(request);
    assert_eq!(
        (envelope.version, envelope.module.as_str()),
        (1, "galleryCommentsScreen")
    );
    let CommentsPlan { effects } = envelope.payload.expect("a plan");
    effects
}

fn rejected(request: &CommentsRequest) -> bool {
    let envelope = build_envelope(request);
    envelope.payload.is_none()
        && envelope.error
            == Some(RustError::Error(
                "Invalid gallery comments request".to_owned(),
            ))
}

#[test]
fn the_reply_button_shows_while_signed_in_and_not_writing() {
    assert_eq!(effects(&shown(true, false, true)), vec![OfferReply]);
    assert_eq!(
        effects(&shown(true, false, false)),
        vec![OfferReply, PadMinimum]
    );
    assert_eq!(effects(&shown(false, false, true)), Vec::new());
    assert_eq!(effects(&shown(false, false, false)), vec![PadMinimum]);
    assert_eq!(effects(&shown(true, true, true)), vec![PadForComposer]);
    assert_eq!(effects(&shown(false, true, false)), vec![PadForComposer]);
}

#[test]
fn a_reply_never_edits_and_sending_posts_the_draft() {
    assert_eq!(effects(&request(ReplyTapped)), vec![OpenComposer]);
    assert_eq!(
        effects(&editing(ReplyTapped)),
        vec![ClearDraft, OpenComposer]
    );
    assert_eq!(effects(&request(ComposerDismissed)), vec![CloseComposer]);
    assert_eq!(
        effects(&request(SendTapped)),
        vec![CloseComposer, ClearFocus, PostComment]
    );
}

#[test]
fn a_post_shows_the_comments_or_keeps_the_draft() {
    assert_eq!(
        effects(&request(CommentPosted)),
        vec![ClearDraft, ShowComments, SayPosted]
    );
    assert_eq!(
        effects(&editing(CommentPosted)),
        vec![ClearDraft, ShowComments, SayEdited]
    );
    assert_eq!(
        effects(&failed(&request(CommentPosted))),
        vec![SayPostFailed]
    );
    assert_eq!(
        effects(&failed(&editing(CommentPosted))),
        vec![SayEditFailed]
    );
}

#[test]
fn a_tapped_comment_runs_the_action_picked() {
    assert_eq!(effects(&request(CommentTapped)), vec![PickAction]);
    assert_eq!(effects(&request(CopyPicked)), vec![CopyText]);
    assert_eq!(
        effects(&named()),
        vec![ConfirmBlock, RememberFilter, HideCommenter, SayFilterAdded]
    );
    assert_eq!(effects(&request(BlockPicked)), Vec::new());
    assert_eq!(effects(&request(EditPicked)), vec![LoadDraft, OpenComposer]);
    assert_eq!(effects(&request(VoteStatusPicked)), vec![ShowVoteStatus]);
}

#[test]
fn a_vote_reloads_every_comment_before_it_says_what_it_did() {
    assert_eq!(effects(&request(VotePicked)), vec![CastVote]);
    assert_eq!(effects(&request(VoteCast)), vec![ReloadAfterVote]);
    assert_eq!(effects(&request(VoteReloaded)), vec![SayVoted]);
    assert_eq!(effects(&failed(&request(VoteCast))), vec![SayVoteFailed]);
    assert_eq!(
        effects(&failed(&request(VoteReloaded))),
        vec![SayVoteFailed]
    );
}

#[test]
fn more_and_a_pull_reload_every_comment() {
    assert_eq!(
        effects(&request(MoreTapped)),
        vec![ShowLoadingMore, ReloadAll, HideLoadingMore]
    );
    assert_eq!(
        effects(&request(Pulled)),
        vec![ShowRefreshing, ReloadAll, HideRefreshing]
    );
}

#[test]
fn a_link_scrolls_to_its_comment_or_opens_the_first_screen_that_takes_it() {
    assert_eq!(effects(&request(AuthorTapped)), vec![ListUploads]);
    assert_eq!(effects(&link(true, true)), vec![ScrollToComment]);
    assert_eq!(effects(&link(true, false)), Vec::new());
    assert_eq!(effects(&link(false, false)), vec![OpenInReader]);
    assert_eq!(effects(&request(ReaderDeclined)), vec![OpenInApp]);
    assert_eq!(effects(&request(AppDeclined)), vec![OpenInBrowser]);
}

#[test]
fn a_request_carries_only_the_facts_its_step_reads() {
    assert!(rejected(&CommentsRequest {
        version: 2,
        ..request(SendTapped)
    }));
    for fact in [
        CommentsRequest {
            signed_in: true,
            ..request(ReplyTapped)
        },
        CommentsRequest {
            commenting: true,
            ..request(SendTapped)
        },
        CommentsRequest {
            has_more: true,
            ..request(MoreTapped)
        },
        editing(SendTapped),
        failed(&request(SendTapped)),
        CommentsRequest {
            named: true,
            ..request(CopyPicked)
        },
        CommentsRequest {
            anchor: true,
            ..request(ReaderDeclined)
        },
        link(false, true),
    ] {
        assert!(rejected(&fact), "{fact:?}");
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The requests the Kotlin controller and bridge tests send.
fn wire_cases() -> Vec<(&'static str, CommentsRequest)> {
    vec![
        ("shownSignedIn", shown(true, false, true)),
        ("shownSignedInAll", shown(true, false, false)),
        ("shownSignedOut", shown(false, false, true)),
        ("shownSignedOutAll", shown(false, false, false)),
        ("shownCommenting", shown(true, true, true)),
        ("replyTapped", request(ReplyTapped)),
        ("replyTappedEditing", editing(ReplyTapped)),
        ("composerDismissed", request(ComposerDismissed)),
        ("sendTapped", request(SendTapped)),
        ("posted", request(CommentPosted)),
        ("postedEdit", editing(CommentPosted)),
        ("postFailed", failed(&request(CommentPosted))),
        ("editFailed", failed(&editing(CommentPosted))),
        ("commentTapped", request(CommentTapped)),
        ("copyPicked", request(CopyPicked)),
        ("blockPicked", named()),
        ("blockPickedUnnamed", request(BlockPicked)),
        ("editPicked", request(EditPicked)),
        ("votePicked", request(VotePicked)),
        ("voteCast", request(VoteCast)),
        ("voteCastFailed", failed(&request(VoteCast))),
        ("voteReloaded", request(VoteReloaded)),
        ("voteReloadFailed", failed(&request(VoteReloaded))),
        ("voteStatusPicked", request(VoteStatusPicked)),
        ("moreTapped", request(MoreTapped)),
        ("pulled", request(Pulled)),
        ("authorTapped", request(AuthorTapped)),
        ("anchorFound", link(true, true)),
        ("anchorMissing", link(true, false)),
        ("linkTapped", link(false, false)),
        ("readerDeclined", request(ReaderDeclined)),
        ("appDeclined", request(AppDeclined)),
        (
            "badVersion",
            CommentsRequest {
                version: 2,
                ..request(SendTapped)
            },
        ),
        ("badFact", failed(&request(SendTapped))),
        ("badFound", link(false, true)),
    ]
}

#[test]
fn the_wire_table_is_the_rust_answer_to_each_kotlin_request() {
    let mut table = String::new();
    for (name, request) in wire_cases() {
        let request_cbor = serde_cbor::to_vec(&request).expect("encodes");
        assert_eq!(
            serde_cbor::from_slice::<CommentsRequest>(&request_cbor).expect("decodes"),
            request
        );
        let response = serde_cbor::to_vec(&build_envelope(&request)).expect("encodes");
        let _ = writeln!(table, "{name}\t{}\t{}", hex(&request_cbor), hex(&response));
    }
    let committed = include_str!("../../../test_data/gallery_comments_screen_wire.tsv");
    if table != committed {
        eprintln!("{table}");
    }
    assert!(
        table == committed,
        "the wire table differs; the expected one is above"
    );
}
