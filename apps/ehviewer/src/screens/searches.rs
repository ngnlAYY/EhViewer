//! The search screens' side of the host over the services.

use std::io;
use std::sync::Arc;

use ehviewer_data::Data;
use ehviewer_data::search_history::SearchHistory;
use ehviewer_domain::library::QuickSearchSnapshot;
use ehviewer_domain::screen::search_bar::{LoadedTag, TAG_LIMIT};
use ehviewer_domain::settings::catalog;
use ehviewer_effects::port::Effects;
use ehviewer_effects::request::Uri;
use ehviewer_net::gallery::image_hash::sha1_hex;
use ehviewer_net::tag_translation::Query;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_screens::env::{Failure, QuickSearch, Searches, Work};
use ehviewer_storage::lists;

use crate::services::TagDatabase;

const SAVE_PROGRESS: &str = catalog::QS_SAVE_PROGRESS.key;
const SHOW_TAG_TRANSLATIONS: &str = catalog::SHOW_TAG_TRANSLATIONS.key;

/// The recorded searches, the quick searches, the tag dictionary and the
/// picked image's file over the services.
pub(super) struct Stores {
    pub data: Arc<Data>,
    pub history: Option<Arc<SearchHistory>>,
    pub tags: Arc<TagDatabase>,
    pub settings: SharedPreferences,
    pub effects: Arc<dyn Effects>,
}

/// Runs a call of a store, which blocks, off the runtime's workers; a panic
/// of the call resumes on the caller.
fn blocking<T: Send + 'static>(call: impl FnOnce() -> T + Send + 'static) -> Work<T> {
    Box::pin(async move {
        match tokio::task::spawn_blocking(call).await {
            Ok(value) => value,
            Err(error) => std::panic::resume_unwind(error.into_panic()),
        }
    })
}

/// Logs the error of a store, whose texts carry no stored value.
fn logged<T>(what: &str, result: Result<T, ehviewer_data::Error>) -> Option<T> {
    result.map_err(|error| log::error!("{what}: {error}")).ok()
}

fn stored(search: lists::QuickSearch) -> Option<QuickSearch> {
    Some(QuickSearch {
        id: search.id?,
        name: search.name,
        position: search.position,
        query: QuickSearchSnapshot {
            mode: search.mode,
            category: search.category,
            keyword: search.keyword,
            advanced_search: search.advance_search,
            minimum_rating: search.min_rating,
            page_from: search.page_from,
            page_to: search.page_to,
        },
    })
}

fn row(search: QuickSearch) -> lists::QuickSearch {
    lists::QuickSearch {
        id: Some(search.id),
        name: search.name,
        mode: search.query.mode,
        category: search.query.category,
        keyword: search.query.keyword,
        advance_search: search.query.advanced_search,
        min_rating: search.query.minimum_rating,
        page_from: search.query.page_from,
        page_to: search.query.page_to,
        position: search.position,
    }
}

impl Stores {
    fn boolean(&self, key: &str, default: bool) -> bool {
        self.settings
            .read()
            .ok()
            .and_then(|preferences| match preferences.get(key) {
                Some(Value::Boolean(value)) => Some(*value),
                _ => None,
            })
            .unwrap_or(default)
    }
}

impl Searches for Stores {
    fn history(&self, prefix: String, limit: u32) -> Work<Vec<String>> {
        let history = self.history.clone();
        blocking(move || {
            history
                .and_then(|history| logged("search history", history.suggestions(&prefix, limit)))
                .unwrap_or_default()
        })
    }

    fn record(&self, query: String) -> Work<()> {
        let history = self.history.clone();
        blocking(move || {
            history.and_then(|history| logged("search history", history.record(&query)));
        })
    }

    fn delete(&self, query: String) -> Work<()> {
        let history = self.history.clone();
        blocking(move || {
            history.and_then(|history| logged("search history", history.delete(&query)));
        })
    }

    fn tags(&self, term: &str) -> Vec<LoadedTag> {
        let request = Query {
            keyword: term.to_owned(),
            translate: self.boolean(SHOW_TAG_TRANSLATIONS, false),
            limit: TAG_LIMIT,
        };
        self.tags
            .suggest(&request)
            .into_iter()
            .map(|suggestion| LoadedTag {
                tag: suggestion.tag,
                hint: suggestion.hint,
            })
            .collect()
    }

    fn quick_searches(&self) -> Work<Vec<QuickSearch>> {
        let data = Arc::clone(&self.data);
        blocking(move || {
            logged("quick searches", data.quick_searches())
                .map(|rows| rows.into_iter().filter_map(stored).collect())
                .unwrap_or_default()
        })
    }

    fn add_quick_search(
        &self,
        query: QuickSearchSnapshot,
        input: String,
        save_progress: bool,
        next: i64,
    ) -> Work<Option<QuickSearch>> {
        let data = Arc::clone(&self.data);
        blocking(move || {
            match logged(
                "quick search",
                data.add_quick_search(&query, &input, save_progress, next),
            )? {
                ehviewer_data::quick_searches::Added::Stored(search) => stored(search),
                ehviewer_data::quick_searches::Added::Refused(_) => None,
            }
        })
    }

    fn remove_quick_search(&self, search: QuickSearch) -> Work<()> {
        let data = Arc::clone(&self.data);
        blocking(move || {
            logged("quick search", data.remove_quick_search(&row(search)));
        })
    }

    fn save_quick_search_order(&self, searches: Vec<QuickSearch>) -> Work<()> {
        let data = Arc::clone(&self.data);
        blocking(move || {
            let rows: Vec<lists::QuickSearch> = searches.into_iter().map(row).collect();
            logged("quick searches", data.save_quick_search_order(&rows));
        })
    }

    fn save_progress(&self) -> bool {
        self.boolean(SAVE_PROGRESS, true)
    }

    fn set_save_progress(&self, save: bool) {
        let stored = self.settings.change(|preferences| {
            preferences.set(SAVE_PROGRESS.to_owned(), Value::Boolean(save));
        });
        logged("setting", stored.map_err(ehviewer_data::Error::from));
    }

    fn image_hash(&self, image: String) -> Work<Result<String, Failure>> {
        let effects = Arc::clone(&self.effects);
        blocking(move || {
            effects
                .open_for_read(&Uri::new(image))
                .and_then(sha1_hex)
                .map_err(|error: io::Error| Failure::new(error.to_string()))
        })
    }
}

#[cfg(test)]
mod tests;
