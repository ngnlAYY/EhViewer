//! The search bar: the suggestions of the typed text, the tap on one, and the
//! search it applies.

use std::sync::Arc;

use ehviewer_domain::screen::shell::destination::{Destination, GalleryRef, Links, PageRef};
use ehviewer_net::gallery::site_links::SiteLinks;

use super::search::SearchMessage;
use super::view::Dialog;
use super::{GalleryListModel, Message};
use crate::env::Searches;
use crate::navigator::{Command, Target};
use crate::search_bar::{Bar, Loaded, Offer, SearchBar, Step, SuggestionKind};

/// The bar of a list searches the site, not the list.
const LOCAL_SEARCH: bool = false;

/// The gallery or reader page a typed link opens, which the bar offers first.
#[derive(Clone)]
pub(super) struct Opened(Target);

impl Offer for Opened {
    fn kind(&self) -> SuggestionKind {
        SuggestionKind::OpenGallery
    }

    fn keyword(&self) -> String {
        String::new()
    }
}

/// The bar of a list, which offers the page a typed link opens.
pub(super) fn bar(searches: Arc<dyn Searches>) -> Bar<Opened> {
    Bar::offering(LOCAL_SEARCH, searches, |text| {
        opened_by(text).map(Opened).into_iter().collect()
    })
}

/// The gallery or reader page a link in `text` opens.
fn opened_by(text: &str) -> Option<Target> {
    SiteLinks
        .detail(text, false)
        .map(|GalleryRef { gid, token }| Destination::GalleryDetail {
            gid,
            token,
            page: 0,
        })
        .or_else(|| {
            SiteLinks.page(text, false).map(
                |PageRef {
                     gid,
                     token,
                     page_index,
                 }| Destination::Progress {
                    gid,
                    page_token: token,
                    page_index,
                },
            )
        })
}

impl GalleryListModel {
    /// The search bar expands or collapses. Expanding hides the action
    /// buttons and loads the suggestions of the field's text.
    pub fn set_search_bar_expanded(&mut self, expanded: bool) {
        self.fab_hidden = expanded;
        if expanded {
            self.search.options = self.lists.search_options();
        }
        let steps = self.search.bar.set_expanded(expanded, &self.search_text);
        self.run_bar(steps);
        self.changes.bump();
    }

    /// The search field's text changed. While the bar is expanded the
    /// suggestions follow it.
    pub fn search_text_changed(&mut self, text: &str) {
        text.clone_into(&mut self.search_text);
        let steps = self.search.bar.text_changed(text);
        self.run_bar(steps);
        self.changes.bump();
    }

    /// The suggestion at `row` was tapped.
    pub fn suggestion_tapped(&mut self, row: usize) {
        let steps = self.search.bar.tapped(row, &self.search_text);
        self.run_bar(steps);
        self.changes.bump();
    }

    /// The keyboard's search action with the field's `text`: the bar
    /// collapses, the search is recorded and a list for it loads.
    pub fn search_submitted(&mut self, text: &str) {
        text.clone_into(&mut self.search_text);
        let steps = self.search.bar.submitted(text);
        self.run_bar(steps);
        self.changes.bump();
    }

    /// The delete button of the recorded search at `row`; the list asks
    /// before it deletes.
    pub fn suggestion_delete_tapped(&mut self, row: usize) {
        let steps = self.search.bar.delete_tapped(row);
        self.run_bar(steps);
        self.changes.bump();
    }

    /// The answer to the question whether to delete a recorded search.
    pub fn answer_search_delete(&mut self, confirmed: bool) {
        if let Some(Dialog::DeleteSearch { keyword }) = self.dialog.take() {
            if confirmed {
                let steps = self.search.bar.delete_confirmed(keyword);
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
        self.search.bar.view(&self.search_text)
    }

    pub(super) fn suggestions_loaded(&mut self, loaded: Loaded<Opened>) {
        let steps = self.search.bar.loaded(loaded);
        self.run_bar(steps);
    }

    fn run_bar(&mut self, steps: Vec<Step<Opened>>) {
        for step in steps {
            match step {
                Step::Load(load) => {
                    self.scope.spawn(&self.search.suggestions, async move {
                        Message::Search(SearchMessage::Suggestions(load.await))
                    });
                }
                Step::Write(write) => {
                    self.scope.spawn(&self.search.writes, async move {
                        write.await;
                        Message::Search(SearchMessage::Written)
                    });
                }
                Step::SetText(text) => self.search_text_changed(&text),
                Step::Collapse => self.fab_hidden = false,
                Step::Apply(query) => self.search_applied(&query),
                Step::ConfirmDelete(keyword) => {
                    self.dialog = Some(Dialog::DeleteSearch { keyword });
                }
                Step::Offer(Opened(destination)) => self.commands.push(Command::Navigate {
                    destination,
                    single_top: false,
                }),
            }
        }
    }
}
