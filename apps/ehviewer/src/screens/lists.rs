//! The gallery lists' side of the host over the services.

use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::sync::{Arc, Mutex, PoisonError};

use ehviewer_data::remembered::{AdvancedSearch, Remembered};
use ehviewer_data::session::SessionController;
use ehviewer_data::{Data, Error};
use ehviewer_domain::contracts::GalleryPage;
use ehviewer_domain::session::Failure;
use ehviewer_domain::settings::catalog;
use ehviewer_net::gallery::GallerySite;
use ehviewer_net::gallery::list_url_parser::GalleryListUrlState;
use ehviewer_net::tag_translation::namespace;
use ehviewer_preferences::preferences::{Preferences, Value};
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_screens::env::{
    ALL_CATEGORIES, Advanced, ListDisplay, Lists, LoadError, SearchOptions, Work,
};

use crate::services::TagDatabase;

use super::failure::failure;

const RECENT_TOPLIST: &str = catalog::RECENT_TOPLIST.key;
const LANGUAGE_FILTER: &str = catalog::LANGUAGE_FILTER.key;
const SHOW_TAG_TRANSLATIONS: &str = catalog::SHOW_TAG_TRANSLATIONS.key;
const LIST_MODE: &str = catalog::LIST_MODE.key;
const THUMB_COLUMNS: &str = catalog::THUMB_COLUMNS.key;
const DETAIL_SIZE: &str = catalog::DETAIL_SIZE.key;
const LIST_THUMB_SIZE: &str = catalog::LIST_THUMB_SIZE.key;
const SHOW_GALLERY_PAGES: &str = catalog::SHOW_GALLERY_PAGES.key;
const SHOW_READING_PROGRESS: &str = catalog::SHOW_READING_PROGRESS.key;
const SHOW_JPN_TITLE: &str = catalog::SHOW_JPN_TITLE.key;
const SHOW_VOTE_STATUS: &str = catalog::SHOW_VOTE_STATUS.key;
/// The toplist the toplist screen opens until another is picked.
const DEFAULT_TOPLIST: &str = "11";
/// The namespace names are stored under this prefix.
const NAMESPACE_NAMES: &str = "n";
/// The range selector of a shuffle is one of this many values.
const RANGES: u64 = 100;

/// The lists' pages, settings and tag dictionary over the services.
pub(super) struct Library {
    pub data: Arc<Data>,
    pub session: Arc<SessionController>,
    pub settings: SharedPreferences,
    pub tags: Arc<TagDatabase>,
    /// The category and the advanced options, which outlive the process.
    pub remembered: Arc<Remembered>,
    /// The advanced options' search-in flags, which do not.
    pub flags: Arc<Mutex<i32>>,
}

impl Library {
    fn read<T>(&self, pick: impl FnOnce(&Preferences) -> Option<T>) -> Option<T> {
        self.settings
            .read()
            .ok()
            .and_then(|preferences| pick(&preferences))
    }

    fn write(&self, key: &str, value: Value) {
        let stored = self.settings.change(|preferences| {
            preferences.set(key.to_owned(), value);
        });
        if let Err(error) = stored {
            log::error!("setting {key}: {error}");
        }
    }

    fn integer(&self, key: &str, default: i32) -> i32 {
        self.read(|preferences| match preferences.get(key) {
            Some(Value::Integer(value)) => Some(*value),
            _ => None,
        })
        .unwrap_or(default)
    }

    fn boolean(&self, key: &str, default: bool) -> bool {
        self.read(|preferences| match preferences.get(key) {
            Some(Value::Boolean(value)) => Some(*value),
            _ => None,
        })
        .unwrap_or(default)
    }

    fn signed_in(&self) -> bool {
        self.session
            .store()
            .snapshot()
            .is_ok_and(|snapshot| snapshot.has_auth_cookies)
    }
}

/// Why a page did not load.
fn failed(error: Error) -> LoadError {
    match error {
        Error::Engine(ehviewer_engine::Error::Failure(Failure::NoHits)) => LoadError::NoHits,
        other => LoadError::Failed(failure(other)),
    }
}

/// The translated namespace and tag of `keyword`: what `lookup` knows, the
/// original text of what it does not.
fn translated(keyword: &str, lookup: impl Fn(&str, &str) -> Option<String>) -> (String, String) {
    let tag = keyword.split_once(':').map_or(keyword, |(_, tag)| tag);
    let prefix = keyword
        .strip_suffix(tag)
        .map_or("", |prefix| prefix.trim_end_matches(':'));
    (
        lookup(NAMESPACE_NAMES, prefix).unwrap_or_else(|| prefix.to_owned()),
        namespace(prefix)
            .and_then(|code| lookup(code, tag))
            .unwrap_or_else(|| tag.to_owned()),
    )
}

impl Lists for Library {
    fn load(&self, query: GalleryListUrlState) -> Work<Result<GalleryPage, LoadError>> {
        let data = Arc::clone(&self.data);
        let signed_in = self.signed_in();
        Box::pin(async move {
            let url = data.list_url(&query, signed_in).map_err(failed)?;
            data.gallery_list(&url).await.map_err(failed)
        })
    }

    fn ex_hentai(&self) -> bool {
        matches!(
            self.data.settings().gallery_site(),
            Ok(GallerySite::ExHentai)
        )
    }

    fn recent_toplist(&self) -> String {
        self.read(|preferences| match preferences.get(RECENT_TOPLIST) {
            Some(Value::String(keyword)) => Some(keyword.clone()),
            _ => None,
        })
        .unwrap_or_else(|| DEFAULT_TOPLIST.to_owned())
    }

    fn set_recent_toplist(&self, keyword: &str) {
        self.write(RECENT_TOPLIST, Value::String(keyword.to_owned()));
    }

    fn search_options(&self) -> SearchOptions {
        let advanced = self
            .remembered
            .advanced_search()
            .ok()
            .flatten()
            .unwrap_or_default();
        SearchOptions {
            category: self
                .remembered
                .search_category()
                .ok()
                .flatten()
                .unwrap_or(ALL_CATEGORIES),
            language: self
                .read(|preferences| match preferences.get(LANGUAGE_FILTER) {
                    Some(Value::Integer(language)) => Some(*language),
                    _ => None,
                })
                .unwrap_or(-1),
            advanced: Advanced {
                flags: *self.flags.lock().unwrap_or_else(PoisonError::into_inner),
                minimum_rating: advanced.min_rating,
                page_from: advanced.from_page,
                page_to: advanced.to_page,
            },
        }
    }

    fn set_search_options(&self, options: SearchOptions) {
        *self.flags.lock().unwrap_or_else(PoisonError::into_inner) = options.advanced.flags;
        let stored = self
            .remembered
            .set_search_category(options.category)
            .and_then(|()| {
                self.remembered.set_advanced_search(AdvancedSearch {
                    min_rating: options.advanced.minimum_rating,
                    from_page: options.advanced.page_from,
                    to_page: options.advanced.page_to,
                })
            });
        if let Err(error) = stored {
            log::error!("search options: {error}");
        }
        self.write(LANGUAGE_FILTER, Value::Integer(options.language));
    }

    fn translate_tag(&self, keyword: &str) -> Option<(String, String)> {
        let shown = self.read(|preferences| match preferences.get(SHOW_TAG_TRANSLATIONS) {
            Some(Value::Boolean(shown)) => Some(*shown),
            _ => None,
        });
        (shown == Some(true) && self.tags.initialized())
            .then(|| translated(keyword, |prefix, tag| self.tags.translation(prefix, tag)))
    }

    fn random_range(&self) -> i32 {
        let value = RandomState::new().hash_one(());
        i32::try_from(value % RANGES).unwrap_or_default()
    }

    fn display(&self) -> ListDisplay {
        let defaults = ListDisplay::default();
        ListDisplay {
            grid: self.integer(LIST_MODE, 0) != 0,
            thumb_columns: self.integer(THUMB_COLUMNS, defaults.thumb_columns),
            wide_columns: self.integer(DETAIL_SIZE, 0) == 0,
            thumb_size: self.integer(LIST_THUMB_SIZE, defaults.thumb_size),
            show_pages: self.boolean(SHOW_GALLERY_PAGES, defaults.show_pages),
            show_progress: self.boolean(SHOW_READING_PROGRESS, defaults.show_progress),
            japanese_title: self.boolean(SHOW_JPN_TITLE, defaults.japanese_title),
            vote_status: self.boolean(SHOW_VOTE_STATUS, defaults.vote_status),
        }
    }

    fn set_grid(&self, grid: bool) {
        self.write(LIST_MODE, Value::Integer(i32::from(grid)));
    }
}

#[cfg(test)]
mod tests;
