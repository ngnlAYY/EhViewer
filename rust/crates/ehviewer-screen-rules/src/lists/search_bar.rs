//! The search bar's state: the bar the history, favourites, downloads and
//! gallery list screens embed.
//!
//! While the bar is expanded, each change of its text reloads the
//! suggestions: the embedding screen's own, then the recorded searches that
//! start with the text, then up to 50 tags for the text's last word. A local
//! search's last word follows the last space; an online search's follows the
//! last tag's `"` or `$`. A tapped tag completes that word, a tapped search
//! replaces the text and a provided suggestion runs its own click. A search
//! collapses the bar, records the normalized text unless it is empty and
//! applies it. A recorded search's delete button asks first, then deletes it
//! and reloads.
//!
//! The text field, the embedding screen's suggestion objects, the stores and
//! the dialog stay with the caller. The [`State`] it owns lives as long as
//! the bar does.

use std::fmt;

use ehviewer_domain::search::{normalize_query, wrap_tag_keyword};

/// How many recorded searches a load reads.
pub const HISTORY_LIMIT: u32 = 128;
/// How many tags the suggestions show.
pub const TAG_LIMIT: usize = 50;

/// A suggestion the embedding screen provided, as it renders.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ProvidedSuggestion {
    /// The row's text.
    pub keyword: String,
    /// The row's second line.
    pub hint: Option<String>,
    /// Whether the row has a delete button.
    pub can_delete: bool,
    /// Whether the row shows the "open directly" icon.
    pub can_open_directly: bool,
}

/// A tag the tag index suggested.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LoadedTag {
    /// The tag, `namespace:name`, or a namespace ending with `:`.
    pub tag: String,
    /// Its translation.
    pub hint: Option<String>,
}

/// What happened on the search bar, or to an effect the caller ran.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Action {
    /// The expanded bar's text changed, or the bar expanded with it.
    TextChanged {
        /// The field's text.
        text: String,
    },
    /// The suggestions for `text` loaded.
    SuggestionsLoaded {
        /// The text the load was asked for.
        text: String,
        /// The embedding screen's suggestions.
        provided: Vec<ProvidedSuggestion>,
        /// The recorded searches, newest first.
        history: Vec<String>,
        /// The tags for the last word.
        tags: Vec<LoadedTag>,
    },
    /// The suggestion at `row` was tapped while the field held `text`.
    SuggestionTapped {
        /// The tapped row.
        row: u32,
        /// The field's text.
        text: String,
    },
    /// The keyboard's search action, with the field's text.
    SearchSubmitted {
        /// The field's text.
        text: String,
    },
    /// The delete button of the suggestion at `row`.
    DeleteTapped {
        /// The row.
        row: u32,
    },
    /// The user confirmed deleting the recorded search `text`.
    DeleteConfirmed {
        /// The recorded search to delete.
        text: String,
    },
}

/// One suggestion row.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Row {
    /// The row's text.
    pub keyword: String,
    /// The row's second line.
    pub hint: Option<String>,
    /// Whether the row has a delete button.
    pub can_delete: bool,
    /// Whether the row shows the "open directly" icon.
    pub can_open_directly: bool,
}

/// What the bar renders.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct View {
    /// The suggestions, in order.
    pub rows: Vec<Row>,
}

/// An effect the caller runs, in order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Effect {
    /// Load the suggestions for `text`: the embedding screen's, up to
    /// `limit` recorded searches that start with it, and the tags for `term`
    /// when there is one; report [`Action::SuggestionsLoaded`].
    LoadSuggestions {
        /// The field's text.
        text: String,
        /// How many recorded searches to read.
        limit: u32,
        /// The word to look tags up for.
        term: Option<String>,
    },
    /// The reported load is shown: keep its provided suggestions, which the
    /// rows name by index.
    KeepProvided,
    /// Run the click of the provided suggestion at `index`.
    RunProvided {
        /// The provided suggestion.
        index: u32,
    },
    /// Put the text in the field, the cursor at its end.
    SetText(String),
    /// Collapse the bar.
    Collapse,
    /// Record the search text.
    RecordSearch(String),
    /// Apply the search text.
    ApplySearch(String),
    /// Ask whether to delete the recorded search; report
    /// [`Action::DeleteConfirmed`] if so.
    ConfirmDelete(String),
    /// Delete the recorded search.
    DeleteKeyword(String),
}

/// Why an action was refused.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// A load reported more recorded searches than were asked for.
    TooMuchHistory,
    /// A tap named a row the bar does not show.
    UnknownRow(u32),
    /// A delete was tapped on a row without a delete button.
    NotDeletable(u32),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooMuchHistory => write!(f, "more than {HISTORY_LIMIT} recorded searches"),
            Self::UnknownRow(row) => write!(f, "no suggestion row {row}"),
            Self::NotDeletable(row) => write!(f, "suggestion row {row} cannot be deleted"),
        }
    }
}

impl std::error::Error for Error {}

/// Where a row came from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Source {
    Provided(u32),
    History,
    Tag,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct StoredRow {
    source: Source,
    row: Row,
}

/// The bar's state: the kind of search, the text the last load was asked for
/// and the rows shown.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct State {
    local: bool,
    /// The text the last load was asked for.
    text: Option<String>,
    rows: Vec<StoredRow>,
}

impl State {
    /// A new search bar; `local_search` says whether the embedding screen
    /// searches its own list, rather than the site.
    #[must_use]
    pub const fn new(local_search: bool) -> Self {
        Self {
            local: local_search,
            text: None,
            rows: Vec::new(),
        }
    }

    /// What the bar renders.
    #[must_use]
    pub fn view(&self) -> View {
        View {
            rows: self.rows.iter().map(|stored| stored.row.clone()).collect(),
        }
    }

    /// Applies one action and returns the effects to run, in order.
    ///
    /// # Errors
    ///
    /// [`Error`] when a load reports too many recorded searches, or a tap
    /// names a row that is not shown or cannot be deleted.
    pub fn update(&mut self, action: Action) -> Result<Vec<Effect>, Error> {
        Ok(match action {
            Action::TextChanged { text } => {
                let load = load(&text, self.local);
                self.text = Some(text);
                vec![load]
            }
            Action::SuggestionsLoaded {
                text,
                provided,
                history,
                tags,
            } => {
                if history.len() > HISTORY_LIMIT as usize {
                    return Err(Error::TooMuchHistory);
                }
                if self.text.as_deref() == Some(text.as_str()) {
                    self.rows = rows(provided, history, tags);
                    vec![Effect::KeepProvided]
                } else {
                    // A load for an older text; its result is dropped.
                    Vec::new()
                }
            }
            Action::SuggestionTapped { row, text } => {
                let tapped = self.row(row)?;
                match tapped.source {
                    Source::Provided(index) => vec![Effect::RunProvided { index }],
                    Source::History => vec![Effect::SetText(tapped.row.keyword.clone())],
                    Source::Tag => vec![Effect::SetText(picked_tag(
                        &text,
                        &tapped.row.keyword,
                        self.local,
                    ))],
                }
            }
            Action::SearchSubmitted { text } => {
                let query = normalize_query(&text);
                let mut effects = vec![Effect::Collapse];
                if !query.is_empty() {
                    effects.push(Effect::RecordSearch(query.clone()));
                }
                effects.push(Effect::ApplySearch(query));
                effects
            }
            Action::DeleteTapped { row } => {
                let tapped = self.row(row)?;
                if !tapped.row.can_delete {
                    return Err(Error::NotDeletable(row));
                }
                vec![Effect::ConfirmDelete(tapped.row.keyword.clone())]
            }
            Action::DeleteConfirmed { text } => {
                let mut effects = vec![Effect::DeleteKeyword(text)];
                effects.extend(self.text.as_deref().map(|text| load(text, self.local)));
                effects
            }
        })
    }

    fn row(&self, row: u32) -> Result<&StoredRow, Error> {
        usize::try_from(row)
            .ok()
            .and_then(|index| self.rows.get(index))
            .ok_or(Error::UnknownRow(row))
    }
}

/// The merged rows of a load: the provided suggestions, the recorded
/// searches, then the first tags.
fn rows(
    provided: Vec<ProvidedSuggestion>,
    history: Vec<String>,
    tags: Vec<LoadedTag>,
) -> Vec<StoredRow> {
    let provided = (0u32..).zip(provided).map(|(index, provided)| StoredRow {
        source: Source::Provided(index),
        row: Row {
            keyword: provided.keyword,
            hint: provided.hint,
            can_delete: provided.can_delete,
            can_open_directly: provided.can_open_directly,
        },
    });
    let history = history.into_iter().map(|keyword| StoredRow {
        source: Source::History,
        row: Row {
            keyword,
            can_delete: true,
            ..Row::default()
        },
    });
    let tags = tags.into_iter().take(TAG_LIMIT).map(|tag| StoredRow {
        source: Source::Tag,
        row: Row {
            keyword: tag.tag,
            hint: tag.hint,
            ..Row::default()
        },
    });
    provided.chain(history).chain(tags).collect()
}

fn load(text: &str, local: bool) -> Effect {
    let term = last_word(text, local);
    Effect::LoadSuggestions {
        text: text.to_owned(),
        limit: HISTORY_LIMIT,
        term: (!term.is_empty()).then(|| term.to_owned()),
    }
}

/// Where the last word starts: after the last space in a local search,
/// after the last tag's `"` or `$` in an online one.
fn word_start(text: &str, local: bool) -> Option<usize> {
    if local {
        text.rfind(' ')
    } else {
        text.rfind(['"', '$'])
    }
}

fn last_word(text: &str, local: bool) -> &str {
    let start = word_start(text, local).map_or(0, |index| index + 1);
    text[start..].trim_start_matches(is_text_whitespace)
}

/// The text after a tap on `tag`: the last word becomes the tag's name in a
/// local search, the wrapped tag in an online one, or the namespace itself.
fn picked_tag(text: &str, tag: &str, local: bool) -> String {
    let keyword = if local {
        format!("{} ", tag.split_once(':').map_or(tag, |(_, name)| name))
    } else if tag.ends_with(':') {
        tag.to_owned()
    } else {
        format!("{} ", wrap_tag_keyword(tag, None))
    };
    match word_start(text, local) {
        None => keyword,
        Some(index) => format!(
            "{} {keyword}",
            text[..=index].trim_end_matches(is_text_whitespace)
        ),
    }
}

/// The whitespace the search field's text is trimmed with: Unicode's
/// `White_Space` without U+0085, and with U+001C to U+001F.
fn is_text_whitespace(character: char) -> bool {
    matches!(character, '\u{1c}'..='\u{1f}') || (character.is_whitespace() && character != '\u{85}')
}

#[cfg(test)]
mod tests;
