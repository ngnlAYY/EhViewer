//! The search bar: the suggestions of the typed text, the tap on one, and the
//! search it applies.

use std::sync::Arc;

use ehviewer_domain::destination::{Destination, GalleryRef, Links, PageRef};
use ehviewer_net::gallery::site_links::SiteLinks;

use super::search::SearchMessage;
use super::view::Dialog;
use super::{GalleryListModel, Message};
use crate::env::Searches;
use crate::navigator::Target;
use crate::search_bar::{
    Answered, Bar, Input, Loaded, Offer, SearchBar, Searching, Step, SuggestionKind,
};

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

/// Expanding hides the action buttons; a search loads a list for it.
impl Searching for GalleryListModel {
    fn search_input(&mut self, input: Input<'_>) {
        if let Input::Expanded(expanded) = input {
            self.fab_hidden = expanded;
            if expanded {
                self.search.options = self.lists.search_options();
            }
        }
        let steps = self.search.bar.apply(input);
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

impl GalleryListModel {
    pub(super) fn bar_view(&self) -> SearchBar {
        self.search.bar.bar.view(&self.search.bar.text)
    }

    pub(super) fn suggestions_loaded(&mut self, loaded: Loaded<Opened>) {
        let steps = self.search.bar.bar.loaded(loaded);
        self.run_bar(steps);
    }

    fn run_bar(&mut self, steps: Vec<Step<Opened>>) {
        for step in steps {
            let Some(step) = self.search.bar.perform(step, &mut self.base, answered) else {
                continue;
            };
            match step {
                Step::SetText(text) => self.search_text_changed(&text),
                Step::Collapse => self.fab_hidden = false,
                Step::Apply(query) => self.search_applied(&query),
                Step::ConfirmDelete(keyword) => {
                    self.dialog = Some(Dialog::DeleteSearch { keyword });
                }
                Step::Offer(Opened(destination)) => self.base.navigate(destination),
                Step::Load(_) | Step::Write(_) => {}
            }
        }
    }
}

fn answered(answer: Answered<Opened>) -> Message {
    Message::Search(SearchMessage::Bar(answer))
}
