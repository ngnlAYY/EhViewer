//! The search bar: the suggestions of the typed text, the tap on one, and
//! the search it applies.

use std::convert::Infallible;

use ehviewer_domain::screen::favorites::Action;

use super::{Dialog, Facts, FavoritesModel, Message};
use crate::search_bar::{Loaded, Step};

impl FavoritesModel {
    /// The search field's text changed. While the bar is expanded the
    /// suggestions follow it.
    pub fn set_search_text(&mut self, text: &str) {
        text.clone_into(&mut self.search_text);
        let steps = self.bar.text_changed(text);
        self.run_bar(steps);
        self.changes.bump();
    }

    /// The search bar opened or closed. Opening hides the action buttons,
    /// clears the selection and loads the suggestions of the field's text.
    pub fn search_bar_toggled(&mut self, expanded: bool) {
        if expanded {
            self.bar.set_local(self.heading().locally);
        }
        let steps = self.bar.set_expanded(expanded, &self.search_text);
        self.act(Action::SearchBarToggled { expanded }, &mut Facts::default());
        self.run_bar(steps);
        self.changes.bump();
    }

    /// The keyboard's search action with the field's `text`: the bar
    /// collapses, the search is recorded and the category loads with it.
    pub fn search_submitted(&mut self, text: &str) {
        text.clone_into(&mut self.search_text);
        let steps = self.bar.submitted(text);
        self.run_bar(steps);
        self.changes.bump();
    }

    /// The suggestion at `row` was tapped.
    pub fn suggestion_tapped(&mut self, row: usize) {
        let steps = self.bar.tapped(row, &self.search_text);
        self.run_bar(steps);
        self.changes.bump();
    }

    /// The delete button of the recorded search at `row`; the screen asks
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

    /// A search was applied with `text`.
    pub fn search_applied(&mut self, text: &str) {
        self.act(
            Action::SearchApplied,
            &mut Facts {
                keyword: text.to_owned(),
                ..Facts::default()
            },
        );
        self.changes.bump();
    }

    pub(super) fn suggestions_loaded(&mut self, loaded: Loaded<Infallible>) {
        let steps = self.bar.loaded(loaded);
        self.run_bar(steps);
    }

    fn run_bar(&mut self, steps: Vec<Step<Infallible>>) {
        for step in steps {
            match step {
                Step::Load(load) => {
                    self.scope.spawn(
                        &self.bar_loads,
                        async move { Message::Suggestions(load.await) },
                    );
                }
                Step::Write(write) => {
                    self.scope.spawn(&self.bar_writes, async move {
                        write.await;
                        Message::Written
                    });
                }
                Step::SetText(text) => self.set_search_text(&text),
                Step::Collapse => self.act(
                    Action::SearchBarToggled { expanded: false },
                    &mut Facts::default(),
                ),
                Step::Apply(query) => self.search_applied(&query),
                Step::ConfirmDelete(keyword) => {
                    self.dialog = Some(Dialog::DeleteSearch { keyword });
                }
                Step::Offer(offer) => match offer {},
            }
        }
    }
}
