//! The search bar: the suggestions of the typed text, the tap on one, and
//! the search it applies.

use std::convert::Infallible;

use ehviewer_domain::destination::Destination;

use super::{Dialog, HistoryModel, Message};
use crate::search_bar::{Input, Loaded, SearchBar, Searching, Step};

/// The bar of the history searches the history, not the site.
pub(super) const LOCAL_SEARCH: bool = true;

impl Searching for HistoryModel {
    fn search_input(&mut self, input: Input<'_>) {
        let steps = self.bar.apply(input);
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
    }
}

impl HistoryModel {
    pub(super) fn bar_view(&self) -> SearchBar {
        self.bar.bar.view(&self.bar.text)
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
                Step::Apply(query) => self.search_applied(&query),
                Step::ConfirmDelete(keyword) => {
                    self.dialog = Some(Dialog::DeleteSearch { keyword });
                }
                Step::Offer(offer) => match offer {},
                Step::Collapse | Step::Load(_) | Step::Write(_) => {}
            }
        }
    }
}
