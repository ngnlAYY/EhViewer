//! The gallery comments screen's model.
//!
//! [`GalleryCommentsModel`] shows the comments of the detail page the cache
//! holds and runs the effects the domain decides
//! (`ehviewer_screen_rules::gallery_comments`); the lists of what a comment
//! offers, the vote messages and the vote rows come from
//! `ehviewer_domain::gallery_actions`. Requests run in the entry's
//! [`Scope`](crate::scope::Scope), one [`Slot`] per kind. The comments the screen shows are written back to the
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
//! another flow are ignored. The reply button, closing the composer and
//! tapping an author or a link are done at once and leave the waiting flow to
//! go on.

mod run;
mod text;
mod view;

use std::collections::VecDeque;
use std::sync::Arc;

use ehviewer_domain::bbcode::{Format, StyledText};
use ehviewer_domain::contracts::{
    GalleryComment, GalleryCommentVote, GalleryCommentsPage, GalleryDetailPage,
};
use ehviewer_domain::gallery_actions::{Anchor, CommentAction, comment_anchor};
use ehviewer_effects::port;
use ehviewer_screen_rules::gallery_comments::{Action, Effect, Link, update};

pub use view::{Dialog, Notice, Padding, View, Voter};

use crate::base::Base;
use crate::env::{Comments, Details, Failure};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::scope::Slot;
use crate::view::RowChanges;

/// The comments of a screen without a cached page.
const NO_COMMENTS: &GalleryCommentsPage = &GalleryCommentsPage {
    comments: Vec::new(),
    has_more: false,
};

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
    /// The cached page, which holds the shown comments.
    page: Option<Arc<GalleryDetailPage>>,
    rows: RowChanges,
    draft: Draft,
    commenting: bool,
    loading_more: bool,
    refreshing: bool,
    flow: Flow,
    queue: VecDeque<Effect>,
    waiting: Waiting,
    base: Base<Message>,
    slots: Slots,
    dialog: Option<Dialog>,
    notice: Option<Notice>,
    scroll: Option<usize>,
    /// The tag of the link the browser was asked to open.
    browsing: Option<Tag>,
}

impl GalleryCommentsModel {
    /// The screen of the gallery `gallery_id`, which shows the comments of the
    /// page the cache holds; `saved` says whether the composer was open.
    #[must_use]
    pub fn new(context: &Context, gallery_id: i64, saved: Option<&Saved>) -> Self {
        let details = context.env.details();
        let page = details.cached(gallery_id);
        let mut rows = RowChanges::default();
        rows.replaced(page.as_ref().map_or(0, |page| page.comments.comments.len()));
        Self {
            page,
            rows,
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
            base: Base::new(context),
            slots: Slots::default(),
            dialog: None,
            notice: None,
            scroll: None,
            browsing: None,
        }
    }

    /// What the screen shows beside the [`comments`](Self::comments).
    #[must_use]
    pub fn view(&self) -> View {
        let has_more = self.list().has_more;
        let looks = update(Action::ScreenShown {
            signed_in: self.details.signed_in(),
            commenting: self.commenting,
            has_more,
        });
        View {
            has_more,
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

    /// The loaded comments.
    #[must_use]
    pub fn comments(&self) -> &[GalleryComment] {
        &self.list().comments
    }

    /// Which of the [`comments`](Self::comments) changed. A keystroke in the
    /// draft, the composer and the dialogs mark none.
    #[must_use]
    pub const fn row_changes(&self) -> &RowChanges {
        &self.rows
    }

    fn list(&self) -> &GalleryCommentsPage {
        self.page
            .as_deref()
            .map_or(NO_COMMENTS, |page| &page.comments)
    }

    /// The index of the comment the list scrolls to, once.
    pub fn take_scroll(&mut self) -> Option<usize> {
        self.scroll.take()
    }

    /// The renderer's draft text is now `text`; the draft keeps its styles
    /// on the characters they style.
    pub fn set_draft(&mut self, text: &str) {
        self.draft.text.edit(text);
        self.base.bump();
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
        self.base.bump();
    }

    /// The reply button.
    pub fn reply(&mut self) {
        let editing = self.draft.editing.is_some();
        self.aside(Flow::default(), Action::ReplyTapped { editing });
    }

    /// Back was pressed: closes the open composer.
    pub fn composer_dismissed(&mut self) {
        if self.commenting {
            self.aside(Flow::default(), Action::ComposerDismissed);
        }
    }

    /// The send button.
    pub fn send(&mut self) {
        self.start(None, Action::SendTapped);
    }

    /// The comment at `index` was tapped: offers its actions.
    pub fn comment_tapped(&mut self, index: usize) {
        let comment = self.comments().get(index).cloned();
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
            self.base.bump();
        }
    }

    /// The shown dialog was dismissed; what it waited for does not go on.
    pub fn dismiss_dialog(&mut self) {
        if self.dialog.take().is_some() && self.waiting == Waiting::Dialog {
            self.waiting = Waiting::Nothing;
            self.queue.clear();
        }
        self.base.bump();
    }

    /// The message was read.
    pub fn dismiss_notice(&mut self) {
        self.notice = None;
        self.base.bump();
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
        let flow = Flow {
            comment: self.comments().get(index).cloned(),
            ..Flow::default()
        };
        if flow.comment.is_some() {
            self.aside(flow, Action::AuthorTapped);
        }
    }

    /// `url` was tapped in a comment.
    pub fn link_tapped(&mut self, url: &str) {
        let ids: Vec<i64> = self.comments().iter().map(|comment| comment.id).collect();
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
        self.aside(flow, Action::LinkTapped(link));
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

    /// Runs `action`, whose effects never wait, beside the flow that may be
    /// waiting: its queued effects and what they act on stay.
    fn aside(&mut self, flow: Flow, action: Action) {
        let queue = std::mem::take(&mut self.queue);
        let held = std::mem::replace(&mut self.flow, flow);
        self.act(action);
        self.queue = queue;
        self.flow = held;
    }

    fn act(&mut self, action: Action) {
        self.queue = update(action).into();
        self.advance();
        self.base.bump();
    }

    /// Shows `list`, marking the comments it changes, and writes it back to
    /// the cached page.
    fn show(&mut self, list: GalleryCommentsPage) {
        mark(&mut self.rows, self.page.as_deref(), &list.comments);
        if let Some(mut cached) = self.details.cached(self.gallery_id) {
            Arc::make_mut(&mut cached).comments = list;
            self.details.cache(Arc::clone(&cached));
            self.page = Some(cached);
        } else if let Some(page) = &mut self.page {
            Arc::make_mut(page).comments = list;
        }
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
                    // A reload reads every time anew.
                    self.rows.changed_all();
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
        while let Some(message) = self.base.message() {
            self.deliver(message);
            self.base.bump();
        }
        self.base.take_commands()
    }

    fn answered(&mut self, tag: Tag, answer: Answer) {
        if self.browsing != Some(tag) {
            return;
        }
        self.browsing = None;
        if answer == Answer::Failed(port::Error::NoHandler) {
            self.notice = Some(Notice::NoBrowser);
            self.base.bump();
        }
    }

    fn on_resume(&mut self) {
        // The times of the comments read relative to now.
        self.rows.changed_all();
        self.base.bump();
    }
}

/// Marks the rows `new` changes among the comments of `page`.
fn mark(rows: &mut RowChanges, page: Option<&GalleryDetailPage>, new: &[GalleryComment]) {
    let old = page.map_or(&[][..], |page| &page.comments.comments);
    if new.len() < old.len() || old.iter().zip(new).any(|(old, new)| old.id != new.id) {
        rows.replaced(new.len());
        return;
    }
    for (index, (old, new)) in old.iter().zip(new).enumerate() {
        if old != new {
            rows.changed(index);
        }
    }
    if new.len() > old.len() {
        rows.grown(new.len());
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod text_tests;
