//! The surface of the gallery comments screen.

mod body;
mod draft;
mod records;

use std::sync::Arc;

use ehviewer_domain::gallery_actions::CommentAction as DomainAction;
use ehviewer_domain::readable_time::{Local, TimeAgo, time_ago};
use ehviewer_i18n::{Arg, Catalog, Plural, Str};
use ehviewer_screens::gallery_comments::{Dialog, GalleryCommentsModel, Notice, Padding, View};

use ehviewer_data::clock::Clock;

use super::access::Access;
use super::shell::Shell;

pub use records::{
    BodyRun, CommentAction, CommentActionRow, CommentCard, CommentsDialog, CommentsPadding,
    CommentsSnapshot, DraftFormat, DraftSpan, DraftStyle, FormatEntry, VoterRow,
};

fn text(catalog: Catalog, key: Str) -> String {
    catalog.text(key).to_owned()
}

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
        TimeAgo::FromFuture => String::new(),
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

/// The cards of `comments` in the catalog's texts.
pub(super) fn cards(
    catalog: Catalog,
    clock: Option<&Arc<dyn Clock>>,
    comments: &[ehviewer_domain::contracts::GalleryComment],
) -> Vec<CommentCard> {
    let now_millis = clock.map_or(0, |clock| clock.now_millis());
    let offset_at =
        |millis: i64| clock.map_or(0, |clock| clock.utc_offset_seconds(millis.div_euclid(1000)));
    let now = Local {
        millis: now_millis,
        offset_seconds: offset_at(now_millis),
    };
    comments
        .iter()
        .map(|comment| {
            let user = comment.user.clone().unwrap_or_default();
            CommentCard {
                id: comment.id,
                user: if comment.uploader {
                    catalog
                        .format(Str::CommentUserUploader, &[Arg::Text(&user)])
                        .unwrap_or(user)
                } else {
                    user
                },
                time: ago(
                    catalog,
                    now,
                    comment.posted_at,
                    offset_at(comment.posted_at),
                ),
                body: body::runs(&comment.body_html),
                score: match comment.score {
                    _ if comment.id == 0 => String::new(),
                    0 => String::new(),
                    score if score > 0 => format!("+{score}"),
                    score => score.to_string(),
                },
                edited: if comment.last_edited_at == 0 {
                    String::new()
                } else {
                    let ago = ago(
                        catalog,
                        now,
                        comment.last_edited_at,
                        offset_at(comment.last_edited_at),
                    );
                    catalog
                        .format(Str::LastEdited, &[Arg::Text(&ago)])
                        .unwrap_or(ago)
                },
            }
        })
        .collect()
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
) -> CommentsSnapshot {
    let View {
        comments,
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
    CommentsSnapshot {
        comments: cards(catalog, clock, &comments),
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
    pub(super) const fn new(access: Access) -> Self {
        Self { access }
    }

    fn write<R>(&self, input: impl FnOnce(&mut GalleryCommentsModel) -> R) -> Option<R> {
        self.access.write(input)
    }
}

impl Shell {
    pub(super) fn comments_handle(&self, entry: u64) -> Arc<CommentsScreen> {
        Arc::new(CommentsScreen::new(self.access(entry)))
    }
}

#[uniffi::export]
impl CommentsScreen {
    /// The screen as it is now; `None` once the entry left the stack.
    #[must_use]
    pub fn snapshot(&self) -> Option<CommentsSnapshot> {
        let catalog = self.access.catalog();
        let clock = self.access.clock();
        self.access
            .read(|model: &GalleryCommentsModel| snapshot(model, catalog, clock.as_ref()))
    }

    /// The index of the comment the list scrolls to, once.
    pub fn take_scroll(&self) -> Option<u32> {
        self.write(GalleryCommentsModel::take_scroll)
            .flatten()
            .and_then(|index| u32::try_from(index).ok())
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
        let index = usize::try_from(index).unwrap_or(usize::MAX);
        self.write(|model| model.comment_tapped(index));
    }

    /// The commenter of the comment at `index` was tapped.
    pub fn author_tapped(&self, index: u32) {
        let index = usize::try_from(index).unwrap_or(usize::MAX);
        self.write(|model| model.author_tapped(index));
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
