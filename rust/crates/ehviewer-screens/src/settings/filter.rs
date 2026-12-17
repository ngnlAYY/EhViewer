//! The filter page: the stored filters by mode, and adding, switching and
//! deleting them.
//!
//! [`FilterModel`] holds `ehviewer_domain::screen::filter::State`,
//! which decides each step, and runs its effects through
//! [`Filters`]: the store's reads and changes run on the
//! screen's scope and their answers go back to the state. The add dialog,
//! the delete confirmation and the help dialog are view data; the help
//! dialog keeps nothing but whether it shows.

use std::sync::Arc;

use ehviewer_domain::screen::filter::{Action, AddError, Effect, Group, Mode, State, StoredFilter};
use ehviewer_domain::settings::catalog;

use crate::env::{Configuration, Failure, Filters};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::scope::{Scope, Slot};
use crate::view::Changes;

/// The add dialog.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AddDialog {
    /// Why the last submission was refused.
    pub error: Option<AddError>,
}

/// The deletion the page asks to confirm.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Confirm {
    /// The filter's id.
    pub id: i64,
    /// The text the filter matches, which the question names.
    pub text: String,
}

/// A message shown once.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Notice {
    /// A step failed, with the reason.
    Failed(Failure),
}

/// What the page shows.
#[derive(Clone, Debug, Eq, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each flag is an independent part of the view"
)]
pub struct View {
    /// The filters loaded, so the list shows.
    pub loaded: bool,
    /// The modes that hold a filter, in their order.
    pub groups: Vec<Group>,
    /// The list loaded empty, so it shows the tip.
    pub show_tip: bool,
    /// Whether rows animate when the list changes.
    pub animate_items: bool,
    /// The add dialog.
    pub add: Option<AddDialog>,
    /// The deletion to confirm.
    pub confirm: Option<Confirm>,
    /// Whether the help dialog shows.
    pub help: bool,
    /// The message to show.
    pub notice: Option<Notice>,
}

enum Message {
    Loaded(Result<Vec<StoredFilter>, Failure>),
    Added(Result<Option<i64>, Failure>),
    Toggled(i64, Result<bool, Failure>),
    Deleted(i64, Result<(), Failure>),
}

/// What an action's effects act on.
#[derive(Default)]
struct Subject {
    id: Option<i64>,
    draft: Option<(Mode, String)>,
}

/// The model of the filter page.
pub struct FilterModel {
    store: Arc<dyn Filters>,
    config: Arc<dyn Configuration>,
    state: State,
    scope: Scope<Message>,
    changes: Changes,
    adding: bool,
    confirm: Option<i64>,
    help: bool,
    notice: Option<Notice>,
}

impl FilterModel {
    /// The page; it reads the store's filters.
    #[must_use]
    pub fn new(context: &Context) -> Self {
        let mut model = Self {
            store: context.env.filters(),
            config: context.env.configuration(),
            state: State::new(),
            scope: Scope::new(context.env.handle()),
            changes: context.changes.clone(),
            adding: false,
            confirm: None,
            help: false,
            notice: None,
        };
        model.act(Action::Launched, &Subject::default());
        model
    }

    /// What the page shows.
    #[must_use]
    pub fn view(&self) -> View {
        let shown = self.state.view();
        let confirm = self.confirm.and_then(|id| {
            shown
                .groups
                .iter()
                .flat_map(|group| &group.filters)
                .find(|filter| filter.id == id)
                .map(|filter| Confirm {
                    id,
                    text: filter.text.clone(),
                })
        });
        View {
            loaded: shown.loaded,
            show_tip: shown.show_tip,
            groups: shown.groups,
            animate_items: self.config.flag(catalog::ANIMATE_ITEMS),
            add: self.adding.then_some(AddDialog {
                error: shown.add_error,
            }),
            confirm,
            help: self.help,
            notice: self.notice.clone(),
        }
    }

    /// The add button was tapped.
    pub fn add_tapped(&mut self) {
        self.act(Action::AddTapped, &Subject::default());
    }

    /// The add dialog's button was tapped with a mode and a text.
    pub fn submit_add(&mut self, mode: Mode, text: String) {
        let blank = text.trim().is_empty();
        let subject = Subject {
            id: None,
            draft: Some((mode, text.clone())),
        };
        self.act(Action::AddSubmitted { mode, text, blank }, &subject);
    }

    /// The add dialog went away.
    pub fn dismiss_add(&mut self) {
        self.adding = false;
        self.act(Action::AddDismissed, &Subject::default());
    }

    /// A row or its checkbox was tapped.
    pub fn toggle(&mut self, id: i64) {
        self.act(Action::ToggleTapped { id }, &Subject::default().with_id(id));
    }

    /// A row's delete button was tapped.
    pub fn delete(&mut self, id: i64) {
        self.act(Action::DeleteTapped { id }, &Subject::default().with_id(id));
    }

    /// The confirmation's delete button.
    pub fn confirm_delete(&mut self) {
        if let Some(id) = self.confirm.take() {
            self.act(
                Action::DeleteConfirmed { id },
                &Subject::default().with_id(id),
            );
        }
    }

    /// The confirmation went away.
    pub fn cancel_delete(&mut self) {
        self.confirm = None;
        self.changes.bump();
    }

    /// The help button was tapped.
    pub fn show_help(&mut self) {
        self.help = true;
        self.changes.bump();
    }

    /// The help dialog went away.
    pub fn dismiss_help(&mut self) {
        self.help = false;
        self.changes.bump();
    }

    /// The message was read.
    pub fn dismiss_notice(&mut self) {
        self.notice = None;
        self.changes.bump();
    }

    fn act(&mut self, action: Action, subject: &Subject) {
        match self.state.update(action) {
            Ok(effects) => {
                for effect in effects {
                    self.run(effect, subject);
                }
            }
            Err(error) => self.notice = Some(Notice::Failed(Failure::new(error.to_string()))),
        }
        self.changes.bump();
    }

    fn run(&mut self, effect: Effect, subject: &Subject) {
        let store = Arc::clone(&self.store);
        match (effect, subject) {
            (Effect::LoadFilters, _) => {
                let work = store.load();
                self.start(async move { Message::Loaded(work.await) });
            }
            (Effect::OpenAddDialog, _) => self.adding = true,
            (Effect::CloseAddDialog, _) => self.adding = false,
            (
                Effect::RememberFilter,
                Subject {
                    draft: Some((mode, text)),
                    ..
                },
            ) => {
                let work = store.add(*mode, text.clone());
                self.start(async move { Message::Added(work.await) });
            }
            (Effect::TriggerFilter, Subject { id: Some(id), .. }) => {
                let (id, work) = (*id, store.toggle(*id));
                self.start(async move { Message::Toggled(id, work.await) });
            }
            (Effect::ConfirmDelete, Subject { id, .. }) => self.confirm = *id,
            (Effect::ForgetFilter, Subject { id: Some(id), .. }) => {
                let (id, work) = (*id, store.delete(*id));
                self.start(async move { Message::Deleted(id, work.await) });
            }
            _ => {}
        }
    }

    fn start(&mut self, work: impl Future<Output = Message> + Send + 'static) {
        self.scope.spawn(&Slot::default(), work);
    }

    fn finished(&mut self, message: Message) {
        let fail = |model: &mut Self, failure: Failure| {
            model.notice = Some(Notice::Failed(failure));
        };
        match message {
            Message::Loaded(Ok(filters)) => {
                self.act(Action::FiltersLoaded(filters), &Subject::default());
            }
            Message::Added(Ok(id)) => {
                self.act(Action::FilterRemembered { id }, &Subject::default());
            }
            Message::Toggled(id, Ok(enable)) => {
                self.act(Action::FilterTriggered { id, enable }, &Subject::default());
            }
            Message::Deleted(id, Ok(())) => {
                self.act(Action::FilterForgotten { id }, &Subject::default());
            }
            Message::Added(Err(failure)) => {
                self.act(Action::AddFailed, &Subject::default());
                fail(self, failure);
            }
            Message::Loaded(Err(failure))
            | Message::Toggled(_, Err(failure))
            | Message::Deleted(_, Err(failure)) => fail(self, failure),
        }
    }
}

impl Subject {
    fn with_id(mut self, id: i64) -> Self {
        self.id = Some(id);
        self
    }
}

impl Model for FilterModel {
    fn saved(&self) -> Saved {
        Saved::Blank
    }

    fn pump(&mut self) -> Vec<Command> {
        while let Some(message) = self.scope.try_next() {
            self.finished(message);
            self.changes.bump();
        }
        Vec::new()
    }

    fn answered(&mut self, _tag: Tag, _answer: Answer) {}
}
