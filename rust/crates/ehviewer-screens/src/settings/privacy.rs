//! The privacy settings page: the lock, the secure screen and the search
//! history.

use std::sync::Arc;

use ehviewer_domain::settings::catalog;
use ehviewer_effects::port::Effects;
use ehviewer_screen_rules::privacy::{Action, Effect, update};

use super::page::{PageBase, StoredRows};
use super::rows::{Id, Kind, Row, Summary};
use super::store;
use crate::base::Base;
use crate::env::Failure;
use crate::navigator::{Command, Context, Model, Saved};
use crate::scope::Slot;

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

impl From<Failure> for Notice {
    fn from(failure: Failure) -> Self {
        Self::Failed(failure)
    }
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
    base: Base<Result<(), Failure>>,
    page: PageBase<Option<Notice>>,
    effects: Arc<dyn Effects>,
    slot: Slot,
    dialog: Option<Dialog>,
    announce_cleared: bool,
}

impl PrivacyModel {
    /// The page.
    #[must_use]
    pub fn new(context: &Context) -> Self {
        Self {
            base: Base::new(context),
            page: PageBase::new(context),
            effects: context.env.effects(),
            slot: Slot::default(),
            dialog: None,
            announce_cleared: false,
        }
    }

    /// What the page shows.
    #[must_use]
    pub fn view(&self) -> View {
        let supported = self.effects.authentication_supported() == Some(true);
        let config = &*self.page.config;
        let mut rows = vec![store::row(config, Id::Security).enabled(supported)];
        if config.flag(catalog::SECURITY) {
            let mut delay = store::row(config, Id::SecurityDelay).enabled(supported);
            delay.summary = match config.number(catalog::SECURITY_DELAY) {
                0 => Summary::Immediately,
                minutes => Summary::Number(minutes),
            };
            rows.push(delay);
        }
        rows.push(store::row(config, Id::EnabledSecurity).with(Summary::Fixed));
        rows.push(Row::new(Id::ClearSearchHistory, Kind::Action).with(Summary::Fixed));
        View {
            rows,
            dialog: self.dialog,
            notice: self.page.notices.clone(),
        }
    }

    /// The clear search history row was tapped.
    pub fn tap(&mut self, id: Id) {
        if id == Id::ClearSearchHistory {
            self.act(Action::ClearTapped);
        }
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
        self.base.bump();
    }

    fn act(&mut self, action: Action) {
        for effect in update(action) {
            match effect {
                Effect::ConfirmClear => self.dialog = Some(Dialog::ConfirmClear),
                Effect::ClearHistory => {
                    let work = self.page.config.clear_search_history();
                    self.base.spawn(&self.slot, work);
                }
                Effect::ShowCleared => self.announce_cleared = true,
            }
        }
        self.base.bump();
    }
}

impl StoredRows for PrivacyModel {
    type Notices = Option<Notice>;

    fn page(&mut self) -> &mut PageBase<Option<Notice>> {
        &mut self.page
    }
}

impl Model for PrivacyModel {
    fn saved(&self) -> Saved {
        Saved::Blank
    }

    fn pump(&mut self) -> Vec<Command> {
        while let Some(result) = self.base.message() {
            self.page.notices = Some(match result {
                Ok(()) if self.announce_cleared => Notice::HistoryCleared,
                Ok(()) => continue,
                Err(failure) => Notice::Failed(failure),
            });
            self.announce_cleared = false;
            self.base.bump();
        }
        self.base.take_commands()
    }
}
