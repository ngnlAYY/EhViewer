//! The search bar: the suggestions of the typed text, the tap on one, and
//! the search it applies.

use std::convert::Infallible;

use ehviewer_domain::destination::Destination;
use ehviewer_screen_rules::favorites::Action;

use super::{Dialog, Facts, FavoritesModel, Message};
use crate::search_bar::{Input, Loaded, Searching, Step};

/// Opening the bar hides the action buttons and clears the selection.
impl Searching for FavoritesModel {
    fn search_input(&mut self, input: Input<'_>) {
        let toggled = match input {
            Input::Expanded(expanded) => Some(expanded),
            _ => None,
        };
        if toggled == Some(true) {
            let locally = self.heading().locally;
            self.bar.bar.set_local(locally);
        }
        let steps = self.bar.apply(input);
        if let Some(expanded) = toggled {
            self.act(Action::SearchBarToggled { expanded }, &mut Facts::default());
        }
        self.run_bar(steps);
        self.base.bump();
    }

    fn take_search_question(&mut self) -> Option<String> {
        match self.dialog.take() {
            Some(Dialog::DeleteSearch { keyword }) => Some(keyword),
            _ => None,
        }
    }

    fn open_image_search(&mut self) {
        self.base.navigate(Destination::ImageSearch);
        self.base.bump();
    }
}

impl FavoritesModel {
    /// A search was applied with `text`.
    pub fn search_applied(&mut self, text: &str) {
        self.act(
            Action::SearchApplied,
            &mut Facts {
                keyword: text.to_owned(),
                ..Facts::default()
            },
        );
        self.base.bump();
    }

    pub(super) fn suggestions_loaded(&mut self, loaded: Loaded<Infallible>) {
        let steps = self.bar.bar.loaded(loaded);
        self.run_bar(steps);
    }

    fn run_bar(&mut self, steps: Vec<Step<Infallible>>) {
        for step in steps {
            let Some(step) = self.bar.perform(step, &mut self.base, Message::Bar) else {
                continue;
            };
            match step {
                Step::SetText(text) => self.search_text_changed(&text),
                Step::Collapse => self.act(
                    Action::SearchBarToggled { expanded: false },
                    &mut Facts::default(),
                ),
                Step::Apply(query) => self.search_applied(&query),
                Step::ConfirmDelete(keyword) => {
                    self.dialog = Some(Dialog::DeleteSearch { keyword });
                }
                Step::Offer(offer) => match offer {},
                Step::Load(_) | Step::Write(_) => {}
            }
        }
    }
}
