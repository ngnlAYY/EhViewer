//! The search stores of the host over memory.

use std::sync::Mutex;

use ehviewer_domain::library::QuickSearchSnapshot;
use ehviewer_locks::Locked;
use ehviewer_screen_rules::search_bar::LoadedTag;

use super::Queue;
use crate::env::{Failure, QuickSearch, Searches, Work};

/// A write the search stores received.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Wrote {
    Record(String),
    Delete(String),
    Added(String),
    Removed(i64),
    Order(Vec<(i64, i32)>),
}

/// The search stores of the host, over memory: the history newest first, the
/// tags the dictionary suggests and the quick searches.
pub(crate) struct ScriptedSearches {
    pub history: Mutex<Vec<String>>,
    pub tags: Mutex<Vec<LoadedTag>>,
    pub quick: Mutex<Vec<QuickSearch>>,
    pub refuse_add: Mutex<bool>,
    pub save_progress: Mutex<bool>,
    pub hashes: Queue<Result<String, Failure>>,
    hashed: Mutex<Vec<String>>,
    terms: Mutex<Vec<String>>,
    wrote: Mutex<Vec<Wrote>>,
}

impl Default for ScriptedSearches {
    fn default() -> Self {
        Self {
            history: Mutex::default(),
            tags: Mutex::default(),
            quick: Mutex::default(),
            refuse_add: Mutex::default(),
            save_progress: Mutex::new(true),
            hashes: Queue::default(),
            hashed: Mutex::default(),
            terms: Mutex::default(),
            wrote: Mutex::default(),
        }
    }
}

impl ScriptedSearches {
    /// The writes received, in order.
    pub(crate) fn wrote(&self) -> Vec<Wrote> {
        self.wrote.locked().clone()
    }

    /// The tag terms asked for, in order.
    pub(crate) fn terms(&self) -> Vec<String> {
        self.terms.locked().clone()
    }

    /// The images whose fingerprint was asked for, in order.
    pub(crate) fn hashed(&self) -> Vec<String> {
        self.hashed.locked().clone()
    }
}

/// A quick search of the list `mode`.
pub(crate) fn quick_search(id: i64, name: &str, position: i32, mode: i32) -> QuickSearch {
    QuickSearch {
        id,
        name: name.to_owned(),
        position,
        query: QuickSearchSnapshot {
            mode,
            category: 0x3ff,
            keyword: Some(format!("keyword {id}")),
            advanced_search: 0,
            minimum_rating: 0,
            page_from: 0,
            page_to: 0,
        },
    }
}

impl Searches for ScriptedSearches {
    fn history(&self, prefix: String, limit: u32) -> Work<Vec<String>> {
        let found = self
            .history
            .locked()
            .iter()
            .filter(|query| query.starts_with(prefix.trim()))
            .take(limit as usize)
            .cloned()
            .collect();
        Box::pin(async move { found })
    }

    fn record(&self, query: String) -> Work<()> {
        self.history.locked().insert(0, query.clone());
        self.wrote.locked().push(Wrote::Record(query));
        Box::pin(async {})
    }

    fn delete(&self, query: String) -> Work<()> {
        self.history.locked().retain(|kept| *kept != query);
        self.wrote.locked().push(Wrote::Delete(query));
        Box::pin(async {})
    }

    fn tags(&self, term: &str) -> Vec<LoadedTag> {
        self.terms.locked().push(term.to_owned());
        self.tags.locked().clone()
    }

    fn quick_searches(&self) -> Work<Vec<QuickSearch>> {
        let rows = self.quick.locked().clone();
        Box::pin(async move { rows })
    }

    fn add_quick_search(
        &self,
        query: QuickSearchSnapshot,
        input: String,
        save_progress: bool,
        next: i64,
    ) -> Work<Option<QuickSearch>> {
        let name = if save_progress {
            format!("{}@{next}", input.trim())
        } else {
            input.trim().to_owned()
        };
        self.wrote.locked().push(Wrote::Added(name.clone()));
        let mut rows = self.quick.locked();
        let added = (!*self.refuse_add.locked()).then(|| QuickSearch {
            id: 100 + i64::try_from(rows.len()).unwrap_or_default(),
            name,
            position: i32::try_from(rows.len()).unwrap_or_default(),
            query,
        });
        rows.extend(added.clone());
        Box::pin(async move { added })
    }

    fn remove_quick_search(&self, search: QuickSearch) -> Work<()> {
        self.quick.locked().retain(|row| row.id != search.id);
        self.wrote.locked().push(Wrote::Removed(search.id));
        Box::pin(async {})
    }

    fn save_quick_search_order(&self, searches: Vec<QuickSearch>) -> Work<()> {
        self.wrote.locked().push(Wrote::Order(
            searches.iter().map(|row| (row.id, row.position)).collect(),
        ));
        Box::pin(async {})
    }

    fn save_progress(&self) -> bool {
        *self.save_progress.locked()
    }

    fn set_save_progress(&self, save: bool) {
        *self.save_progress.locked() = save;
    }

    fn image_hash(&self, image: String) -> Work<Result<String, Failure>> {
        self.hashed.locked().push(image);
        let answer = self.hashes.next();
        Box::pin(async move { answer.await.expect("an answer") })
    }
}
