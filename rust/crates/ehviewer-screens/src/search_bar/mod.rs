//! The search bar the history, the favorites, the downloads and the gallery
//! lists share.
//!
//! [`Bar`] follows `ehviewer_screen_rules::search_bar`: while it is
//! expanded its suggestions follow the field's text (the screen's own offers,
//! the recorded searches that start with the text, then the tags of its last
//! word); a tapped suggestion completes or replaces the text, or hands its
//! offer back; a search collapses the bar, is recorded unless it is empty and
//! applies. A recorded search's delete button asks first. The work this takes
//! comes back as [`Step`]s, which the embedding screen runs in its own scope
//! with the field's text.
//!
//! The list screens keep their bar, its field's text and its work together and
//! take the same inputs through [`Searching`].

mod host;

use std::convert::Infallible;
use std::sync::Arc;

use ehviewer_screen_rules::search_bar::{Action, Effect, LoadedTag, ProvidedSuggestion, State};

pub(crate) use host::{Answered, BarHost};
pub use host::{Input, Searching};

use crate::env::{Searches, Work};

/// Where a suggestion of the search bar comes from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SuggestionKind {
    /// The gallery or reader page a typed link names; the row shows the
    /// "open gallery" text and no keyword.
    OpenGallery,
    /// A recorded search, which has a delete button.
    History,
    /// A tag of the dictionary.
    Tag,
    /// A download label, which the downloads' field offers after `label:`.
    Label,
}

/// One suggestion row of the search bar.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Suggestion {
    /// Where it comes from.
    pub kind: SuggestionKind,
    /// The row's text.
    pub keyword: String,
    /// The row's second line.
    pub hint: Option<String>,
}

/// The search bar.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SearchBar {
    /// Whether the bar is expanded.
    pub expanded: bool,
    /// The suggestions, in order.
    pub suggestions: Vec<Suggestion>,
    /// Whether the image search button replaces the clear button, because the
    /// field is empty.
    pub image_search_offered: bool,
}

/// A suggestion of the embedding screen's own, which a tap hands back.
pub trait Offer: Clone + Send + 'static {
    /// How its row shows.
    fn kind(&self) -> SuggestionKind;

    /// The row's text.
    fn keyword(&self) -> String;
}

/// A bar without offers of its own.
impl Offer for Infallible {
    fn kind(&self) -> SuggestionKind {
        match *self {}
    }

    fn keyword(&self) -> String {
        match *self {}
    }
}

/// What a [`Step::Load`] read, for [`Bar::loaded`].
pub struct Loaded<P> {
    text: String,
    offers: Vec<P>,
    history: Vec<String>,
    tags: Vec<LoadedTag>,
}

/// What the embedding screen does for the bar, in order.
pub enum Step<P> {
    /// Run the load as the latest of its kind and give its result to
    /// [`Bar::loaded`].
    Load(Work<Loaded<P>>),
    /// Run the write; nothing comes back.
    Write(Work<()>),
    /// Put the text in the field and report it with [`Bar::text_changed`].
    SetText(String),
    /// The bar collapsed.
    Collapse,
    /// Apply the search.
    Apply(String),
    /// Ask whether to delete the recorded search; answer with
    /// [`Bar::delete_confirmed`].
    ConfirmDelete(String),
    /// The offer was tapped.
    Offer(P),
}

type Offers<P> = Box<dyn Fn(&str) -> Vec<P> + Send + Sync>;

/// The state of the bar: whether it is expanded and what it suggests.
pub struct Bar<P> {
    state: State,
    local: bool,
    expanded: bool,
    searches: Arc<dyn Searches>,
    offers: Offers<P>,
    /// The offers of the rows shown, which come first.
    shown: Vec<P>,
}

impl Bar<Infallible> {
    /// A bar without offers of its own; `local` says whether the screen
    /// searches its own list rather than the site.
    #[must_use]
    pub fn new(local: bool, searches: Arc<dyn Searches>) -> Self {
        Self::offering(local, searches, |_| Vec::new())
    }
}

impl<P: Offer> Bar<P> {
    /// A bar that offers what `offers` gives for the field's text first.
    pub fn offering(
        local: bool,
        searches: Arc<dyn Searches>,
        offers: impl Fn(&str) -> Vec<P> + Send + Sync + 'static,
    ) -> Self {
        Self {
            state: State::new(local),
            local,
            expanded: false,
            searches,
            offers: Box::new(offers),
            shown: Vec::new(),
        }
    }

    /// Whether the bar is expanded.
    #[must_use]
    pub const fn expanded(&self) -> bool {
        self.expanded
    }

    /// The screen now searches its own list (`local`) or the site; a change
    /// drops the suggestions shown.
    pub fn set_local(&mut self, local: bool) {
        if local != self.local {
            self.local = local;
            self.state = State::new(local);
            self.shown.clear();
        }
    }

    /// The bar expands or collapses with the field's `text`; expanding loads
    /// its suggestions.
    pub fn set_expanded(&mut self, expanded: bool, text: &str) -> Vec<Step<P>> {
        self.expanded = expanded;
        if expanded {
            self.text_changed(text)
        } else {
            Vec::new()
        }
    }

    /// The field's text changed; while the bar is expanded its suggestions
    /// follow.
    pub fn text_changed(&mut self, text: &str) -> Vec<Step<P>> {
        if self.expanded {
            self.act(
                Action::TextChanged {
                    text: text.to_owned(),
                },
                None,
            )
        } else {
            Vec::new()
        }
    }

    /// The suggestion at `row` was tapped while the field held `text`.
    pub fn tapped(&mut self, row: usize, text: &str) -> Vec<Step<P>> {
        let Ok(row) = u32::try_from(row) else {
            return Vec::new();
        };
        self.act(
            Action::SuggestionTapped {
                row,
                text: text.to_owned(),
            },
            None,
        )
    }

    /// The keyboard's search action with the field's `text`.
    pub fn submitted(&mut self, text: &str) -> Vec<Step<P>> {
        self.act(
            Action::SearchSubmitted {
                text: text.to_owned(),
            },
            None,
        )
    }

    /// The delete button of the recorded search at `row`.
    pub fn delete_tapped(&mut self, row: usize) -> Vec<Step<P>> {
        let Ok(row) = u32::try_from(row) else {
            return Vec::new();
        };
        self.act(Action::DeleteTapped { row }, None)
    }

    /// The user confirmed deleting the recorded search `keyword`.
    pub fn delete_confirmed(&mut self, keyword: String) -> Vec<Step<P>> {
        self.act(Action::DeleteConfirmed { text: keyword }, None)
    }

    /// A load ended.
    pub fn loaded(&mut self, loaded: Loaded<P>) -> Vec<Step<P>> {
        let provided = loaded
            .offers
            .iter()
            .map(|offer| ProvidedSuggestion {
                keyword: offer.keyword(),
                can_open_directly: offer.kind() == SuggestionKind::OpenGallery,
                ..ProvidedSuggestion::default()
            })
            .collect();
        self.act(
            Action::SuggestionsLoaded {
                text: loaded.text,
                provided,
                history: loaded.history,
                tags: loaded.tags,
            },
            Some(loaded.offers),
        )
    }

    /// What the bar shows while the field holds `text`.
    #[must_use]
    pub fn view(&self, text: &str) -> SearchBar {
        let suggestions = self
            .state
            .view()
            .rows
            .into_iter()
            .enumerate()
            .map(|(index, row)| Suggestion {
                kind: self.shown.get(index).map_or(
                    if row.can_delete {
                        SuggestionKind::History
                    } else {
                        SuggestionKind::Tag
                    },
                    Offer::kind,
                ),
                keyword: row.keyword,
                hint: row.hint,
            })
            .collect();
        SearchBar {
            expanded: self.expanded,
            suggestions,
            image_search_offered: text.is_empty(),
        }
    }

    /// Applies `action`; `offers` are those of the load it reports.
    fn act(&mut self, action: Action, mut offers: Option<Vec<P>>) -> Vec<Step<P>> {
        let Ok(effects) = self.state.update(action) else {
            return Vec::new();
        };
        let mut steps = Vec::new();
        let mut effects = effects.into_iter().peekable();
        while let Some(effect) = effects.next() {
            match effect {
                Effect::LoadSuggestions { text, limit, term } => {
                    steps.push(self.load(text, limit, term, None));
                }
                Effect::KeepProvided => self.shown = offers.take().unwrap_or_default(),
                Effect::RunProvided { index } => steps.extend(
                    usize::try_from(index)
                        .ok()
                        .and_then(|index| self.shown.get(index))
                        .cloned()
                        .map(Step::Offer),
                ),
                Effect::SetText(text) => steps.push(Step::SetText(text)),
                Effect::Collapse => {
                    self.expanded = false;
                    steps.push(Step::Collapse);
                }
                Effect::RecordSearch(query) => {
                    let searches = Arc::clone(&self.searches);
                    steps.push(Step::Write(Box::pin(async move {
                        searches.record(query).await;
                    })));
                }
                Effect::ApplySearch(query) => steps.push(Step::Apply(query)),
                Effect::ConfirmDelete(keyword) => steps.push(Step::ConfirmDelete(keyword)),
                Effect::DeleteKeyword(keyword) => {
                    // The reload that follows reads the history after the delete.
                    if let Some(Effect::LoadSuggestions { text, limit, term }) =
                        effects.next_if(|next| matches!(next, Effect::LoadSuggestions { .. }))
                    {
                        steps.push(self.load(text, limit, term, Some(keyword)));
                    } else {
                        let searches = Arc::clone(&self.searches);
                        steps.push(Step::Write(Box::pin(async move {
                            searches.delete(keyword).await;
                        })));
                    }
                }
            }
        }
        steps
    }

    /// Loads what the bar suggests for `text`, after deleting the recorded
    /// search `delete` when there is one.
    fn load(
        &self,
        text: String,
        limit: u32,
        term: Option<String>,
        delete: Option<String>,
    ) -> Step<P> {
        let offers = (self.offers)(&text);
        let searches = Arc::clone(&self.searches);
        Step::Load(Box::pin(async move {
            if let Some(keyword) = delete {
                searches.delete(keyword).await;
            }
            let history = searches.history(text.clone(), limit).await;
            let tags = term.map_or_default(|term| searches.tags(&term));
            Loaded {
                text,
                offers,
                history,
                tags,
            }
        }))
    }
}
