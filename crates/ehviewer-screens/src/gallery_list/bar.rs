//! The search bar: the suggestions of the typed text, the tap on one, and the
//! search it applies.

use ehviewer_domain::screen::search_bar::{Action, Effect, ProvidedSuggestion, Row, State};
use ehviewer_domain::screen::shell::destination::{Destination, GalleryRef, Links, PageRef};
use ehviewer_net::gallery::site_links::SiteLinks;

use super::search::SearchMessage;
use super::view::{Dialog, SearchBar, Suggestion, SuggestionKind};
use super::{GalleryListModel, Message};
use crate::navigator::{Command, Target};

/// The bar of a list searches the site, not the list.
const LOCAL_SEARCH: bool = false;

/// The state of the bar: what the last load suggested.
pub(super) struct Bar {
    state: State,
    expanded: bool,
    provided: Vec<Target>,
}

impl Bar {
    pub(super) const fn expanded(&self) -> bool {
        self.expanded
    }

    pub(super) const fn new() -> Self {
        Self {
            state: State::new(LOCAL_SEARCH),
            expanded: false,
            provided: Vec::new(),
        }
    }
}

/// The suggestion a row shows.
fn suggestion(row: Row) -> Suggestion {
    let kind = if row.can_open_directly {
        SuggestionKind::OpenGallery
    } else if row.can_delete {
        SuggestionKind::History
    } else {
        SuggestionKind::Tag
    };
    Suggestion {
        kind,
        keyword: if row.can_open_directly {
            String::new()
        } else {
            row.keyword
        },
        hint: row.hint,
    }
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
        self.search.bar.expanded = expanded;
        self.fab_hidden = expanded;
        if expanded {
            self.search.options = self.lists.search_options();
            self.bar_act(Action::TextChanged {
                text: self.search_text.clone(),
            });
        }
        self.changes.bump();
    }

    /// The search field's text changed. While the bar is expanded the
    /// suggestions follow it.
    pub fn search_text_changed(&mut self, text: &str) {
        text.clone_into(&mut self.search_text);
        if self.search.bar.expanded {
            self.bar_act(Action::TextChanged {
                text: text.to_owned(),
            });
        }
        self.changes.bump();
    }

    /// The suggestion at `row` was tapped.
    pub fn suggestion_tapped(&mut self, row: usize) {
        if let Ok(row) = u32::try_from(row) {
            self.bar_act(Action::SuggestionTapped {
                row,
                text: self.search_text.clone(),
            });
        }
        self.changes.bump();
    }

    /// The keyboard's search action with the field's `text`: the bar
    /// collapses, the search is recorded and a list for it loads.
    pub fn search_submitted(&mut self, text: &str) {
        text.clone_into(&mut self.search_text);
        self.bar_act(Action::SearchSubmitted {
            text: text.to_owned(),
        });
        self.changes.bump();
    }

    /// The delete button of the recorded search at `row`; the list asks
    /// before it deletes.
    pub fn suggestion_delete_tapped(&mut self, row: usize) {
        if let Ok(row) = u32::try_from(row) {
            self.bar_act(Action::DeleteTapped { row });
        }
        self.changes.bump();
    }

    /// The answer to the question whether to delete a recorded search.
    pub fn answer_search_delete(&mut self, confirmed: bool) {
        if let Some(Dialog::DeleteSearch { keyword }) = self.dialog.take() {
            if confirmed {
                self.bar_act(Action::DeleteConfirmed { text: keyword });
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
        SearchBar {
            expanded: self.search.bar.expanded,
            suggestions: self
                .search
                .bar
                .state
                .view()
                .rows
                .into_iter()
                .map(suggestion)
                .collect(),
            image_search_offered: self.search_text.is_empty(),
        }
    }

    fn bar_act(&mut self, action: Action) {
        if let Ok(effects) = self.search.bar.state.update(action) {
            self.run_bar(effects, None);
        }
    }

    fn run_bar(&mut self, effects: Vec<Effect>, loaded: Option<&[Target]>) {
        let mut effects = effects.into_iter().peekable();
        while let Some(effect) = effects.next() {
            match effect {
                Effect::LoadSuggestions { text, limit, term } => {
                    self.load_suggestions(text, limit, term, None);
                }
                Effect::KeepProvided => {
                    self.search.bar.provided = loaded.map(<[Target]>::to_vec).unwrap_or_default();
                }
                Effect::RunProvided { index } => {
                    let destination = usize::try_from(index)
                        .ok()
                        .and_then(|index| self.search.bar.provided.get(index))
                        .cloned();
                    if let Some(destination) = destination {
                        self.commands.push(Command::Navigate {
                            destination,
                            single_top: false,
                        });
                    }
                }
                Effect::SetText(text) => self.search_text_changed(&text),
                Effect::Collapse => {
                    self.search.bar.expanded = false;
                    self.fab_hidden = false;
                }
                Effect::RecordSearch(query) => {
                    let searches = std::sync::Arc::clone(&self.search.searches);
                    self.scope.spawn(&self.search.writes, async move {
                        searches.record(query).await;
                        Message::Search(SearchMessage::Written)
                    });
                }
                Effect::ApplySearch(query) => self.search_applied(&query),
                Effect::ConfirmDelete(keyword) => {
                    self.dialog = Some(Dialog::DeleteSearch { keyword });
                }
                Effect::DeleteKeyword(keyword) => {
                    // The reload that follows reads the history after the delete.
                    if let Some(Effect::LoadSuggestions { text, limit, term }) =
                        effects.next_if(|next| matches!(next, Effect::LoadSuggestions { .. }))
                    {
                        self.load_suggestions(text, limit, term, Some(keyword));
                    } else {
                        let searches = std::sync::Arc::clone(&self.search.searches);
                        self.scope.spawn(&self.search.writes, async move {
                            searches.delete(keyword).await;
                            Message::Search(SearchMessage::Written)
                        });
                    }
                }
            }
        }
    }

    /// Loads what the bar suggests for `text`, after deleting the recorded
    /// search `delete` when there is one.
    fn load_suggestions(
        &mut self,
        text: String,
        limit: u32,
        term: Option<String>,
        delete: Option<String>,
    ) {
        let provided: Vec<Target> = opened_by(&text).into_iter().collect();
        let searches = std::sync::Arc::clone(&self.search.searches);
        self.scope.spawn(&self.search.suggestions, async move {
            if let Some(keyword) = delete {
                searches.delete(keyword).await;
            }
            let history = searches.history(text.clone(), limit).await;
            let tags = term.map(|term| searches.tags(&term)).unwrap_or_default();
            Message::Search(SearchMessage::Suggestions {
                text,
                provided,
                history,
                tags,
            })
        });
    }

    pub(super) fn suggestions_loaded(
        &mut self,
        text: String,
        provided: &[Target],
        history: Vec<String>,
        tags: Vec<ehviewer_domain::screen::search_bar::LoadedTag>,
    ) {
        let shown = provided
            .iter()
            .map(|_| ProvidedSuggestion {
                can_open_directly: true,
                ..ProvidedSuggestion::default()
            })
            .collect();
        let action = Action::SuggestionsLoaded {
            text,
            provided: shown,
            history,
            tags,
        };
        if let Ok(effects) = self.search.bar.state.update(action) {
            self.run_bar(effects, Some(provided));
        }
    }
}
