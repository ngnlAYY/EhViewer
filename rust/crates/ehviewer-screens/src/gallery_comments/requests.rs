//! The requests out and the flows that go on when they answer.

use std::collections::VecDeque;

use ehviewer_domain::contracts::GalleryCommentsPage;
use ehviewer_screen_rules::gallery_comments::{Action, Effect};

use super::{Flow, GalleryCommentsModel, Message};
use crate::env::Failure;

/// A flow set aside until its request answers.
struct Held {
    flow: Flow,
    queue: VecDeque<Effect>,
}

/// A vote until its reload has answered.
struct Voting {
    held: Held,
    reloading: bool,
}

/// The flows of the requests out, at most one of each kind.
#[derive(Default)]
pub(super) struct Requests {
    /// With whether the post is an edit.
    post: Option<(bool, Held)>,
    vote: Option<Voting>,
    load: Option<Held>,
}

impl Requests {
    pub(super) const fn posting(&self) -> bool {
        self.post.is_some()
    }

    pub(super) const fn voting(&self) -> bool {
        self.vote.is_some()
    }

    pub(super) const fn loading(&self) -> bool {
        self.load.is_some()
    }
}

impl GalleryCommentsModel {
    fn hold(&mut self) -> Held {
        Held {
            flow: std::mem::take(&mut self.flow),
            queue: std::mem::take(&mut self.queue),
        }
    }

    pub(super) fn await_post(&mut self, editing: bool) {
        self.requests.post = Some((editing, self.hold()));
    }

    pub(super) fn await_vote(&mut self) {
        self.requests.vote = Some(Voting {
            held: self.hold(),
            reloading: false,
        });
    }

    pub(super) fn await_vote_reload(&mut self) {
        self.requests.vote = Some(Voting {
            held: self.hold(),
            reloading: true,
        });
    }

    pub(super) fn await_load(&mut self) {
        self.requests.load = Some(self.hold());
    }

    /// Goes on with the flow of the request `message` answers.
    pub(super) fn deliver(&mut self, message: Message) {
        match message {
            Message::Posted(result) => {
                if let Some((editing, held)) = self.requests.post.take() {
                    self.posted(editing, held.flow, result);
                }
            }
            Message::Voted(result) => {
                if let Some(Voting { held, .. }) = self.requests.vote.take() {
                    let failed = result.is_err();
                    let mut flow = held.flow;
                    if let Ok(vote) = result {
                        flow.vote = vote.vote;
                    }
                    self.aside(flow, Action::VoteCast { failed });
                }
            }
            Message::VoteReloaded(result) => {
                if let Some(Voting { held, .. }) = self.requests.vote.take() {
                    let failed = result.is_err();
                    self.beside(held.flow, |model| {
                        if let Ok(list) = result {
                            model.drop_load();
                            model.show(list);
                        }
                        model.act(Action::VoteReloaded { failed });
                    });
                }
            }
            Message::Reloaded(result) => {
                if let Some(held) = self.requests.load.take() {
                    if let Ok(list) = result {
                        self.show(list);
                        // A reload reads every time anew.
                        self.rows.changed_all();
                    }
                    self.go_on(held);
                }
            }
        }
    }

    fn posted(
        &mut self,
        editing: bool,
        mut flow: Flow,
        result: Result<GalleryCommentsPage, Failure>,
    ) {
        let failed = result.is_err();
        match result {
            Ok(list) => flow.comments = Some(list),
            Err(failure) => flow.error = Some(failure),
        }
        if !failed {
            self.drop_load();
            self.reload_vote_again();
        }
        self.aside(flow, Action::CommentPosted { editing, failed });
    }

    /// Runs the effects left after a load.
    fn go_on(&mut self, held: Held) {
        self.beside(held.flow, |model| {
            model.queue = held.queue;
            model.advance();
        });
    }

    /// Gives up the load out, whose answer is older than the list to show,
    /// and ends its indicator.
    fn drop_load(&mut self) {
        if let Some(held) = self.requests.load.take() {
            self.slots.loads.invalidate();
            self.go_on(held);
        }
    }

    /// Asks again for the reload of a vote, whose answer may lack the posted
    /// comment.
    fn reload_vote_again(&mut self) {
        if let Some(Voting { held, .. }) = self.requests.vote.take_if(|vote| vote.reloading) {
            self.beside(held.flow, |model| {
                model.queue = VecDeque::from([Effect::ReloadAfterVote]);
                model.advance();
            });
        }
    }
}
