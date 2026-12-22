//! The effects the domain decides for the comments screen.

use ehviewer_domain::bbcode::StyledText;
use ehviewer_domain::destination::{Links as _, url_destination};
use ehviewer_domain::gallery_actions::{
    CommentAction, CommentFacts, Direction, comment_menu, vote_feedback, vote_status,
};
use ehviewer_effects::request::Request as Platform;
use ehviewer_net::gallery::site_links::SiteLinks;
use ehviewer_screen_rules::gallery_comments::{Action, Effect, update};

use super::view::{Dialog, Notice, Voter};
use super::{GalleryCommentsModel, Message, text};
use crate::env::Failure;
use crate::gallery_detail::{list, open_reader};
use crate::navigator::query::UPLOADER;

/// What an effect did to the queue.
enum Step {
    Go,
    Report(Action),
    Wait,
}

impl GalleryCommentsModel {
    /// Runs the queued effects in order until one waits; an effect that
    /// reports replaces the rest with the effects of its report.
    pub(super) fn advance(&mut self) {
        while let Some(effect) = self.queue.pop_front() {
            match self.step(effect) {
                Step::Go => {}
                Step::Report(action) => {
                    self.queue = update(action).into();
                }
                Step::Wait => return,
            }
        }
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

    fn step(&mut self, effect: Effect) -> Step {
        match effect {
            Effect::PostComment => self.post(),
            Effect::PickAction => {
                self.dialog = Some(Dialog::Actions(self.menu()));
                Step::Wait
            }
            Effect::ConfirmBlock => {
                self.dialog = self
                    .commenter()
                    .map(|commenter| Dialog::ConfirmBlock { commenter });
                Step::Wait
            }
            Effect::CastVote => self.cast_vote(),
            Effect::ReloadAfterVote => self.reload_after_vote(),
            Effect::ReloadAll => self.reload_all(),
            Effect::OpenInReader => self.open_in_reader(),
            Effect::OpenInApp => self.open_in_app(),
            other => {
                self.local(other);
                Step::Go
            }
        }
    }

    /// Runs an effect that changes the draft, the composer, the flags or the
    /// commands and never waits.
    fn local(&mut self, effect: Effect) {
        match effect {
            Effect::ClearDraft => {
                self.draft.text = StyledText::default();
                self.draft.editing = None;
            }
            Effect::OpenComposer => self.commenting = true,
            Effect::CloseComposer => self.commenting = false,
            Effect::ShowComments => {
                if let Some(list) = self.flow.comments.take() {
                    self.show(list);
                    // The posted answer reads every time anew.
                    self.rows.changed_all();
                }
            }
            Effect::CopyText => {
                if let Some(comment) = &self.flow.comment {
                    let text = text::plain(&comment.body_html);
                    self.base.ask(Platform::CopyText {
                        text,
                        sensitive: false,
                    });
                }
            }
            Effect::RememberFilter => {
                if let Some(commenter) = self.commenter()
                    && let Err(failure) = self.comments.filter_commenter(&commenter)
                {
                    log::error!("commenter filter: {failure}");
                }
            }
            Effect::HideCommenter => {
                if let Some(commenter) = self.commenter() {
                    let mut list = self.list().clone();
                    list.comments
                        .retain(|comment| comment.user.as_deref() != Some(commenter.as_str()));
                    self.show(list);
                }
            }
            Effect::LoadDraft => {
                if let Some(comment) = &self.flow.comment {
                    self.draft.text = text::styled(&comment.body_html);
                    self.draft.editing = Some(comment.id);
                }
            }
            Effect::ShowLoadingMore => self.loading_more = true,
            Effect::HideLoadingMore => self.loading_more = false,
            Effect::ShowRefreshing => self.refreshing = true,
            Effect::HideRefreshing => self.refreshing = false,
            Effect::ListUploads => {
                if let Some(user) = self.commenter() {
                    self.base.navigate(list(UPLOADER, -1, Some(user)));
                }
            }
            Effect::ScrollToComment => self.scroll = Some(self.flow.index),
            Effect::OpenInBrowser => {
                self.browsing = Some(self.base.ask(Platform::OpenUrl(self.flow.url.clone())));
            }
            other => self.say(other),
        }
    }

    /// Runs an effect that says something or shows the vote details.
    fn say(&mut self, effect: Effect) {
        self.notice = match effect {
            Effect::SayPosted => Some(Notice::Posted),
            Effect::SayEdited => Some(Notice::Edited),
            Effect::SayPostFailed => Some(Notice::PostFailed(self.take_error())),
            Effect::SayEditFailed => Some(Notice::EditFailed(self.take_error())),
            Effect::SayFilterAdded => Some(Notice::FilterAdded),
            Effect::SayVoted => Some(Notice::Voted(vote_feedback(
                self.direction(),
                self.flow.vote,
            ))),
            Effect::SayVoteFailed => Some(Notice::VoteFailed),
            Effect::ShowVoteStatus => {
                self.show_vote_status();
                return;
            }
            // The look is read from the state when the view is built; the
            // composer's focus leaves with the composer; the effects that
            // wait are run by `step`.
            _ => return,
        };
    }

    fn take_error(&mut self) -> Failure {
        self.flow.error.take().unwrap_or_else(|| Failure::new(""))
    }

    fn show_vote_status(&mut self) {
        let state = self
            .flow
            .comment
            .as_ref()
            .and_then(|comment| comment.vote_state.as_deref())
            .unwrap_or_default();
        self.dialog = Some(Dialog::VoteStatus(
            vote_status(state)
                .into_iter()
                .map(|row| Voter {
                    name: row.name.to_owned(),
                    vote: row.vote.to_owned(),
                })
                .collect(),
        ));
    }

    fn commenter(&self) -> Option<String> {
        self.flow
            .comment
            .as_ref()
            .and_then(|comment| comment.user.clone())
    }

    /// Posts the draft; the answer reports whether it went through.
    fn post(&mut self) -> Step {
        let editing = self.draft.editing;
        let Some(token) = self.token() else {
            self.flow.error = Some(Failure::new("the gallery is not loaded"));
            return Step::Report(Action::CommentPosted {
                editing: editing.is_some(),
                failed: true,
            });
        };
        let work = self
            .comments
            .post(self.gallery_id, token, self.draft.text.to_bbcode(), editing);
        self.base.spawn(
            &self.slots.posts,
            async move { Message::Posted(work.await) },
        );
        self.await_post(editing.is_some());
        Step::Wait
    }

    /// Casts the picked vote on the comment, unless a vote is out.
    fn cast_vote(&mut self) -> Step {
        if self.requests.voting() {
            return Step::Go;
        }
        let (Some(page), Some(comment)) = (self.page.clone(), self.flow.comment.as_ref()) else {
            return Step::Report(Action::VoteCast { failed: true });
        };
        let work = self.comments.vote(page, comment.id, self.flow.up);
        self.base
            .spawn(&self.slots.votes, async move { Message::Voted(work.await) });
        self.await_vote();
        Step::Wait
    }

    fn token(&self) -> Option<String> {
        self.page
            .as_ref()
            .map(|page| page.detail.gallery_info.token.clone())
    }

    /// Loads every comment for the vote that was cast.
    fn reload_after_vote(&mut self) -> Step {
        let Some(token) = self.token() else {
            return Step::Report(Action::VoteReloaded { failed: true });
        };
        let work = self.comments.load_all(self.gallery_id, token);
        self.base.spawn(&self.slots.vote_reloads, async move {
            Message::VoteReloaded(work.await)
        });
        self.await_vote_reload();
        Step::Wait
    }

    /// Loads every comment for the more button or a pull.
    fn reload_all(&mut self) -> Step {
        let Some(token) = self.token() else {
            return Step::Go;
        };
        let work = self.comments.load_all(self.gallery_id, token);
        self.base.spawn(
            &self.slots.loads,
            async move { Message::Reloaded(work.await) },
        );
        self.await_load();
        Step::Wait
    }

    /// Opens the reader at the link's page when it is one of this gallery's.
    fn open_in_reader(&mut self) -> Step {
        if let (Some(page), Some(link)) = (&self.page, SiteLinks.page(&self.flow.url, true))
            && link.gid == self.gallery_id
        {
            self.base
                .command(open_reader(&page.detail.gallery_info, link.page_index));
            return Step::Go;
        }
        Step::Report(Action::ReaderDeclined)
    }

    /// Opens the screen of the application for the link.
    fn open_in_app(&mut self) -> Step {
        match url_destination(&SiteLinks, &self.flow.url) {
            Some(destination) => {
                self.base.navigate(destination);
                Step::Go
            }
            None => Step::Report(Action::AppDeclined),
        }
    }
}
