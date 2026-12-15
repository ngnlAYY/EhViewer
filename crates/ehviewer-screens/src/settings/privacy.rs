//! The privacy settings page: the lock, the secure screen and the search
//! history.

use std::sync::Arc;

use ehviewer_domain::screen::privacy::{Action, Effect, update};
use ehviewer_domain::settings::catalog;
use ehviewer_effects::port::Effects;

use super::rows::{Id, Kind, Row, Summary};
use super::store;
use crate::env::{Configuration, Failure};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::scope::{Scope, Slot};
use crate::view::Changes;

/// A dialog the page shows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Dialog {
    /// Asks whether to clear the recorded searches.
    ConfirmClear,
}

/// A message shown once.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Notice {
    /// The recorded searches were cleared.
    HistoryCleared,
    /// A step failed, with the reason.
    Failed(Failure),
}

/// What the page shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct View {
    /// The rows, top to bottom.
    pub rows: Vec<Row>,
    /// The dialog.
    pub dialog: Option<Dialog>,
    /// The message to show.
    pub notice: Option<Notice>,
}

/// The model of the privacy settings page.
pub struct PrivacyModel {
    config: Arc<dyn Configuration>,
    effects: Arc<dyn Effects>,
    scope: Scope<Result<(), Failure>>,
    slot: Slot,
    changes: Changes,
    dialog: Option<Dialog>,
    notice: Option<Notice>,
    announce_cleared: bool,
}

impl PrivacyModel {
    /// The page.
    #[must_use]
    pub fn new(context: &Context) -> Self {
        Self {
            config: context.env.configuration(),
            effects: context.env.effects(),
            scope: Scope::new(context.env.handle()),
            slot: Slot::default(),
            changes: context.changes.clone(),
            dialog: None,
            notice: None,
            announce_cleared: false,
        }
    }

    /// What the page shows.
    #[must_use]
    pub fn view(&self) -> View {
        let supported = self.effects.authentication_supported();
        let mut rows = vec![store::row(&*self.config, Id::Security).enabled(supported)];
        if self.config.flag(catalog::SECURITY) {
            let mut delay = store::row(&*self.config, Id::SecurityDelay).enabled(supported);
            delay.summary = match self.config.number(catalog::SECURITY_DELAY) {
                0 => Summary::Immediately,
                minutes => Summary::Number(minutes),
            };
            rows.push(delay);
        }
        rows.push(store::row(&*self.config, Id::EnabledSecurity).with(Summary::Fixed));
        rows.push(Row::new(Id::ClearSearchHistory, Kind::Action).with(Summary::Fixed));
        View {
            rows,
            dialog: self.dialog,
            notice: self.notice.clone(),
        }
    }

    /// The clear search history row was tapped.
    pub fn tap(&mut self, id: Id) {
        if id == Id::ClearSearchHistory {
            self.act(Action::ClearTapped);
        }
    }

    /// A switch was set.
    pub fn set_switch(&mut self, id: Id, on: bool) {
        let stored = store::flip(&*self.config, id, on);
        self.stored(stored);
    }

    /// The lock delay slider was moved to `value`.
    pub fn slide(&mut self, id: Id, value: i32) {
        let stored = store::slide(&*self.config, id, value).map(drop);
        self.stored(stored);
    }

    /// The dialog's confirm button.
    pub fn confirm_clear(&mut self) {
        if self.dialog.take().is_some() {
            self.act(Action::ClearConfirmed);
        }
    }

    /// The dialog was dismissed.
    pub fn dismiss(&mut self) {
        self.dialog = None;
        self.changes.bump();
    }

    /// The message was read.
    pub fn dismiss_notice(&mut self) {
        self.notice = None;
        self.changes.bump();
    }

    fn stored(&mut self, result: Result<(), Failure>) {
        if let Err(failure) = result {
            self.notice = Some(Notice::Failed(failure));
        }
        self.changes.bump();
    }

    fn act(&mut self, action: Action) {
        for effect in update(action) {
            match effect {
                Effect::ConfirmClear => self.dialog = Some(Dialog::ConfirmClear),
                Effect::ClearHistory => {
                    let work = self.config.clear_search_history();
                    self.scope.spawn(&self.slot, work);
                }
                Effect::ShowCleared => self.announce_cleared = true,
            }
        }
        self.changes.bump();
    }
}

impl Model for PrivacyModel {
    fn saved(&self) -> Saved {
        Saved::Blank
    }

    fn pump(&mut self) -> Vec<Command> {
        while let Some(result) = self.scope.try_next() {
            self.notice = Some(match result {
                Ok(()) if self.announce_cleared => Notice::HistoryCleared,
                Ok(()) => continue,
                Err(failure) => Notice::Failed(failure),
            });
            self.announce_cleared = false;
            self.changes.bump();
        }
        Vec::new()
    }

    fn answered(&mut self, _tag: Tag, _answer: Answer) {}
}
