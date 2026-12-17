//! The search bar: the labels and the suggestions of the typed text, the tap
//! on one, and the keyword it applies.

use std::sync::Arc;

use super::view::Dialog;
use super::{DownloadsModel, LABEL_PREFIX, Message, SUGGESTIONS};
use crate::env::{Downloads, Searches};
use crate::search_bar::{Bar, Loaded, Offer, Step, SuggestionKind};

/// The bar of the downloads searches the list, not the site.
const LOCAL_SEARCH: bool = true;

/// A label that `label:` in the field asks for, which the bar offers first.
#[derive(Clone)]
pub(super) struct Label(String);

impl Offer for Label {
    fn kind(&self) -> SuggestionKind {
        SuggestionKind::Label
    }

    fn keyword(&self) -> String {
        format!("{LABEL_PREFIX}{}", self.0)
    }
}

/// The bar of the downloads, which offers the labels whose names hold what
/// follows `label:`.
pub(super) fn bar(searches: Arc<dyn Searches>, downloads: Arc<dyn Downloads>) -> Bar<Label> {
    Bar::offering(LOCAL_SEARCH, searches, move |text| {
        match text.split_once(LABEL_PREFIX) {
            Some((_, name)) if !name.is_empty() => downloads
                .search_labels(name, SUGGESTIONS)
                .into_iter()
                .map(Label)
                .collect(),
            _ => Vec::new(),
        }
    })
}

impl DownloadsModel {
    /// The search bar expanded or collapsed. Expanding hides the action
    /// button, clears the selection and loads the suggestions of the field's
    /// text.
    pub fn set_search_expanded(&mut self, expanded: bool) {
        self.fab.hidden = expanded;
        if expanded && !self.selected.is_empty() {
            self.selected.clear();
            self.rebuild_cards();
        }
        let steps = self.bar.set_expanded(expanded, &self.search_text);
        self.run_bar(steps);
        self.changes.bump();
    }

    /// The text of the search field changed. While the bar is expanded the
    /// suggestions follow it.
    pub fn search_text(&mut self, text: &str) {
        text.clone_into(&mut self.search_text);
        let steps = self.bar.text_changed(text);
        self.run_bar(steps);
        self.changes.bump();
    }

    /// The keyboard's search action with the field's `text`: the bar
    /// collapses, the search is recorded and filters the list.
    pub fn submit_search(&mut self, text: &str) {
        text.clone_into(&mut self.search_text);
        let steps = self.bar.submitted(text);
        self.run_bar(steps);
        self.changes.bump();
    }

    /// The suggestion at `row` was tapped: a label shows its group and the
    /// field names it.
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

    pub(super) fn suggestions_loaded(&mut self, loaded: Loaded<Label>) {
        let steps = self.bar.loaded(loaded);
        self.run_bar(steps);
    }

    fn run_bar(&mut self, steps: Vec<Step<Label>>) {
        for step in steps {
            match step {
                Step::Load(load) => {
                    self.scope.spawn(&self.slots.suggestions, async move {
                        Message::Suggestions(load.await)
                    });
                }
                Step::Write(write) => {
                    self.scope.spawn(&self.slots.writes, async move {
                        write.await;
                        Message::Written
                    });
                }
                Step::SetText(text) => self.search_text(&text),
                Step::Collapse => self.fab.hidden = false,
                Step::Apply(query) => {
                    self.filter.keyword = query;
                    self.reload();
                }
                Step::ConfirmDelete(keyword) => {
                    self.dialog = Some(Dialog::DeleteSearch { keyword });
                }
                Step::Offer(label) => {
                    self.search_text = label.keyword();
                    let steps = self.bar.set_expanded(false, &self.search_text);
                    self.run_bar(steps);
                    self.show_group(Some(&label.0));
                }
            }
        }
    }
}
