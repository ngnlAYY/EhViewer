//! The surface of the gallery comments screen.

mod body;
mod draft;
mod records;

use std::sync::Arc;

use ehviewer_domain::contracts::GalleryComment;
use ehviewer_domain::gallery_actions::CommentAction as DomainAction;
use ehviewer_domain::readable_time::{Local, TimeAgo, time_ago};
use ehviewer_i18n::{Arg, Catalog, Plural, Str};
use ehviewer_screens::gallery_comments::{Dialog, GalleryCommentsModel, Notice, Padding, View};

use ehviewer_data::clock::Clock;

use super::access::{Access, narrow, text, widen};
use super::rows::Held;
use super::shell::Shell;

pub use records::{
    BodyRun, CommentAction, CommentActionRow, CommentCard, CommentsDialog, CommentsPadding,
    CommentsSnapshot, DraftFormat, DraftSpan, DraftStyle, FormatEntry, VoterRow,
};

/// How long ago `millis` was, in the catalog's language.
fn ago(catalog: Catalog, now: Local, millis: i64, offset: i32) -> String {
    let time = Local {
        millis,
        offset_seconds: offset,
    };
    let count = |plural: Plural, count: i64| {
        catalog
            .plural(
                plural,
                u64::try_from(count).unwrap_or(0),
                &[Arg::Int(count)],
            )
            .unwrap_or_default()
    };
    match time_ago(now, time) {
        TimeAgo::FromFuture => text(catalog, Str::FromTheFuture),
        TimeAgo::JustNow => text(catalog, Str::JustNow),
        TimeAgo::MinutesAgo(minutes) => count(Plural::SomeMinutesAgo, minutes),
        TimeAgo::HoursAgo(hours) => count(Plural::SomeHoursAgo, hours),
        TimeAgo::Yesterday => text(catalog, Str::Yesterday),
        TimeAgo::DaysAgo(days) => catalog
            .format(Str::SomeDaysAgo, &[Arg::Int(days)])
            .unwrap_or_default(),
        TimeAgo::Dated { date, with_year } => {
            date.display(with_year, catalog.locale().tag().starts_with("zh"))
        }
    }
}

/// Makes the cards of comments in the catalog's texts, dated from now.
pub(super) struct Cards<'a> {
    catalog: Catalog,
    clock: Option<&'a Arc<dyn Clock>>,
    now: Local,
}

impl<'a> Cards<'a> {
    pub(super) fn new(catalog: Catalog, clock: Option<&'a Arc<dyn Clock>>) -> Self {
        let millis = clock.map_or(0, |clock| clock.now_millis());
        Self {
            catalog,
            clock,
            now: Local {
                millis,
                offset_seconds: offset_at(clock, millis),
            },
        }
    }

    /// How long before now `millis` was.
    fn ago(&self, millis: i64) -> String {
        ago(
            self.catalog,
            self.now,
            millis,
            offset_at(self.clock, millis),
        )
    }

    /// The card of `comment` with its score and the time of its last edit.
    pub(super) fn full(&self, comment: &GalleryComment) -> CommentCard {
        CommentCard {
            score: match comment.score {
                _ if comment.id == 0 => String::new(),
                0 => String::new(),
                score if score > 0 => format!("+{score}"),
                score => score.to_string(),
            },
            edited: if comment.last_edited_at == 0 {
                String::new()
            } else {
                let ago = self.ago(comment.last_edited_at);
                self.catalog
                    .format(Str::LastEdited, &[Arg::Text(&ago)])
                    .unwrap_or(ago)
            },
            ..self.preview(comment)
        }
    }

    /// The card of `comment` without them, as the detail's preview shows it.
    pub(super) fn preview(&self, comment: &GalleryComment) -> CommentCard {
        let user = comment.user.as_deref().unwrap_or_default();
        CommentCard {
            id: comment.id,
            user: if comment.uploader {
                self.catalog
                    .format(Str::CommentUserUploader, &[Arg::Text(user)])
                    .unwrap_or_else(|_| user.to_owned())
            } else {
                user.to_owned()
            },
            time: self.ago(comment.posted_at),
            body: body::runs(&comment.body_html),
            score: String::new(),
            edited: String::new(),
        }
    }
}

/// The offset of local time from UTC at `millis`; zero without a clock.
fn offset_at(clock: Option<&Arc<dyn Clock>>, millis: i64) -> i32 {
    clock.map_or(0, |clock| clock.utc_offset_seconds(millis.div_euclid(1000)))
}

/// The text of a comment's or an event's markup.
pub(super) fn plain(html: &str) -> String {
    body::runs(html)
        .into_iter()
        .map(|run| match run {
            BodyRun::Text { text, .. } => text,
            BodyRun::Image { .. } => String::new(),
        })
        .collect::<String>()
        .trim()
        .to_owned()
}

/// The text a notice shows.
pub(super) fn notice(catalog: Catalog, notice: &Notice) -> String {
    use ehviewer_domain::gallery_actions::VoteFeedback;
    let with = |key: Str, failure: &ehviewer_screens::env::Failure| {
        format!("{}\n{}", catalog.text(key), failure.text(catalog))
    };
    match notice {
        Notice::Posted => text(catalog, Str::CommentSuccessfully),
        Notice::Edited => text(catalog, Str::EditCommentSuccessfully),
        Notice::PostFailed(failure) => with(Str::CommentFailed, failure),
        Notice::EditFailed(failure) => with(Str::EditCommentFailed, failure),
        Notice::FilterAdded => text(catalog, Str::FilterAdded),
        Notice::VoteFailed => text(catalog, Str::VoteFailed),
        Notice::NoBrowser => text(catalog, Str::NoBrowserInstalled),
        Notice::Voted(VoteFeedback::VotedUp) => text(catalog, Str::VoteUpSuccessfully),
        Notice::Voted(VoteFeedback::CancelledUp) => text(catalog, Str::CancelVoteUpSuccessfully),
        Notice::Voted(VoteFeedback::VotedDown) => text(catalog, Str::VoteDownSuccessfully),
        Notice::Voted(VoteFeedback::CancelledDown) => {
            text(catalog, Str::CancelVoteDownSuccessfully)
        }
    }
}

fn action_row(catalog: Catalog, action: DomainAction) -> CommentActionRow {
    let (action, key) = match action {
        DomainAction::Copy => (CommentAction::Copy, Str::CopyCommentText),
        DomainAction::Block => (CommentAction::Block, Str::BlockCommenter),
        DomainAction::Edit => (CommentAction::Edit, Str::EditComment),
        DomainAction::VoteUp => (CommentAction::VoteUp, Str::VoteUp),
        DomainAction::CancelVoteUp => (CommentAction::CancelVoteUp, Str::CancelVoteUp),
        DomainAction::VoteDown => (CommentAction::VoteDown, Str::VoteDown),
        DomainAction::CancelVoteDown => (CommentAction::CancelVoteDown, Str::CancelVoteDown),
        DomainAction::VoteStatus => (CommentAction::VoteStatus, Str::CheckVoteStatus),
    };
    CommentActionRow {
        action,
        label: text(catalog, key),
    }
}

fn snapshot(
    model: &GalleryCommentsModel,
    catalog: Catalog,
    clock: Option<&Arc<dyn Clock>>,
    held: Held,
) -> CommentsSnapshot {
    let View {
        has_more,
        offer_reply,
        padding,
        commenting,
        draft,
        loading_more,
        refreshing,
        dialog,
        notice: shown,
        ..
    } = model.view();
    let draft_spans = draft::styles(model.draft());
    let cards = Cards::new(catalog, clock);
    let comments = model.comments();
    let (patch, comments) = held.patch(model.row_changes(), comments.len(), |index| {
        cards.full(&comments[index])
    });
    CommentsSnapshot {
        comments,
        patch,
        has_more,
        more_text: text(catalog, Str::ClickMoreComments),
        offer_reply,
        padding: match padding {
            Padding::Composer => CommentsPadding::Composer,
            Padding::Minimum => CommentsPadding::Minimum,
            Padding::None => CommentsPadding::None,
        },
        commenting,
        draft,
        draft_spans,
        formats: draft::entries(catalog),
        loading_more,
        refreshing,
        dialog: dialog.map(|dialog| match dialog {
            Dialog::Actions(actions) => CommentsDialog::Actions {
                rows: actions
                    .into_iter()
                    .map(|action| action_row(catalog, action))
                    .collect(),
            },
            Dialog::ConfirmBlock { commenter } => CommentsDialog::ConfirmBlock {
                message: catalog
                    .format(Str::FilterTheCommenter, &[Arg::Text(&commenter)])
                    .unwrap_or(commenter),
            },
            Dialog::VoteStatus(voters) => CommentsDialog::VoteStatus {
                rows: voters
                    .into_iter()
                    .map(|voter| VoterRow {
                        name: voter.name,
                        vote: voter.vote,
                    })
                    .collect(),
            },
        }),
        notice: shown.map(|shown| notice(catalog, &shown)),
    }
}

/// The handle of the entry of a gallery's comments. The screen shows the
/// comments of the cached detail page, loads the rest on request and posts,
/// edits and votes.
#[derive(uniffi::Object)]
pub struct CommentsScreen {
    access: Access,
}

impl CommentsScreen {
    fn write<R>(&self, input: impl FnOnce(&mut GalleryCommentsModel) -> R) -> Option<R> {
        self.access.write(input)
    }
}

#[uniffi::export]
impl CommentsScreen {
    /// The handle of the comments at entry `entry` of `shell`'s stack.
    #[uniffi::constructor]
    #[must_use]
    pub fn open(shell: &Arc<Shell>, entry: u64) -> Arc<Self> {
        Arc::new(Self {
            access: shell.access(entry),
        })
    }

    /// The screen as it is now for a caller that holds the comments at
    /// revision `held`, 0 for none; `None` once the entry left the stack.
    #[must_use]
    pub fn snapshot(&self, held: u64) -> Option<CommentsSnapshot> {
        self.access.snapshot_rows(
            held,
            |model: &GalleryCommentsModel, catalog, clock, held| {
                snapshot(model, catalog, clock, held)
            },
        )
    }

    /// The index of the comment the list scrolls to, once.
    pub fn take_scroll(&self) -> Option<u32> {
        self.write(GalleryCommentsModel::take_scroll)
            .flatten()
            .map(narrow)
    }

    /// The renderer's draft text is now `text`; answers the draft's styles.
    #[must_use]
    pub fn set_draft(&self, text: &str) -> Vec<DraftSpan> {
        self.write(|model| {
            model.set_draft(text);
            draft::styles(model.draft())
        })
        .unwrap_or_default()
    }

    /// The text menu's `format` was picked for the draft's UTF-16 units
    /// `start..end`; answers the draft's styles.
    #[must_use]
    pub fn format_draft(&self, start: u32, end: u32, format: DraftFormat) -> Vec<DraftSpan> {
        self.write(|model| {
            let (start, end) = {
                let text = model.draft().text();
                (
                    draft::byte_offset(text, start),
                    draft::byte_offset(text, end),
                )
            };
            model.format_draft(start, end, draft::format(format));
            draft::styles(model.draft())
        })
        .unwrap_or_default()
    }

    /// The reply button.
    pub fn reply(&self) {
        self.write(GalleryCommentsModel::reply);
    }

    /// Back was pressed with the composer open.
    pub fn dismiss_composer(&self) {
        self.write(GalleryCommentsModel::composer_dismissed);
    }

    /// The send button.
    pub fn send(&self) {
        self.write(GalleryCommentsModel::send);
    }

    /// The comment at `index` was tapped.
    pub fn comment_tapped(&self, index: u32) {
        self.write(|model| model.comment_tapped(widen(index)));
    }

    /// The commenter of the comment at `index` was tapped.
    pub fn author_tapped(&self, index: u32) {
        self.write(|model| model.author_tapped(widen(index)));
    }

    /// An action of the comment's menu was picked.
    pub fn pick_action(&self, action: CommentAction) {
        let action = match action {
            CommentAction::Copy => DomainAction::Copy,
            CommentAction::Block => DomainAction::Block,
            CommentAction::Edit => DomainAction::Edit,
            CommentAction::VoteUp => DomainAction::VoteUp,
            CommentAction::CancelVoteUp => DomainAction::CancelVoteUp,
            CommentAction::VoteDown => DomainAction::VoteDown,
            CommentAction::CancelVoteDown => DomainAction::CancelVoteDown,
            CommentAction::VoteStatus => DomainAction::VoteStatus,
        };
        self.write(|model| model.action_picked(action));
    }

    /// The confirm button of the dialog.
    pub fn confirm(&self) {
        self.write(GalleryCommentsModel::confirm);
    }

    /// The dialog was dismissed.
    pub fn dismiss_dialog(&self) {
        self.write(GalleryCommentsModel::dismiss_dialog);
    }

    /// The message was shown.
    pub fn dismiss_notice(&self) {
        self.write(GalleryCommentsModel::dismiss_notice);
    }

    /// The more button: loads every comment.
    pub fn more(&self) {
        self.write(GalleryCommentsModel::more);
    }

    /// The list was pulled down: loads every comment.
    pub fn pull(&self) {
        self.write(GalleryCommentsModel::pull);
    }

    /// A link in a comment was tapped.
    pub fn link_tapped(&self, url: &str) {
        self.write(|model| model.link_tapped(url));
    }
}

#[cfg(test)]
mod body_tests;
#[cfg(test)]
mod tests;
