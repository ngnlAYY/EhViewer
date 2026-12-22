//! The search bar: the labels and the suggestions of the typed text, the tap
//! on one, and the keyword it applies.

use std::sync::Arc;

use ehviewer_domain::destination::Destination;

use super::view::Dialog;
use super::{DownloadsModel, LABEL_PREFIX, Message, SUGGESTIONS};
use crate::env::{Downloads, Searches};
use crate::search_bar::{Bar, Input, Loaded, Offer, Searching, Step, SuggestionKind};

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

/// Expanding hides the action button and clears the selection; a tapped label
/// shows its group and the field names it; a search filters the list.
impl Searching for DownloadsModel {
    fn search_input(&mut self, input: Input<'_>) {
        if let Input::Expanded(expanded) = input {
            self.fab.hidden = expanded;
            if expanded && !self.selected.is_empty() {
                self.selected.clear();
                self.rebuild_cards();
            }
        }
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

impl DownloadsModel {
    pub(super) fn suggestions_loaded(&mut self, loaded: Loaded<Label>) {
        let steps = self.bar.bar.loaded(loaded);
        self.run_bar(steps);
    }

    fn run_bar(&mut self, steps: Vec<Step<Label>>) {
        for step in steps {
            let Some(step) = self.bar.perform(step, &mut self.base, Message::Bar) else {
                continue;
            };
            match step {
                Step::SetText(text) => self.search_text_changed(&text),
                Step::Collapse => self.fab.hidden = false,
                Step::Apply(query) => {
                    self.filter.keyword = query;
                    self.reload();
                }
                Step::ConfirmDelete(keyword) => {
                    self.dialog = Some(Dialog::DeleteSearch { keyword });
                }
                Step::Offer(label) => {
                    self.bar.text = label.keyword();
                    let steps = self.bar.apply(Input::Expanded(false));
                    self.run_bar(steps);
                    self.show_group(Some(&label.0));
                }
                Step::Load(_) | Step::Write(_) => {}
            }
        }
    }
}
