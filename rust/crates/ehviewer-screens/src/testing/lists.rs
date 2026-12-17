//! The lists' side of the host over memory.

use std::sync::Mutex;

use ehviewer_domain::contracts::GalleryPage;
use ehviewer_net::gallery::list_url_parser::GalleryListUrlState;

use super::{Queue, lock};
use crate::env::{ListDisplay, Lists, LoadError, SearchOptions, Work};

/// The lists of the host: the pages a test releases one by one, the queries
/// asked for, and the settings the lists read and write.
pub(crate) struct ScriptedLists {
    pub pages: Queue<Result<GalleryPage, LoadError>>,
    queries: Mutex<Vec<GalleryListUrlState>>,
    pub ex_hentai: Mutex<bool>,
    pub toplist: Mutex<String>,
    pub options: Mutex<SearchOptions>,
    pub translation: Mutex<Option<(String, String)>>,
    pub range: Mutex<i32>,
    pub display: Mutex<ListDisplay>,
}

impl Default for ScriptedLists {
    fn default() -> Self {
        Self {
            pages: Queue::default(),
            queries: Mutex::default(),
            ex_hentai: Mutex::default(),
            toplist: Mutex::new("11".to_owned()),
            options: Mutex::default(),
            translation: Mutex::default(),
            range: Mutex::new(42),
            display: Mutex::default(),
        }
    }
}

impl ScriptedLists {
    /// The search options now stored.
    pub(crate) fn search_options_now(&self) -> SearchOptions {
        *lock(&self.options)
    }

    /// The queries the lists loaded, in order.
    pub(crate) fn queries(&self) -> Vec<GalleryListUrlState> {
        lock(&self.queries).clone()
    }
}

impl Lists for ScriptedLists {
    fn load(&self, query: GalleryListUrlState) -> Work<Result<GalleryPage, LoadError>> {
        lock(&self.queries).push(query);
        let answer = self.pages.next();
        Box::pin(async move { answer.await.expect("an answer") })
    }

    fn ex_hentai(&self) -> bool {
        *lock(&self.ex_hentai)
    }

    fn recent_toplist(&self) -> String {
        lock(&self.toplist).clone()
    }

    fn set_recent_toplist(&self, keyword: &str) {
        keyword.clone_into(&mut lock(&self.toplist));
    }

    fn search_options(&self) -> SearchOptions {
        *lock(&self.options)
    }

    fn set_search_options(&self, options: SearchOptions) {
        *lock(&self.options) = options;
    }

    fn translate_tag(&self, _keyword: &str) -> Option<(String, String)> {
        lock(&self.translation).clone()
    }

    fn random_range(&self) -> i32 {
        *lock(&self.range)
    }

    fn display(&self) -> ListDisplay {
        *lock(&self.display)
    }

    fn set_grid(&self, grid: bool) {
        lock(&self.display).grid = grid;
    }
}
