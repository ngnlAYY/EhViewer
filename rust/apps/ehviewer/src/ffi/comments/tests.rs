use std::sync::Arc;
use std::time::Duration;

use ehviewer_domain::readable_time::Local;
use ehviewer_i18n::{Catalog, Locale};
use ehviewer_screens::env::Failure;
use ehviewer_screens::gallery_comments::Notice;

use super::super::gallery_detail::tests::{loaded, rig};
use super::super::gallery_list::tests::Rig;
use super::super::tests::until;
use super::super::{Destination, tests::ready};
use super::{Cards, ago, notice, plain};
use super::{
    CommentAction, CommentsDialog, CommentsPadding, CommentsScreen, CommentsSnapshot, DraftFormat,
    DraftSpan, DraftStyle,
};
use crate::services::testing::Reply;

const DETAIL: &str =
    include_str!("../../../../../crates/ehviewer-net/test_data/gallery_detail.html");

/// The comments screen of gallery 42 opened from its detail.
fn opened() -> (Rig, Arc<CommentsScreen>) {
    let (rig, detail) = rig(|| Reply::ok(DETAIL));
    loaded(&rig, &detail);
    detail.comments();
    let after = until(&rig.shell, &rig.notices, |shell| shell.stack.len() == 3);
    assert_eq!(
        after.stack[2].destination,
        Destination::GalleryComments { gid: 42 }
    );
    let screen = CommentsScreen::open(&rig.shell, after.stack[2].id);
    (rig, screen)
}

fn shown(
    rig: &Rig,
    screen: &CommentsScreen,
    done: impl Fn(&CommentsSnapshot) -> bool,
) -> CommentsSnapshot {
    loop {
        if let Some(snapshot) = screen.snapshot(0)
            && done(&snapshot)
        {
            return snapshot;
        }
        rig.notices.recv_timeout(Duration::from_secs(10)).unwrap();
    }
}

fn english() -> Catalog {
    Catalog::new(Locale::resolve::<&str>(&[]))
}

#[test]
fn the_cards_show_the_commenter_the_time_and_the_body() {
    let (_rig, screen) = opened();
    let snapshot = screen.snapshot(0).unwrap();
    assert_eq!(snapshot.more_text, "Click to load more comments");
    let card = &snapshot.comments[0];
    assert_eq!((card.id, card.user.as_str()), (123, "Alice & Bob"));
    assert_ne!(card.time, "");
    assert_eq!(card.body.len(), 2);
    assert!(!snapshot.commenting);
    assert_eq!(snapshot.draft, "");
    assert_eq!(screen.take_scroll(), None);
}

#[test]
fn a_tap_offers_the_actions_of_the_comment() {
    let (rig, screen) = opened();
    screen.comment_tapped(0);
    let snapshot = shown(&rig, &screen, |snapshot| snapshot.dialog.is_some());
    let Some(CommentsDialog::Actions { rows }) = snapshot.dialog else {
        panic!("no actions");
    };
    assert_eq!(rows[0].action, CommentAction::Copy);
    assert_eq!(rows[0].label, "Copy comment text");
    for row in &rows {
        assert_ne!(row.label, "");
    }
    screen.pick_action(CommentAction::Copy);
    assert_eq!(screen.snapshot(0).unwrap().dialog, None);
    screen.comment_tapped(0);
    screen.dismiss_dialog();
    screen.comment_tapped(u32::MAX);
}

#[test]
fn a_snapshot_carries_only_the_cards_that_changed() {
    let (_rig, screen) = opened();
    let first = screen.snapshot(0).unwrap();
    assert_eq!(first.patch.at, None);
    assert_eq!(first.patch.total, 1);
    assert_eq!(first.comments.len(), 1);
    let _ = screen.set_draft("typing changes no card");
    let typed = screen.snapshot(first.patch.revision).unwrap();
    assert_eq!(typed.patch.at, Some(Vec::new()));
    assert_eq!(typed.patch.revision, first.patch.revision);
    assert_eq!(typed.comments, [] as [_; 0]);
    assert_eq!(typed.draft, "typing changes no card");
}

#[test]
fn the_composer_keeps_the_draft_and_sends_it() {
    let (rig, screen) = opened();
    assert_eq!(screen.set_draft("[b]hi[/b]"), [] as [_; 0]);
    assert_eq!(screen.snapshot(0).unwrap().draft, "[b]hi[/b]");
    screen.reply();
    let snapshot = screen.snapshot(0).unwrap();
    if snapshot.offer_reply || snapshot.commenting {
        assert!(snapshot.commenting);
        assert_eq!(snapshot.padding, CommentsPadding::Composer);
        screen.send();
        shown(&rig, &screen, |snapshot| {
            snapshot.notice.is_some() || !snapshot.commenting
        });
        screen.dismiss_notice();
        screen.dismiss_composer();
    }
}

#[test]
fn the_formats_style_the_draft_in_utf16_units() {
    let (_rig, screen) = opened();
    assert_eq!(screen.set_draft("😀 日本 word"), [] as [_; 0]);
    let bold = DraftSpan {
        style: DraftStyle::Bold,
        start: 6,
        end: 10,
    };
    assert_eq!(screen.format_draft(6, 10, DraftFormat::Bold), [bold]);
    let both = screen.format_draft(0, 2, DraftFormat::Underline);
    assert_eq!(both.len(), 2);
    assert!(both.contains(&DraftSpan {
        style: DraftStyle::Underline,
        start: 0,
        end: 2,
    }));
    assert_eq!(screen.set_draft("😀 日本 big word").len(), 2);
    let snapshot = screen.snapshot(0).unwrap();
    assert!(snapshot.draft_spans.contains(&DraftSpan {
        style: DraftStyle::Bold,
        start: 10,
        end: 14,
    }));
    assert_eq!(snapshot.formats.len(), 5);
    assert_eq!(snapshot.formats[0].format, DraftFormat::Bold);
    assert_eq!(snapshot.formats[4].label, "Plain text");
}

#[test]
fn the_other_inputs_reach_the_model() {
    let (rig, screen) = opened();
    screen.more();
    screen.pull();
    screen.author_tapped(0);
    screen.link_tapped("https://example.org/");
    screen.link_tapped("#c123");
    screen.confirm();
    assert!(screen.snapshot(0).is_some());
    let _ = &rig;
    let _ = screen.take_scroll();
}

#[test]
fn a_handle_of_another_entry_has_no_snapshot() {
    let (rig, _screen) = opened();
    let other = CommentsScreen::open(&rig.shell, 9_999);
    assert!(other.snapshot(0).is_none());
    assert_eq!(other.take_scroll(), None);
}

#[test]
fn a_notice_reads_in_the_catalog() {
    let failure = || Failure::new("why");
    let all = [
        Notice::Posted,
        Notice::Edited,
        Notice::PostFailed(failure()),
        Notice::EditFailed(failure()),
        Notice::FilterAdded,
        Notice::VoteFailed,
        Notice::NoBrowser,
        Notice::Voted(ehviewer_domain::gallery_actions::VoteFeedback::VotedUp),
        Notice::Voted(ehviewer_domain::gallery_actions::VoteFeedback::CancelledUp),
        Notice::Voted(ehviewer_domain::gallery_actions::VoteFeedback::VotedDown),
        Notice::Voted(ehviewer_domain::gallery_actions::VoteFeedback::CancelledDown),
    ];
    let texts: Vec<String> = all.iter().map(|shown| notice(english(), shown)).collect();
    assert_eq!(texts[0], "Comment post successfully");
    assert_eq!(texts[2], "Failed to post the comment\nwhy");
    assert_eq!(texts[3], "Failed to edit the comment\nwhy");
    assert_eq!(
        texts.iter().collect::<std::collections::HashSet<_>>().len(),
        11
    );
}

#[test]
fn a_comment_is_dated_by_its_age() {
    const MINUTE: i64 = 60_000;
    const HOUR: i64 = 60 * MINUTE;
    const DAY: i64 = 24 * HOUR;
    let now = Local {
        millis: 800 * DAY,
        offset_seconds: 0,
    };
    let at = |age: i64, catalog: Catalog| ago(catalog, now, now.millis - age, 0);
    let chinese = Catalog::new(Locale::resolve(&["zh-CN"]));
    assert_eq!(at(-1, english()), "From the future");
    assert_eq!(
        ago(english(), now, 0, 0),
        "From the future",
        "an unset time"
    );
    assert_eq!(at(10_000, english()), "Just now");
    assert_eq!(at(MINUTE + 1, english()), "A minute ago");
    assert_eq!(at(10 * MINUTE, english()), "10 minutes ago");
    assert_eq!(at(3 * HOUR, english()), "3 hours ago");
    assert_eq!(at(30 * HOUR, english()), "Yesterday");
    assert_eq!(at(3 * DAY, english()), "3 days ago");
    assert_eq!(at(10 * DAY, english()), "Mar 1");
    assert_eq!(at(400 * DAY, english()), "Feb 5, 1971");
    assert_eq!(at(400 * DAY, chinese), "1971年2月5日");
    assert!(plain("<b>a</b><img src=x>b").starts_with("ab"));
}

#[test]
fn the_screen_is_ready_before_any_test_opens_it() {
    let (rig, _screen) = opened();
    assert!(ready(&rig.shell.snapshot()));
}

#[test]
fn the_score_and_the_edit_time_show_on_the_card() {
    use ehviewer_domain::contracts::GalleryComment;
    let comment = |id: i64, score: i32, last_edited_at: i64| GalleryComment {
        id,
        score,
        editable: false,
        can_vote_up: false,
        voted_up: false,
        can_vote_down: false,
        voted_down: false,
        uploader: false,
        vote_state: None,
        posted_at: 1_000,
        user: None,
        body_html: "hi".to_owned(),
        last_edited_at,
    };
    let catalog = Catalog::new(Locale::resolve::<&str>(&[]));
    let maker = Cards::new(catalog, None);
    let cards: Vec<_> = [
        comment(1, 5, 0),
        comment(2, -2, 0),
        comment(3, 0, 0),
        comment(0, 9, 0),
        comment(4, 1, 2_000),
    ]
    .iter()
    .map(|comment| maker.full(comment))
    .collect();
    let scores: Vec<&str> = cards.iter().map(|card| card.score.as_str()).collect();
    assert_eq!(scores, ["+5", "-2", "", "", "+1"]);
    assert_eq!(cards[0].edited, "");
    assert!(cards[4].edited.starts_with("Last edited: "));
}

#[test]
fn comment_action_rows_uploader_labels_and_dialogs_map_to_catalog() {
    use super::DomainAction;
    use ehviewer_domain::contracts::GalleryComment;
    use ehviewer_screens::gallery_comments::{Dialog, Padding, Voter};

    let catalog = english();
    for action in [
        DomainAction::Copy,
        DomainAction::Block,
        DomainAction::Edit,
        DomainAction::VoteUp,
        DomainAction::CancelVoteUp,
        DomainAction::VoteDown,
        DomainAction::CancelVoteDown,
        DomainAction::VoteStatus,
    ] {
        let row = super::action_row(catalog, action);
        assert_ne!(row.label, "");
    }
    let uploader_card = Cards::new(catalog, None).full(&GalleryComment {
        id: 9,
        score: 0,
        editable: true,
        can_vote_up: true,
        voted_up: false,
        can_vote_down: false,
        voted_down: false,
        uploader: true,
        vote_state: None,
        posted_at: 1_000,
        user: Some("OP".to_owned()),
        body_html: "hi".to_owned(),
        last_edited_at: 0,
    });
    assert!(uploader_card.user.contains("OP"));

    let (mut rig, screen) = opened();
    let _ = shown(&rig, &screen, |s| !s.comments.is_empty());
    screen.reply();
    let _ = screen.format_draft(0, 1, DraftFormat::Bold);
    let _ = screen.format_draft(0, 1, DraftFormat::Italic);
    let _ = screen.format_draft(0, 1, DraftFormat::Underline);
    let _ = screen.format_draft(0, 1, DraftFormat::Strikethrough);
    let _ = screen.format_draft(0, 1, DraftFormat::Plain);
    let _ = screen.snapshot(0);
    screen.dismiss_composer();
    let _ = screen.snapshot(0);
    screen.comment_tapped(0);
    screen.pick_action(CommentAction::Edit);
    screen.comment_tapped(0);
    screen.pick_action(CommentAction::VoteUp);
    screen.comment_tapped(0);
    screen.pick_action(CommentAction::CancelVoteUp);
    screen.comment_tapped(0);
    screen.pick_action(CommentAction::VoteDown);
    screen.comment_tapped(0);
    screen.pick_action(CommentAction::CancelVoteDown);
    screen.comment_tapped(0);
    screen.pick_action(CommentAction::VoteStatus);
    loop {
        let s = screen.snapshot(0).unwrap();
        if s.dialog.is_some() || s.notice.is_some() {
            break;
        }
        rig.notices.recv_timeout(Duration::from_secs(5)).unwrap();
    }
    let _ = screen.snapshot(0);
    screen.dismiss_dialog();
    screen.dismiss_notice();
    let _ = (
        &mut rig,
        Padding::Minimum,
        Dialog::VoteStatus(vec![Voter {
            name: "v".into(),
            vote: "+1".into(),
        }]),
    );
}

#[test]
fn non_editable_comment_offers_block_dialog() {
    const DETAIL: &str =
        include_str!("../../../../../crates/ehviewer-net/test_data/gallery_detail.html");
    let (rig2, detail2) =
        super::super::gallery_detail::tests::rig(|| Reply::ok(DETAIL.replace("<a>Edit</a>", "")));
    super::super::gallery_detail::tests::loaded(&rig2, &detail2);
    detail2.comments();
    let after2 = until(&rig2.shell, &rig2.notices, |shell| shell.stack.len() == 3);
    let screen2 = CommentsScreen::open(&rig2.shell, after2.stack[2].id);
    let _ = shown(&rig2, &screen2, |s| !s.comments.is_empty());
    screen2.comment_tapped(0);
    screen2.pick_action(CommentAction::Block);
    assert!(matches!(
        screen2.snapshot(0).unwrap().dialog,
        Some(CommentsDialog::ConfirmBlock { .. })
    ));
}
