//! What the settings pages with notices share: the stored settings, what they
//! tell the user and the inputs of their rows.

use std::collections::VecDeque;
use std::sync::Arc;

use super::rows::Id;
use super::store;
use crate::base::no_browser;
use crate::env::{Configuration, Failure};
use crate::navigator::{Answer, Context};
use crate::view::Changes;

/// The messages a page has not shown yet: one, which a newer one replaces
/// ([`Option`]), or a queue of them ([`VecDeque`]).
pub trait Notices: Default {
    /// Takes the message of `failure`.
    fn failed(&mut self, failure: Failure);

    /// The shown message was read.
    fn read(&mut self);
}

impl<N: From<Failure>> Notices for Option<N> {
    fn failed(&mut self, failure: Failure) {
        *self = Some(failure.into());
    }

    fn read(&mut self) {
        *self = None;
    }
}

impl<N: From<Failure>> Notices for VecDeque<N> {
    fn failed(&mut self, failure: Failure) {
        self.push_back(failure.into());
    }

    fn read(&mut self) {
        self.pop_front();
    }
}

/// The part of a settings page beside its work: its settings and its notices
/// `N`.
pub struct PageBase<N> {
    changes: Changes,
    pub(super) config: Arc<dyn Configuration>,
    pub(super) notices: N,
}

impl<N: Notices> PageBase<N> {
    pub(super) fn new(context: &Context) -> Self {
        Self {
            changes: context.changes.clone(),
            config: context.env.configuration(),
            notices: N::default(),
        }
    }

    /// Records how storing a value ended.
    pub(super) fn stored(&mut self, result: Result<(), Failure>) {
        if let Err(failure) = result {
            self.notices.failed(failure);
        }
        self.changes.bump();
    }

    pub(super) fn set_switch(&mut self, id: Id, on: bool) {
        let stored = store::flip(&*self.config, id, on);
        self.stored(stored);
    }

    pub(super) fn choose(&mut self, id: Id, value: i32) {
        let stored = store::choose(&*self.config, id, value);
        self.stored(stored);
    }

    pub(super) fn slide(&mut self, id: Id, value: i32) {
        let stored = store::slide(&*self.config, id, value).map(drop);
        self.stored(stored);
    }

    pub(super) fn dismiss_notice(&mut self) {
        self.notices.read();
        self.changes.bump();
    }

    /// Takes the answer of a request that opens a link: without a browser the
    /// page says so.
    pub(super) fn link_answered(&mut self, answer: &Answer) {
        if let Some(failure) = no_browser(answer) {
            self.notices.failed(failure);
            self.changes.bump();
        }
    }
}

/// The inputs of the rows of a settings page that store a value, and of its
/// message.
pub trait StoredRows {
    /// The page's messages.
    type Notices: Notices;

    /// The page's base.
    fn page(&mut self) -> &mut PageBase<Self::Notices>;

    /// A switch was set.
    fn set_switch(&mut self, id: Id, on: bool) {
        self.page().set_switch(id, on);
    }

    /// An entry of a choice was picked.
    fn choose(&mut self, id: Id, value: i32) {
        self.page().choose(id, value);
    }

    /// A slider was moved to `value`.
    fn slide(&mut self, id: Id, value: i32) {
        self.page().slide(id, value);
    }

    /// The message was read.
    fn dismiss_notice(&mut self) {
        self.page().dismiss_notice();
    }
}
