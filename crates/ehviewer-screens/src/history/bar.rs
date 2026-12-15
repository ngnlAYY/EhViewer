//! The search bar: the suggestions of the typed text, the tap on one, and
//! the search it applies.

use std::sync::Arc;

use ehviewer_domain::screen::search_bar::{Action, Effect, Row, State};
use ehviewer_domain::screen::shell::destination::Destination;

use super::{Dialog, HistoryModel, Message};
use crate::gallery_list::{SearchBar, Suggestion, SuggestionKind};
use crate::navigator::Command;

/// The bar of the history searches the history, not the site.
const LOCAL_SEARCH: bool = true;

/// The state of the bar: what the last load suggested.
pub(super) struct Bar {
    state: State,
    pub(super) expanded: bool,
}

impl Bar {
    pub(super) const fn new() -> Self {
        Self {
            state: State::new(LOCAL_SEARCH),
            expanded: false,
        }
    }
}

/// The suggestion a row shows.
fn suggestion(row: Row) -> Suggestion {
    Suggestion {
        kind: if row.can_delete {
            SuggestionKind::History
        } else {
            SuggestionKind::Tag
        },
        keyword: row.keyword,
        hint: row.hint,
    }
}

impl HistoryModel {
    /// The search bar expands or collapses. Expanding loads the suggestions of
    /// the field's text.
    pub fn set_search_bar_expanded(&mut self, expanded: bool) {
        self.bar.expanded = expanded;
        if expanded {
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
        if self.bar.expanded {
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
    /// collapses, the search is recorded and the list searches for it.
    pub fn search_submitted(&mut self, text: &str) {
        text.clone_into(&mut self.search_text);
        self.bar_act(Action::SearchSubmitted {
            text: text.to_owned(),
        });
        self.changes.bump();
    }

    /// The delete button of the recorded search at `row`; the model asks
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
            expanded: self.bar.expanded,
            suggestions: self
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
        if let Ok(effects) = self.bar.state.update(action) {
            self.run_bar(effects);
        }
    }

    fn run_bar(&mut self, effects: Vec<Effect>) {
        let mut deleted = None;
        for effect in effects {
            match effect {
                Effect::LoadSuggestions { text, limit, term } => {
                    self.load_suggestions(text, limit, term, deleted.take());
                }
                Effect::SetText(text) => self.search_text_changed(&text),
                Effect::Collapse => self.bar.expanded = false,
                Effect::RecordSearch(query) => {
                    let searches = Arc::clone(&self.searches);
                    self.scope.spawn(&self.slots.records, async move {
                        searches.record(query).await;
                        Message::Recorded
                    });
                }
                Effect::ApplySearch(query) => self.search_applied(&query),
                Effect::ConfirmDelete(keyword) => {
                    self.dialog = Some(Dialog::DeleteSearch { keyword });
                }
                // The domain reloads right after a delete, so the reload reads
                // the history after it.
                Effect::DeleteKeyword(keyword) => deleted = Some(keyword),
                // The bar has no suggestions of its own.
                Effect::KeepProvided | Effect::RunProvided { .. } => {}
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
        let searches = Arc::clone(&self.searches);
        self.scope.spawn(&self.slots.suggestions, async move {
            if let Some(keyword) = delete {
                searches.delete(keyword).await;
            }
            let history = searches.history(text.clone(), limit).await;
            let tags = term.map(|term| searches.tags(&term)).unwrap_or_default();
            Message::Suggestions {
                text,
                history,
                tags,
            }
        });
    }

    pub(super) fn suggestions_loaded(
        &mut self,
        text: String,
        history: Vec<String>,
        tags: Vec<ehviewer_domain::screen::search_bar::LoadedTag>,
    ) {
        let action = Action::SuggestionsLoaded {
            text,
            provided: Vec::new(),
            history,
            tags,
        };
        if let Ok(effects) = self.bar.state.update(action) {
            self.run_bar(effects);
        }
    }
}
