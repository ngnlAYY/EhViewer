//! The gallery comments screen's model.
//!
//! [`GalleryCommentsModel`] shows the comments of the detail page the cache
//! holds and runs the effects the domain decides
//! (`ehviewer_screen_rules::gallery_comments`); the lists of what a comment
//! offers, the vote messages and the vote rows come from
//! `ehviewer_domain::gallery_actions`. Requests run in the entry's [`Scope`],
//! one [`Slot`] per kind. The comments the screen shows are written back to the
//! cached page.
//!
//! - **Composer.** The reply button opens it. The draft is text with styles
//!   (`ehviewer_domain::bbcode::StyledText`): the renderer's edits keep the
//!   styles on their characters and the text menu's formats style a
//!   selection. Sending posts the draft as `BBCode`, as an edit when a
//!   comment was loaded into it, and shows the comments the site answers
//!   with.
//! - **Comment actions.** A tapped comment offers copy, block, edit, the votes
//!   and the vote details; blocking asks for a confirmation first.
//! - **Loading.** The more button and a pull load every comment.
//! - **Links.** A link that anchors a listed comment scrolls to it
//!   ([`take_scroll`](GalleryCommentsModel::take_scroll)); one to a page of
//!   the gallery opens the reader;
//!   any other opens the screen of the application for it, else the browser.
//!
//! While a request or a dialog waits for an answer, the actions that start
//! another flow are ignored.

mod run;
mod text;
mod view;

use std::collections::VecDeque;
use std::sync::Arc;

use ehviewer_domain::bbcode::{Format, StyledText};
use ehviewer_domain::contracts::{
    GalleryComment, GalleryCommentVote, GalleryCommentsPage, GalleryDetailPage,
};
use ehviewer_domain::gallery_actions::{
    Anchor, CommentAction, CommentFacts, Direction, comment_anchor, comment_menu,
};
use ehviewer_screen_rules::gallery_comments::{Action, Effect, Link, update};

pub use view::{Dialog, Notice, Padding, View, Voter};

use crate::env::{Comments, Details, Failure};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::scope::{Scope, Slot};
use crate::view::Changes;

enum Message {
    Posted(Result<GalleryCommentsPage, Failure>),
    Voted(Result<GalleryCommentVote, Failure>),
    Reloaded(Result<GalleryCommentsPage, Failure>),
}

/// What the request in flight reports.
#[derive(Clone, Copy, Eq, PartialEq)]
enum Waiting {
    Nothing,
    Post { editing: bool },
    Vote,
    ReloadAfterVote,
    Reload,
    Dialog,
}

/// What the effects of the running action act on.
#[derive(Default)]
struct Flow {
    comment: Option<GalleryComment>,
    comments: Option<GalleryCommentsPage>,
    error: Option<Failure>,
    up: bool,
    vote: i32,
    index: usize,
    url: String,
}

/// The comment being written.
#[derive(Default)]
struct Draft {
    text: StyledText,
    editing: Option<i64>,
}

#[derive(Default)]
struct Slots {
    posts: Slot,
    votes: Slot,
    loads: Slot,
}

/// The model of a gallery's comments screen.
pub struct GalleryCommentsModel {
    details: Arc<dyn Details>,
    comments: Arc<dyn Comments>,
    gallery_id: i64,
    page: Option<GalleryDetailPage>,
    list: GalleryCommentsPage,
    draft: Draft,
    commenting: bool,
    loading_more: bool,
    refreshing: bool,
    flow: Flow,
    queue: VecDeque<Effect>,
    waiting: Waiting,
    scope: Scope<Message>,
    slots: Slots,
    dialog: Option<Dialog>,
    notice: Option<Notice>,
    scroll: Option<usize>,
    commands: Vec<Command>,
    changes: Changes,
}

impl GalleryCommentsModel {
    /// The screen of the gallery `gallery_id`, which shows the comments of the
    /// page the cache holds; `saved` says whether the composer was open.
    #[must_use]
    pub fn new(context: &Context, gallery_id: i64, saved: Option<&Saved>) -> Self {
        let details = context.env.details();
        let page = details.cached(gallery_id);
        Self {
            list: page
                .as_ref()
                .map(|page| page.comments.clone())
                .unwrap_or_default(),
            page,
            comments: context.env.comments(),
            details,
            gallery_id,
            draft: Draft::default(),
            commenting: matches!(saved, Some(Saved::GalleryComments { commenting: true })),
            loading_more: false,
            refreshing: false,
            flow: Flow::default(),
            queue: VecDeque::new(),
            waiting: Waiting::Nothing,
            scope: Scope::new(context.env.handle()),
            slots: Slots::default(),
            dialog: None,
            notice: None,
            scroll: None,
            commands: Vec::new(),
            changes: context.changes.clone(),
        }
    }

    /// What the screen shows.
    #[must_use]
    pub fn view(&self) -> View {
        self.build_view(true)
    }

    /// Screen metadata without cloning `comments` (callers read [`Self::comments`]).
    #[must_use]
    pub fn meta_view(&self) -> View {
        self.build_view(false)
    }

    /// The loaded comments.
    #[must_use]
    pub fn comments(&self) -> &[GalleryComment] {
        &self.list.comments
    }

    fn build_view(&self, include_comments: bool) -> View {
        let signed_in = self.details.signed_in();
        let looks = update(Action::ScreenShown {
            signed_in,
            commenting: self.commenting,
            has_more: self.list.has_more,
        });
        View {
            comments: if include_comments {
                self.list.comments.clone()
            } else {
                Vec::new()
            },
            has_more: self.list.has_more,
            offer_reply: looks.contains(&Effect::OfferReply),
            padding: if looks.contains(&Effect::PadForComposer) {
                Padding::Composer
            } else if looks.contains(&Effect::PadMinimum) {
                Padding::Minimum
            } else {
                Padding::None
            },
            commenting: self.commenting,
            draft: self.draft.text.text().to_owned(),
            draft_spans: self.draft.text.spans(),
            editing: self.draft.editing.is_some(),
            loading_more: self.loading_more,
            refreshing: self.refreshing,
            dialog: self.dialog.clone(),
            notice: self.notice.clone(),
        }
    }

    /// The index of the comment the list scrolls to, once.
    pub fn take_scroll(&mut self) -> Option<usize> {
        self.scroll.take()
    }

    /// The renderer's draft text is now `text`; the draft keeps its styles
    /// on the characters they style.
    pub fn set_draft(&mut self, text: &str) {
        self.draft.text.edit(text);
        self.changes.bump();
    }

    /// The draft.
    #[must_use]
    pub fn draft(&self) -> &StyledText {
        &self.draft.text
    }

    /// The text menu's `format` was picked for the draft's bytes
    /// `start..end`.
    pub fn format_draft(&mut self, start: usize, end: usize, format: Format) {
        self.draft.text.format(start, end, format);
        self.changes.bump();
    }

    /// The reply button.
    pub fn reply(&mut self) {
        self.act(Action::ReplyTapped {
            editing: self.draft.editing.is_some(),
        });
    }

    /// Back was pressed: closes the open composer.
    pub fn composer_dismissed(&mut self) {
        if self.commenting {
            self.act(Action::ComposerDismissed);
        }
    }

    /// The send button.
    pub fn send(&mut self) {
        self.start(None, Action::SendTapped);
    }

    /// The comment at `index` was tapped: offers its actions.
    pub fn comment_tapped(&mut self, index: usize) {
        let comment = self.list.comments.get(index).cloned();
        if comment.is_some() {
            self.start(comment, Action::CommentTapped);
        }
    }

    /// The action picked in the shown list of actions.
    pub fn action_picked(&mut self, action: CommentAction) {
        let Some(Dialog::Actions(actions)) = &self.dialog else {
            return;
        };
        if !actions.contains(&action) {
            return;
        }
        self.dialog = None;
        self.waiting = Waiting::Nothing;
        let named = self
            .flow
            .comment
            .as_ref()
            .is_some_and(|comment| comment.user.is_some());
        let picked = match action {
            CommentAction::Copy => Action::CopyPicked,
            CommentAction::Block => Action::BlockPicked { named },
            CommentAction::Edit => Action::EditPicked,
            CommentAction::VoteUp | CommentAction::CancelVoteUp => {
                self.flow.up = true;
                Action::VotePicked
            }
            CommentAction::VoteDown | CommentAction::CancelVoteDown => {
                self.flow.up = false;
                Action::VotePicked
            }
            CommentAction::VoteStatus => Action::VoteStatusPicked,
        };
        self.act(picked);
    }

    /// The confirm button of the shown dialog.
    pub fn confirm(&mut self) {
        if matches!(self.dialog, Some(Dialog::ConfirmBlock { .. })) {
            self.dialog = None;
            self.waiting = Waiting::Nothing;
            self.advance();
            self.changes.bump();
        }
    }

    /// The shown dialog was dismissed; what it waited for does not go on.
    pub fn dismiss_dialog(&mut self) {
        if self.dialog.take().is_some() && self.waiting == Waiting::Dialog {
            self.waiting = Waiting::Nothing;
            self.queue.clear();
        }
        self.changes.bump();
    }

    /// The message was read.
    pub fn dismiss_notice(&mut self) {
        self.notice = None;
        self.changes.bump();
    }

    /// The more button: loads every comment.
    pub fn more(&mut self) {
        self.start(None, Action::MoreTapped);
    }

    /// The list was pulled down: loads every comment.
    pub fn pull(&mut self) {
        self.start(None, Action::Pulled);
    }

    /// The author of the comment at `index` was tapped: lists their uploads.
    pub fn author_tapped(&mut self, index: usize) {
        self.flow = Flow {
            comment: self.list.comments.get(index).cloned(),
            ..Flow::default()
        };
        if self.flow.comment.is_some() {
            self.act(Action::AuthorTapped);
        }
    }

    /// `url` was tapped in a comment.
    pub fn link_tapped(&mut self, url: &str) {
        let ids: Vec<i64> = self
            .list
            .comments
            .iter()
            .map(|comment| comment.id)
            .collect();
        let mut flow = Flow {
            url: url.to_owned(),
            ..Flow::default()
        };
        let link = match comment_anchor(url, &ids) {
            Anchor::NotAnchor => Link::Other,
            Anchor::Missing => Link::Anchor { found: false },
            Anchor::Index(index) => {
                flow.index = index;
                Link::Anchor { found: true }
            }
        };
        self.flow = flow;
        self.act(Action::LinkTapped(link));
    }

    /// Starts the flow of `action` on `comment` unless one waits.
    fn start(&mut self, comment: Option<GalleryComment>, action: Action) {
        if self.waiting != Waiting::Nothing {
            return;
        }
        self.flow = Flow {
            comment,
            ..Flow::default()
        };
        self.act(action);
    }

    fn act(&mut self, action: Action) {
        self.queue = update(action).into();
        self.advance();
        self.changes.bump();
    }

    /// The actions the shown comment offers.
    fn menu(&self) -> Vec<CommentAction> {
        self.flow.comment.as_ref().map_or_else(Vec::new, |comment| {
            comment_menu(CommentFacts {
                uploader: comment.uploader,
                editable: comment.editable,
                vote_up_able: comment.can_vote_up,
                vote_up_ed: comment.voted_up,
                vote_down_able: comment.can_vote_down,
                vote_down_ed: comment.voted_down,
                has_vote_state: comment
                    .vote_state
                    .as_deref()
                    .is_some_and(|state| !state.is_empty()),
            })
        })
    }

    fn direction(&self) -> Direction {
        if self.flow.up {
            Direction::Up
        } else {
            Direction::Down
        }
    }

    /// Shows `list` and writes it back to the cached page.
    fn show(&mut self, list: GalleryCommentsPage) {
        if let Some(mut page) = self.details.cached(self.gallery_id) {
            page.comments = list.clone();
            self.details.cache(page);
        }
        self.list = list;
    }

    fn deliver(&mut self, message: Message) {
        let waiting = std::mem::replace(&mut self.waiting, Waiting::Nothing);
        match (message, waiting) {
            (Message::Posted(result), Waiting::Post { editing }) => {
                let failed = result.is_err();
                match result {
                    Ok(list) => self.flow.comments = Some(list),
                    Err(failure) => self.flow.error = Some(failure),
                }
                self.act(Action::CommentPosted { editing, failed });
            }
            (Message::Voted(result), Waiting::Vote) => {
                let failed = result.is_err();
                if let Ok(vote) = result {
                    self.flow.vote = vote.vote;
                }
                self.act(Action::VoteCast { failed });
            }
            (Message::Reloaded(result), Waiting::ReloadAfterVote) => {
                let failed = result.is_err();
                if let Ok(list) = result {
                    self.show(list);
                }
                self.act(Action::VoteReloaded { failed });
            }
            (Message::Reloaded(result), Waiting::Reload) => {
                if let Ok(list) = result {
                    self.show(list);
                }
                self.advance();
            }
            _ => {}
        }
    }
}

impl Model for GalleryCommentsModel {
    fn saved(&self) -> Saved {
        Saved::GalleryComments {
            commenting: self.commenting,
        }
    }

    fn pump(&mut self) -> Vec<Command> {
        while let Some(message) = self.scope.try_next() {
            self.deliver(message);
            self.changes.bump();
        }
        std::mem::take(&mut self.commands)
    }

    fn answered(&mut self, _tag: Tag, _answer: Answer) {}
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod text_tests;
