//! The search bar: the suggestions of the typed text, the tap on one, and
//! the search it applies.

use std::convert::Infallible;

use ehviewer_domain::screen::shell::destination::Destination;

use super::{Dialog, HistoryModel, Message};
use crate::navigator::Command;
use crate::search_bar::{Loaded, SearchBar, Step};

/// The bar of the history searches the history, not the site.
pub(super) const LOCAL_SEARCH: bool = true;

impl HistoryModel {
    /// The search bar expands or collapses. Expanding loads the suggestions of
    /// the field's text.
    pub fn set_search_bar_expanded(&mut self, expanded: bool) {
        let steps = self.bar.set_expanded(expanded, &self.search_text);
        self.run_bar(steps);
        self.changes.bump();
    }

    /// The search field's text changed. While the bar is expanded the
    /// suggestions follow it.
    pub fn search_text_changed(&mut self, text: &str) {
        text.clone_into(&mut self.search_text);
        let steps = self.bar.text_changed(text);
        self.run_bar(steps);
        self.changes.bump();
    }

    /// The suggestion at `row` was tapped.
    pub fn suggestion_tapped(&mut self, row: usize) {
        let steps = self.bar.tapped(row, &self.search_text);
        self.run_bar(steps);
        self.changes.bump();
    }

    /// The keyboard's search action with the field's `text`: the bar
    /// collapses, the search is recorded and the list searches for it.
    pub fn search_submitted(&mut self, text: &str) {
        text.clone_into(&mut self.search_text);
        let steps = self.bar.submitted(text);
        self.run_bar(steps);
        self.changes.bump();
    }

    /// The delete button of the recorded search at `row`; the model asks
    /// before it deletes.
    pub fn suggestion_delete_tapped(&mut self, row: usize) {
        let steps = self.bar.delete_tapped(row);
        self.run_bar(steps);
        self.changes.bump();
    }

    /// The answer to the question whether to delete a recorded search.
    pub fn answer_search_delete(&mut self, confirmed: bool) {
        if let Some(Dialog::DeleteSearch { keyword }) = self.dialog.take() {
            if confirmed {
                let steps = self.bar.delete_confirmed(keyword);
                self.run_bar(steps);
            }
            self.changes.bump();
        }
    }

    /// The image search button.
    pub fn open_image_search(&mut self) {
        self.commands.push(Command::Navigate {
            destination: Destination::ImageSearch,
            single_top: false,
        });
    }

    pub(super) fn bar_view(&self) -> SearchBar {
        self.bar.view(&self.search_text)
    }

    pub(super) fn suggestions_loaded(&mut self, loaded: Loaded<Infallible>) {
        let steps = self.bar.loaded(loaded);
        self.run_bar(steps);
    }

    fn run_bar(&mut self, steps: Vec<Step<Infallible>>) {
        for step in steps {
            match step {
                Step::Load(load) => {
                    self.scope.spawn(&self.slots.suggestions, async move {
                        Message::Suggestions(load.await)
                    });
                }
                Step::Write(write) => {
                    self.scope.spawn(&self.slots.records, async move {
                        write.await;
                        Message::Recorded
                    });
                }
                Step::SetText(text) => self.search_text_changed(&text),
                Step::Collapse => {}
                Step::Apply(query) => self.search_applied(&query),
                Step::ConfirmDelete(keyword) => {
                    self.dialog = Some(Dialog::DeleteSearch { keyword });
                }
                Step::Offer(offer) => match offer {},
            }
        }
    }
}
