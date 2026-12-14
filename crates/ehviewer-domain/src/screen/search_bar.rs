//! The search bar's state: the original `SearchBarScreen.kt`, which the
//! history, favourites, downloads and gallery list screens embed.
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
//! the dialog stay in Android. Like the original's list, the state lives in
//! `remember`.

use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;

use crate::contracts::{ApiEnvelope, RustError};
use crate::search::{SEARCH_RULE_API_VERSION, SearchRuleKind, SearchRuleRequest, plan_search_rule};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "searchBarScreen";
/// The largest request accepted, in CBOR bytes: the state and a load's
/// suggestions.
pub const MAX_REQUEST_BYTES: usize = 4 * 1024 * 1024;
/// How many recorded searches a load reads.
pub const HISTORY_LIMIT: u32 = 128;
/// How many tags the suggestions show.
pub const TAG_LIMIT: usize = 50;
const INVALID_REQUEST: &str = "Invalid search bar request";
const INVALID_STATE: &str = "Invalid search bar state";

/// What happened on the search bar, or to an effect Android ran.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SearchBarAction {
    /// A new search bar, with `localSearch`; the only action without a
    /// state.
    Start,
    /// The expanded bar's `text` changed, or the bar expanded with it.
    TextChanged,
    /// The suggestions for `text` loaded: `provided`, `history` and
    /// `tags`.
    SuggestionsLoaded,
    /// The suggestion at `row` was tapped while the field held `text`.
    SuggestionTapped,
    /// The keyboard's search action, with the field's `text`.
    SearchSubmitted,
    /// The delete button of the suggestion at `row`.
    DeleteTapped,
    /// The user confirmed deleting the recorded search `text`.
    DeleteConfirmed,
}

/// A suggestion the embedding screen provided, as it renders.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProvidedSuggestion {
    /// The row's text.
    pub keyword: String,
    /// The row's second line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// Whether the row has a delete button.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub can_delete: bool,
    /// Whether the row shows the "open directly" icon.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub can_open_directly: bool,
}

/// A tag the tag index suggested.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedTag {
    /// The tag, `namespace:name`, or a namespace ending with `:`.
    pub tag: String,
    /// Its translation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchBarRequest {
    /// Protocol version.
    pub version: u8,
    /// The state the previous answer gave; absent only for `start`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<ByteBuf>,
    /// What happened.
    pub action: SearchBarAction,
    /// `start`: whether the embedding screen searches its own list, rather
    /// than the site.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub local_search: bool,
    /// The field's text, or the search `deleteConfirmed` deletes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// The suggestion's row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<u32>,
    /// `suggestionsLoaded`: the embedding screen's suggestions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub provided: Vec<ProvidedSuggestion>,
    /// `suggestionsLoaded`: the recorded searches, newest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<String>,
    /// `suggestionsLoaded`: the tags for the last word.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<LoadedTag>,
}

/// One suggestion row.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchBarRow {
    /// The row's text.
    pub keyword: String,
    /// The row's second line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// Whether the row has a delete button.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub can_delete: bool,
    /// Whether the row shows the "open directly" icon.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub can_open_directly: bool,
}

/// What Compose renders.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchBarView {
    /// The suggestions, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<SearchBarRow>,
}

/// An effect Android runs, in order.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SearchBarEffectKind {
    /// Load the suggestions for `text`: the embedding screen's, up to
    /// `limit` recorded searches that start with it, and the tags for
    /// `term` when there is one; report `suggestionsLoaded`.
    LoadSuggestions,
    /// The reported load is shown: keep its provided suggestions, which the
    /// rows name by index.
    KeepProvided,
    /// Run the click of the provided suggestion at `index`.
    RunProvided,
    /// Put `text` in the field, the cursor at its end.
    SetText,
    /// Collapse the bar.
    Collapse,
    /// Record the search `text`.
    RecordSearch,
    /// Apply the search `text`.
    ApplySearch,
    /// Ask whether to delete the recorded search `text`; report
    /// `deleteConfirmed` if so.
    ConfirmDelete,
    /// Delete the recorded search `text`.
    DeleteKeyword,
}

/// One effect.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchBarEffect {
    /// What to run.
    pub kind: SearchBarEffectKind,
    /// The text it uses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// `runProvided`: the provided suggestion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<u32>,
    /// `loadSuggestions`: how many recorded searches to read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// `loadSuggestions`: the word to look tags up for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub term: Option<String>,
}

/// A V1 answer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchBarPlan {
    /// The next state, for the next request.
    pub state: ByteBuf,
    /// What Compose renders.
    pub view: SearchBarView,
    /// What Android runs, in order.
    pub effects: Vec<SearchBarEffect>,
}

/// Where a row came from.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Source {
    Provided(u32),
    History,
    Tag,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct StoredRow {
    source: Source,
    row: SearchBarRow,
}

/// The bytes Android keeps, in CBOR.
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct SearchBarState {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    local: bool,
    /// The text the last load was asked for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    rows: Vec<StoredRow>,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &SearchBarRequest) -> ApiEnvelope<SearchBarPlan> {
    match plan(request) {
        Ok(plan) => ApiEnvelope::ok(API_VERSION, MODULE, plan),
        Err(message) => ApiEnvelope::err(API_VERSION, MODULE, RustError::Error(message.to_owned())),
    }
}

/// Whether `request` carries exactly the fields its action reads.
fn carries_only_its_fields(request: &SearchBarRequest) -> bool {
    use SearchBarAction::{
        DeleteConfirmed, DeleteTapped, SearchSubmitted, Start, SuggestionTapped, SuggestionsLoaded,
        TextChanged,
    };
    let loaded =
        !request.provided.is_empty() || !request.history.is_empty() || !request.tags.is_empty();
    let (text, row) = (request.text.is_some(), request.row.is_some());
    (request.action == Start || !request.local_search)
        && (request.action == SuggestionsLoaded || !loaded)
        && match request.action {
            Start => !text && !row,
            TextChanged | SuggestionsLoaded | SearchSubmitted | DeleteConfirmed => text && !row,
            SuggestionTapped => text && row,
            DeleteTapped => !text && row,
        }
}

fn plan(request: &SearchBarRequest) -> Result<SearchBarPlan, &'static str> {
    if request.version != API_VERSION || !carries_only_its_fields(request) {
        return Err(INVALID_REQUEST);
    }
    let mut state = match (request.action, request.state.as_deref()) {
        (SearchBarAction::Start, None) => SearchBarState {
            local: request.local_search,
            ..SearchBarState::default()
        },
        (SearchBarAction::Start, Some(_)) | (_, None) => return Err(INVALID_REQUEST),
        (_, Some(bytes)) => serde_cbor::from_slice(bytes).map_err(|_| INVALID_STATE)?,
    };
    let text = request.text.clone().unwrap_or_default();
    let row = request.row.map(|row| {
        usize::try_from(row)
            .ok()
            .and_then(|row| state.rows.get(row))
            .ok_or(INVALID_REQUEST)
    });
    let effect = |kind, text: Option<String>| SearchBarEffect {
        kind,
        text,
        index: None,
        limit: None,
        term: None,
    };
    let effects = match request.action {
        SearchBarAction::Start => Vec::new(),
        SearchBarAction::TextChanged => {
            let load = load(&text, state.local);
            state.text = Some(text);
            vec![load]
        }
        SearchBarAction::SuggestionsLoaded => {
            if request.history.len() > HISTORY_LIMIT as usize {
                return Err(INVALID_REQUEST);
            }
            if state.text.as_deref() == Some(text.as_str()) {
                state.rows = rows(request);
                vec![effect(SearchBarEffectKind::KeepProvided, None)]
            } else {
                // A load for an older text; the original cancelled it.
                Vec::new()
            }
        }
        SearchBarAction::SuggestionTapped => {
            let tapped = row.ok_or(INVALID_REQUEST)??;
            match tapped.source {
                Source::Provided(index) => vec![SearchBarEffect {
                    index: Some(index),
                    ..effect(SearchBarEffectKind::RunProvided, None)
                }],
                Source::History => {
                    vec![effect(
                        SearchBarEffectKind::SetText,
                        Some(tapped.row.keyword.clone()),
                    )]
                }
                Source::Tag => vec![effect(
                    SearchBarEffectKind::SetText,
                    Some(picked_tag(&text, &tapped.row.keyword, state.local)),
                )],
            }
        }
        SearchBarAction::SearchSubmitted => {
            let query = search_rule(SearchRuleKind::NormalizeQuery, text);
            let mut effects = vec![effect(SearchBarEffectKind::Collapse, None)];
            if !query.is_empty() {
                effects.push(effect(
                    SearchBarEffectKind::RecordSearch,
                    Some(query.clone()),
                ));
            }
            effects.push(effect(SearchBarEffectKind::ApplySearch, Some(query)));
            effects
        }
        SearchBarAction::DeleteTapped => {
            let tapped = row.ok_or(INVALID_REQUEST)??;
            if !tapped.row.can_delete {
                return Err(INVALID_REQUEST);
            }
            vec![effect(
                SearchBarEffectKind::ConfirmDelete,
                Some(tapped.row.keyword.clone()),
            )]
        }
        SearchBarAction::DeleteConfirmed => {
            let mut effects = vec![effect(SearchBarEffectKind::DeleteKeyword, Some(text))];
            effects.extend(state.text.as_deref().map(|text| load(text, state.local)));
            effects
        }
    };
    let view = SearchBarView {
        rows: state.rows.iter().map(|stored| stored.row.clone()).collect(),
    };
    Ok(SearchBarPlan {
        state: ByteBuf::from(serde_cbor::to_vec(&state).map_err(|_| INVALID_STATE)?),
        view,
        effects,
    })
}

/// The merged rows of a load, in the original's order.
fn rows(request: &SearchBarRequest) -> Vec<StoredRow> {
    let provided = (0u32..)
        .zip(&request.provided)
        .map(|(index, provided)| StoredRow {
            source: Source::Provided(index),
            row: SearchBarRow {
                keyword: provided.keyword.clone(),
                hint: provided.hint.clone(),
                can_delete: provided.can_delete,
                can_open_directly: provided.can_open_directly,
            },
        });
    let history = request.history.iter().map(|keyword| StoredRow {
        source: Source::History,
        row: SearchBarRow {
            keyword: keyword.clone(),
            can_delete: true,
            ..SearchBarRow::default()
        },
    });
    let tags = request.tags.iter().take(TAG_LIMIT).map(|tag| StoredRow {
        source: Source::Tag,
        row: SearchBarRow {
            keyword: tag.tag.clone(),
            hint: tag.hint.clone(),
            ..SearchBarRow::default()
        },
    });
    provided.chain(history).chain(tags).collect()
}

fn load(text: &str, local: bool) -> SearchBarEffect {
    let term = last_word(text, local);
    SearchBarEffect {
        kind: SearchBarEffectKind::LoadSuggestions,
        text: Some(text.to_owned()),
        index: None,
        limit: Some(HISTORY_LIMIT),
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
    text[start..].trim_start_matches(is_kotlin_whitespace)
}

/// The text after a tap on `tag`: the last word becomes the tag's name in a
/// local search, the wrapped tag in an online one, or the namespace itself.
fn picked_tag(text: &str, tag: &str, local: bool) -> String {
    let keyword = if local {
        format!("{} ", tag.split_once(':').map_or(tag, |(_, name)| name))
    } else if tag.ends_with(':') {
        tag.to_owned()
    } else {
        format!(
            "{} ",
            search_rule(SearchRuleKind::WrapTagKeyword, tag.to_owned())
        )
    };
    match word_start(text, local) {
        None => keyword,
        Some(index) => format!(
            "{} {keyword}",
            text[..=index].trim_end_matches(is_kotlin_whitespace)
        ),
    }
}

fn search_rule(kind: SearchRuleKind, input: String) -> String {
    plan_search_rule(&SearchRuleRequest {
        version: SEARCH_RULE_API_VERSION,
        kind,
        input,
        translated_prefix: None,
        translated_tag: None,
    })
    .value
}

/// Kotlin's `Char.isWhitespace` on the JVM, which the original trimmed
/// with: Unicode's `White_Space` without U+0085, and with U+001C to U+001F.
fn is_kotlin_whitespace(character: char) -> bool {
    matches!(character, '\u{1c}'..='\u{1f}') || (character.is_whitespace() && character != '\u{85}')
}

#[cfg(test)]
mod tests;
