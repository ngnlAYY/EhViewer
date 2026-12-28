use std::sync::Arc;

use ehviewer_domain::bbcode::Format;
use ehviewer_domain::contracts::{GalleryComment, GalleryCommentVote, GalleryCommentsPage};
use ehviewer_domain::gallery_actions::{CommentAction, VoteFeedback};
use ehviewer_domain::text_spans::TextSpan;
use ehviewer_effects::port;
use ehviewer_effects::request::Request as Platform;

use super::{Dialog, GalleryCommentsModel, Notice, Padding, Voter};
use crate::env::{Details as _, Failure};
use crate::gallery_detail::open_reader;
use crate::navigator::{Answer, Command, Context, EntryId, Model, Saved, Target};
use crate::testing::{Host, comment, detail_page, gallery, previews, settle};
use crate::view::{Changes, Since};

fn context(host: &Arc<Host>) -> Context {
    Context {
        id: EntryId::new(1),
        env: host.clone(),
        changes: Changes::new(),
    }
}

/// The comments of gallery 5: a plain one by `a`, an editable one by `b`, and
/// one by the uploader with a vote state.
fn comments(has_more: bool) -> GalleryCommentsPage {
    let mut editable = comment(2, "b");
    editable.editable = true;
    let mut uploader = comment(3, "c");
    uploader.uploader = true;
    uploader.vote_state = Some("x +1, y -1".to_owned());
    GalleryCommentsPage {
        comments: vec![comment(1, "a"), editable, uploader],
        has_more,
    }
}

fn host(has_more: bool) -> Arc<Host> {
    let host = Host::new();
    let mut page = detail_page(5, previews(0, 2), 2);
    page.comments = comments(has_more);
    host.details.cache.lock().unwrap().insert(5, Arc::new(page));
    host
}

fn model(host: &Arc<Host>) -> GalleryCommentsModel {
    GalleryCommentsModel::new(&context(host), 5, None)
}

async fn pumped(model: &mut GalleryCommentsModel) -> Vec<Command> {
    settle().await;
    model.pump()
}

fn offline() -> Failure {
    Failure::new("offline")
}

fn ids(model: &GalleryCommentsModel) -> Vec<i64> {
    model.comments().iter().map(|comment| comment.id).collect()
}

fn cached_ids(host: &Host) -> Vec<i64> {
    let page = host.details.cached(5).unwrap();
    page.comments
        .comments
        .iter()
        .map(|comment| comment.id)
        .collect()
}

fn page_of(ids: &[i64]) -> GalleryCommentsPage {
    GalleryCommentsPage {
        comments: ids.iter().map(|id| comment(*id, "z")).collect(),
        has_more: false,
    }
}

#[tokio::test(start_paused = true)]
async fn the_reply_button_and_the_room_below_follow_the_account_and_the_composer() {
    let host = host(true);
    let mut model = model(&host);
    let view = model.view();
    assert_eq!(ids(&model), [1, 2, 3]);
    assert!(view.offer_reply && view.has_more);
    assert_eq!(view.padding, Padding::None);

    model.reply();
    let view = model.view();
    assert!(view.commenting && !view.offer_reply);
    assert_eq!(view.padding, Padding::Composer);
    model.composer_dismissed();
    assert!(!model.view().commenting);
    model.composer_dismissed();
    assert!(!model.view().commenting);

    *host.details.signed_in.lock().unwrap() = false;
    assert!(!model.view().offer_reply);
    let closed = super::GalleryCommentsModel::new(&context(&super::tests::host(false)), 5, None);
    assert_eq!(closed.view().padding, Padding::Minimum);
}

#[tokio::test(start_paused = true)]
async fn a_posted_comment_shows_the_answer_and_empties_the_draft() {
    let host = host(false);
    let mut model = model(&host);
    model.set_draft("hello");
    model.reply();
    let answer = host.comments.posts.expect();
    model.send();
    assert!(!model.view().commenting);
    assert_eq!(
        *host.comments.posted.lock().unwrap(),
        [("hello".to_owned(), None)]
    );
    model.send();
    answer.send(Ok(page_of(&[9]))).unwrap();
    pumped(&mut model).await;
    let view = model.view();
    assert_eq!(ids(&model), [9]);
    assert_eq!(cached_ids(&host), [9]);
    assert_eq!(
        (view.draft.as_str(), view.notice),
        ("", Some(Notice::Posted))
    );
    assert_eq!(host.comments.posted.lock().unwrap().len(), 1);

    model.set_draft("again");
    let answer = host.comments.posts.expect();
    model.send();
    answer.send(Err(offline())).unwrap();
    pumped(&mut model).await;
    let view = model.view();
    assert_eq!(view.draft, "again");
    assert_eq!(view.notice, Some(Notice::PostFailed(offline())));
    assert_eq!(ids(&model), [9]);
}

#[tokio::test(start_paused = true)]
async fn a_post_that_succeeds_keeps_a_draft_changed_after_it_was_sent() {
    let host = host(false);
    let mut model = model(&host);
    model.set_draft("first");
    let answer = host.comments.posts.expect();
    model.send();
    model.reply();
    model.set_draft("second");
    answer.send(Ok(page_of(&[2]))).unwrap();
    pumped(&mut model).await;
    let view = model.view();
    assert_eq!(
        (view.draft.as_str(), view.notice),
        ("second", Some(Notice::Posted))
    );

    // An edit loaded meanwhile stays loaded.
    let host = super::tests::host(false);
    let mut model = super::tests::model(&host);
    model.set_draft("third");
    let answer = host.comments.posts.expect();
    model.send();
    model.comment_tapped(1);
    model.action_picked(CommentAction::Edit);
    answer.send(Ok(page_of(&[2]))).unwrap();
    pumped(&mut model).await;
    assert_eq!(model.view().draft, "comment 2");
    assert_eq!(model.draft.editing, Some(2));
}

#[tokio::test(start_paused = true)]
async fn a_format_styles_the_selection_and_the_draft_posts_as_bbcode() {
    let host = host(false);
    let mut model = model(&host);
    model.reply();
    model.set_draft("hello world");
    model.format_draft(6, 11, Format::Bold);
    model.format_draft(0, 5, Format::Strikethrough);
    model.format_draft(0, 2, Format::Plain);
    assert_eq!(
        model.view().draft_spans,
        [
            TextSpan {
                start: 6,
                end: 11,
                flags: 1
            },
            TextSpan {
                start: 2,
                end: 5,
                flags: 8
            }
        ]
    );
    let _answer = host.comments.posts.expect();
    model.send();
    assert_eq!(
        *host.comments.posted.lock().unwrap(),
        [("he[s]llo[/s] [b]world[/b]".to_owned(), None)]
    );
}

#[tokio::test(start_paused = true)]
async fn an_edit_loads_the_comment_into_the_draft_and_posts_it_by_id() {
    let host = host(false);
    let mut model = model(&host);
    model.comment_tapped(1);
    assert_eq!(
        model.view().dialog,
        Some(Dialog::Actions(vec![
            CommentAction::Copy,
            CommentAction::Edit,
            CommentAction::VoteUp,
            CommentAction::VoteDown
        ]))
    );
    model.action_picked(CommentAction::Edit);
    let view = model.view();
    assert_eq!(view.dialog, None);
    assert!(view.commenting && model.draft.editing.is_some());
    assert_eq!(view.draft, "comment 2");
    assert_eq!(
        view.draft_spans,
        [TextSpan {
            start: 8,
            end: 9,
            flags: 1
        }]
    );

    model.set_draft("comment 2!");
    let answer = host.comments.posts.expect();
    model.send();
    assert_eq!(
        *host.comments.posted.lock().unwrap(),
        [("comment [b]2[/b]!".to_owned(), Some(2))]
    );
    answer.send(Ok(page_of(&[2]))).unwrap();
    pumped(&mut model).await;
    assert_eq!(model.view().notice, Some(Notice::Edited));
    assert!(model.draft.editing.is_none());

    model.comment_tapped(0);
    model.action_picked(CommentAction::Copy);
    model.comment_tapped(0);
    model.action_picked(CommentAction::Copy);
    assert_eq!(model.view().dialog, None);

    let host = super::tests::host(false);
    let mut model = super::tests::model(&host);
    model.comment_tapped(1);
    model.action_picked(CommentAction::Edit);
    let answer = host.comments.posts.expect();
    model.send();
    answer.send(Err(offline())).unwrap();
    pumped(&mut model).await;
    assert_eq!(model.view().notice, Some(Notice::EditFailed(offline())));
    assert!(model.draft.editing.is_some());

    model.reply();
    let view = model.view();
    assert!(model.draft.editing.is_none() && view.draft.is_empty());
}

#[tokio::test(start_paused = true)]
async fn copy_puts_the_comment_text_on_the_clipboard() {
    let host = host(false);
    let mut model = model(&host);
    model.comment_tapped(0);
    model.action_picked(CommentAction::Copy);
    assert_eq!(
        model.pump(),
        [Command::Platform {
            request: Platform::CopyText {
                text: "comment 1".to_owned(),
                sensitive: false
            },
            tag: 0
        }]
    );
    model.comment_tapped(9);
    assert_eq!(model.view().dialog, None);
}

#[tokio::test(start_paused = true)]
async fn blocking_asks_stores_the_filter_and_hides_the_commenter() {
    let host = host(false);
    let mut model = model(&host);
    model.comment_tapped(0);
    model.action_picked(CommentAction::Block);
    assert_eq!(
        model.view().dialog,
        Some(Dialog::ConfirmBlock {
            commenter: "a".to_owned()
        })
    );
    model.dismiss_dialog();
    assert!(host.comments.filters.lock().unwrap().is_empty());
    assert_eq!(ids(&model), [1, 2, 3]);

    model.comment_tapped(0);
    model.action_picked(CommentAction::Block);
    model.confirm();
    assert_eq!(*host.comments.filters.lock().unwrap(), ["a"]);
    assert_eq!(ids(&model), [2, 3]);
    assert_eq!(cached_ids(&host), [2, 3]);
    assert_eq!(model.view().notice, Some(Notice::FilterAdded));

    *host.comments.filter_failure.lock().unwrap() = Some(offline());
    model.comment_tapped(0);
    model.action_picked(CommentAction::Edit);
    model.reply();
    model.confirm();
    model.dismiss_dialog();

    let mut anonymous = comment(4, "d");
    anonymous.user = None;
    let mut page = detail_page(5, previews(0, 2), 2);
    page.comments.comments = vec![anonymous, comment(5, "e")];
    host.details.cache(Arc::new(page));
    let mut model = super::tests::model(&host);
    model.comment_tapped(0);
    model.action_picked(CommentAction::Block);
    assert_eq!(model.view().dialog, None);
    model.comment_tapped(1);
    model.action_picked(CommentAction::Block);
    model.confirm();
    assert_eq!(*host.comments.filters.lock().unwrap(), ["a", "e"]);
}

#[tokio::test(start_paused = true)]
async fn a_vote_reloads_every_comment_and_says_what_it_did() {
    let host = host(true);
    let mut model = model(&host);
    model.comment_tapped(0);
    let vote = host.comments.votes.expect();
    model.action_picked(CommentAction::VoteUp);
    assert_eq!(*host.comments.voted.lock().unwrap(), [(1, true)]);
    // A pull runs beside the vote, whose reload brings a newer list.
    let _pulled = host.comments.loads.expect();
    model.pull();
    assert!(model.view().refreshing);
    vote.send(Ok(GalleryCommentVote { vote: 1 })).unwrap();
    let reload = host.comments.loads.expect();
    pumped(&mut model).await;
    reload.send(Ok(page_of(&[1, 2]))).unwrap();
    pumped(&mut model).await;
    assert!(!model.view().refreshing);
    assert_eq!(ids(&model), [1, 2]);
    assert_eq!(
        model.view().notice,
        Some(Notice::Voted(VoteFeedback::VotedUp))
    );

    let mut voted = comment(7, "v");
    voted.voted_down = true;
    let mut page = detail_page(5, previews(0, 2), 2);
    page.comments.comments = vec![voted];
    host.details.cache(Arc::new(page));
    let mut model = super::tests::model(&host);
    model.comment_tapped(0);
    let vote = host.comments.votes.expect();
    model.action_picked(CommentAction::CancelVoteDown);
    vote.send(Ok(GalleryCommentVote { vote: 0 })).unwrap();
    let reload = host.comments.loads.expect();
    pumped(&mut model).await;
    reload.send(Ok(page_of(&[7]))).unwrap();
    pumped(&mut model).await;
    assert_eq!(
        model.view().notice,
        Some(Notice::Voted(VoteFeedback::CancelledDown))
    );
}

#[tokio::test(start_paused = true)]
async fn a_failed_vote_or_reload_says_the_vote_failed() {
    let host = host(false);
    let mut model = model(&host);
    model.comment_tapped(0);
    let vote = host.comments.votes.expect();
    model.action_picked(CommentAction::VoteDown);
    vote.send(Err(offline())).unwrap();
    pumped(&mut model).await;
    assert_eq!(model.view().notice, Some(Notice::VoteFailed));
    model.dismiss_notice();

    model.comment_tapped(0);
    let vote = host.comments.votes.expect();
    model.action_picked(CommentAction::VoteUp);
    vote.send(Ok(GalleryCommentVote { vote: 1 })).unwrap();
    let reload = host.comments.loads.expect();
    pumped(&mut model).await;
    reload.send(Err(offline())).unwrap();
    pumped(&mut model).await;
    assert_eq!(model.view().notice, Some(Notice::VoteFailed));
    assert_eq!(ids(&model), [1, 2, 3]);
}

#[tokio::test(start_paused = true)]
async fn the_vote_details_list_who_voted() {
    let host = host(false);
    let mut model = model(&host);
    model.comment_tapped(2);
    model.action_picked(CommentAction::VoteStatus);
    let voter = |name: &str, vote: &str| Voter {
        name: name.to_owned(),
        vote: vote.to_owned(),
    };
    assert_eq!(
        model.view().dialog,
        Some(Dialog::VoteStatus(vec![voter("x", "+1"), voter("y", "-1")]))
    );
    model.dismiss_dialog();
    assert_eq!(model.view().dialog, None);
}

#[tokio::test(start_paused = true)]
async fn the_more_button_and_a_pull_load_every_comment_while_their_indicator_shows() {
    let host = host(true);
    let mut model = model(&host);
    let answer = host.comments.loads.expect();
    model.more();
    model.pull();
    assert!(model.view().loading_more && !model.view().refreshing);
    answer.send(Ok(page_of(&[1, 2, 3, 4]))).unwrap();
    pumped(&mut model).await;
    assert!(!model.view().loading_more);
    assert_eq!(ids(&model), [1, 2, 3, 4]);
    assert_eq!(cached_ids(&host), [1, 2, 3, 4]);

    let answer = host.comments.loads.expect();
    model.pull();
    assert!(model.view().refreshing);
    answer.send(Err(offline())).unwrap();
    pumped(&mut model).await;
    assert!(!model.view().refreshing);
    assert_eq!(ids(&model), [1, 2, 3, 4]);
}

#[tokio::test(start_paused = true)]
async fn the_reply_button_and_a_link_leave_a_waiting_load_to_end() {
    let host = host(true);
    let mut model = model(&host);
    let answer = host.comments.loads.expect();
    model.more();
    model.reply();
    model.link_tapped("#c2");
    model.composer_dismissed();
    model.author_tapped(1);
    answer.send(Ok(page_of(&[1, 2, 3, 4]))).unwrap();
    pumped(&mut model).await;
    assert!(!model.view().loading_more);
    assert_eq!(ids(&model), [1, 2, 3, 4]);
}

#[tokio::test(start_paused = true)]
async fn a_tapped_author_keeps_the_direction_of_a_waiting_vote() {
    let host = host(false);
    let mut model = model(&host);
    model.comment_tapped(0);
    let vote = host.comments.votes.expect();
    model.action_picked(CommentAction::VoteUp);
    model.author_tapped(1);
    model.link_tapped("#c2");
    vote.send(Ok(GalleryCommentVote { vote: 1 })).unwrap();
    let reload = host.comments.loads.expect();
    pumped(&mut model).await;
    reload.send(Ok(page_of(&[1]))).unwrap();
    pumped(&mut model).await;
    assert_eq!(
        model.view().notice,
        Some(Notice::Voted(VoteFeedback::VotedUp))
    );
}

#[tokio::test(start_paused = true)]
async fn an_author_lists_their_uploads() {
    let host = host(false);
    let mut model = model(&host);
    model.author_tapped(7);
    model.author_tapped(1);
    assert_eq!(
        model.pump(),
        [Command::Navigate {
            destination: crate::gallery_detail::list(1, -1, Some("b".to_owned())),
            single_top: false
        }]
    );
}

#[tokio::test(start_paused = true)]
async fn a_link_scrolls_to_a_comment_opens_the_reader_the_app_or_the_browser() {
    let host = host(false);
    let mut model = model(&host);
    model.link_tapped("#c2");
    assert_eq!(model.take_scroll(), Some(1));
    assert_eq!(model.take_scroll(), None);
    model.link_tapped("#c99");
    model.link_tapped("#cx");
    assert_eq!(model.take_scroll(), None);
    assert_eq!(model.pump(), [] as [_; 0]);

    model.link_tapped("https://e-hentai.org/s/0123456789/5-3");
    assert_eq!(model.pump(), [open_reader(&gallery(5), 2)]);

    model.link_tapped("https://e-hentai.org/s/0123456789/9-3");
    model.link_tapped("https://example.org/x");
    let commands = model.pump();
    assert!(matches!(
        &commands[0],
        Command::Navigate {
            destination: Target::Progress { gid: 9, .. },
            ..
        }
    ));
    assert!(matches!(
        &commands[1],
        Command::Platform { request: Platform::OpenUrl(url), .. } if url == "https://example.org/x"
    ));
}

#[tokio::test(start_paused = true)]
async fn a_screen_without_its_page_shows_nothing_and_fails_what_it_cannot_do() {
    let host = Host::new();
    let mut model = GalleryCommentsModel::new(&context(&host), 5, None);
    assert_eq!(model.comments(), [] as [_; 0]);
    model.set_draft("hello");
    model.send();
    assert!(matches!(model.view().notice, Some(Notice::PostFailed(_))));
    model.more();
    assert!(!model.view().loading_more);
    model.link_tapped("https://e-hentai.org/s/0123456789/5-3");
    assert!(!model.pump().iter().any(|command| matches!(
        command,
        Command::Navigate {
            destination: Target::Reader { .. },
            ..
        }
    )));
    model.action_picked(CommentAction::Copy);
}

#[tokio::test(start_paused = true)]
async fn a_screen_restored_before_its_page_shows_the_comments_once_the_page_is_cached() {
    let empty = Host::new();
    let saved = Saved::GalleryComments { commenting: true };
    let mut model = GalleryCommentsModel::new(&context(&empty), 5, Some(&saved));
    model.set_draft("hello");
    model.pump();
    assert_eq!(model.comments(), [] as [_; 0]);
    let held = model.row_changes().revision();

    let mut page = detail_page(5, previews(0, 2), 2);
    page.comments = comments(false);
    empty.details.cache(Arc::new(page));
    model.pump();
    assert_eq!(ids(&model), [1, 2, 3]);
    assert_eq!(model.row_changes().since(held), Since::All);
    let view = model.view();
    assert!(view.commenting);
    assert_eq!(view.draft, "hello");
}

#[tokio::test(start_paused = true)]
async fn a_comment_is_sent_while_more_comments_load_and_outlives_the_older_answer() {
    let host = host(true);
    let mut model = model(&host);
    let load = host.comments.loads.expect();
    model.more();
    model.reply();
    model.set_draft("hello");
    let post = host.comments.posts.expect();
    model.send();
    assert_eq!(host.comments.posted.lock().unwrap().len(), 1);
    post.send(Ok(page_of(&[1, 2, 3, 9]))).unwrap();
    pumped(&mut model).await;
    assert!(!model.view().loading_more);
    load.send(Ok(page_of(&[1, 2, 3]))).unwrap();
    pumped(&mut model).await;
    assert_eq!(ids(&model), [1, 2, 3, 9]);
    assert_eq!(model.view().notice, Some(Notice::Posted));
}

#[tokio::test(start_paused = true)]
async fn a_comment_is_offered_and_voted_while_more_comments_load() {
    let host = host(true);
    let mut model = model(&host);
    let load = host.comments.loads.expect();
    model.pull();
    model.comment_tapped(0);
    let vote = host.comments.votes.expect();
    model.action_picked(CommentAction::VoteUp);
    model.comment_tapped(0);
    model.action_picked(CommentAction::VoteDown);
    assert_eq!(*host.comments.voted.lock().unwrap(), [(1, true)]);

    // The load's answer arrives while a question is open, which stays.
    model.comment_tapped(0);
    model.action_picked(CommentAction::Block);
    load.send(Ok(page_of(&[1, 2]))).unwrap();
    pumped(&mut model).await;
    assert!(!model.view().refreshing);
    model.confirm();
    assert_eq!(*host.comments.filters.lock().unwrap(), ["a"]);

    let load = host.comments.loads.expect();
    model.more();
    let reload = host.comments.loads.expect();
    vote.send(Ok(GalleryCommentVote { vote: 1 })).unwrap();
    pumped(&mut model).await;
    assert!(model.view().loading_more);
    reload.send(Ok(page_of(&[1, 4]))).unwrap();
    pumped(&mut model).await;
    assert!(!model.view().loading_more);
    assert_eq!(
        model.view().notice,
        Some(Notice::Voted(VoteFeedback::VotedUp))
    );
    load.send(Ok(page_of(&[1]))).unwrap();
    pumped(&mut model).await;
    assert_eq!(ids(&model), [1, 4]);
}

#[tokio::test(start_paused = true)]
async fn a_post_during_the_reload_of_a_vote_reloads_again() {
    let host = host(false);
    let mut model = model(&host);
    model.comment_tapped(0);
    let vote = host.comments.votes.expect();
    model.action_picked(CommentAction::VoteUp);
    let older = host.comments.loads.expect();
    vote.send(Ok(GalleryCommentVote { vote: 1 })).unwrap();
    pumped(&mut model).await;

    model.set_draft("hello");
    let post = host.comments.posts.expect();
    model.send();
    let newer = host.comments.loads.expect();
    post.send(Ok(page_of(&[1, 2, 3, 9]))).unwrap();
    pumped(&mut model).await;
    older.send(Ok(page_of(&[1, 2, 3]))).unwrap();
    pumped(&mut model).await;
    assert_eq!(ids(&model), [1, 2, 3, 9]);
    newer.send(Ok(page_of(&[1, 2, 3, 9]))).unwrap();
    pumped(&mut model).await;
    assert_eq!(
        model.view().notice,
        Some(Notice::Voted(VoteFeedback::VotedUp))
    );
}

/// The rows a renderer holds after reading what changed since `held`.
fn patched(
    model: &GalleryCommentsModel,
    held: u64,
    rows: &[GalleryComment],
) -> Vec<GalleryComment> {
    let now = model.comments();
    match model.row_changes().since(held) {
        Since::Same => rows.to_vec(),
        Since::All => now.to_vec(),
        Since::Rows(indices) => {
            let mut rows = rows.to_vec();
            rows.truncate(now.len());
            for index in indices {
                match rows.get_mut(index) {
                    Some(row) => row.clone_from(&now[index]),
                    None => rows.push(now[index].clone()),
                }
            }
            rows
        }
    }
}

#[tokio::test(start_paused = true)]
async fn the_row_changes_bring_old_rows_up_to_date() {
    let host = host(true);
    let mut model = model(&host);
    let mut rows = patched(&model, 0, &[]);
    let mut held = model.row_changes().revision();

    model.reply();
    model.set_draft("hello");
    model.format_draft(0, 5, Format::Bold);
    model.composer_dismissed();
    assert_eq!(model.row_changes().since(held), Since::Same);

    model.comment_tapped(0);
    let vote = host.comments.votes.expect();
    model.action_picked(CommentAction::VoteUp);
    vote.send(Ok(GalleryCommentVote { vote: 1 })).unwrap();
    let reload = host.comments.loads.expect();
    pumped(&mut model).await;
    let mut voted = comments(false);
    voted.comments[0].voted_up = true;
    voted.comments.push(comment(4, "d"));
    reload.send(Ok(voted)).unwrap();
    pumped(&mut model).await;
    assert_eq!(model.row_changes().since(held), Since::Rows(vec![0, 3]));
    rows = patched(&model, held, &rows);
    assert_eq!(rows, model.comments());
    held = model.row_changes().revision();

    model.comment_tapped(0);
    model.action_picked(CommentAction::Block);
    model.confirm();
    assert_eq!(model.row_changes().since(held), Since::All);
    assert_eq!(patched(&model, held, &rows), model.comments());
}

#[tokio::test(start_paused = true)]
async fn a_link_no_browser_takes_says_so() {
    let host = host(false);
    let mut model = model(&host);
    model.link_tapped("https://example.org/x");
    let commands = model.pump();
    let [Command::Platform { tag, .. }] = commands[..] else {
        panic!("one request");
    };
    model.answered(tag, Answer::Failed(port::Error::NoHandler));
    assert_eq!(model.view().notice, Some(Notice::NoBrowser));
}

#[tokio::test(start_paused = true)]
async fn only_the_composer_survives_a_restart() {
    let host = host(false);
    let mut model = model(&host);
    assert_eq!(model.saved(), Saved::GalleryComments { commenting: false });
    model.reply();
    assert_eq!(model.saved(), Saved::GalleryComments { commenting: true });
    let saved = model.saved();
    let restored = GalleryCommentsModel::new(&context(&host), 5, Some(&saved));
    assert!(restored.view().commenting);
    let fresh = GalleryCommentsModel::new(&context(&host), 5, Some(&Saved::Blank));
    assert!(!fresh.view().commenting);
    model.answered(0, Answer::Done);
}
