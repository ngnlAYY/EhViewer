//! The gallery lists' side of the host over the services.

use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::sync::{Arc, Mutex};

use ehviewer_data::remembered::{AdvancedSearch, Remembered};
use ehviewer_data::session::SessionController;
use ehviewer_data::settings::TypedRead;
use ehviewer_data::{Data, Error};
use ehviewer_domain::contracts::GalleryPage;
use ehviewer_domain::session::Failure;
use ehviewer_domain::settings::catalog::{self, Setting};
use ehviewer_locks::Locked;
use ehviewer_net::gallery::GallerySite;
use ehviewer_net::gallery::list_url_parser::GalleryListUrlState;
use ehviewer_net::tag_translation::namespace;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_screens::env::{
    ALL_CATEGORIES, Advanced, ListDisplay, Lists, LoadError, SearchOptions, Work,
};

use crate::services::TagDatabase;

use super::failure::failure;
use super::settings_read;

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
    fn write(&self, setting: Setting, value: Value) {
        settings_read::write_value(&self.settings, setting.key, Some(value));
    }

    fn signed_in(&self) -> bool {
        self.session.store().has_auth_cookies()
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
        self.data.settings().gallery_site_or_default() == GallerySite::ExHentai
    }

    fn recent_toplist(&self) -> String {
        settings_read::read(&self.settings, |preferences| {
            preferences
                .text(catalog::RECENT_TOPLIST)
                .unwrap_or_default()
                .to_owned()
        })
    }

    fn set_recent_toplist(&self, keyword: &str) {
        self.write(catalog::RECENT_TOPLIST, Value::String(keyword.to_owned()));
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
            language: settings_read::read(&self.settings, |preferences| {
                preferences.number(catalog::LANGUAGE_FILTER)
            }),
            advanced: Advanced {
                flags: *self.flags.locked(),
                minimum_rating: advanced.min_rating,
                page_from: advanced.from_page,
                page_to: advanced.to_page,
            },
        }
    }

    fn set_search_options(&self, options: SearchOptions) {
        *self.flags.locked() = options.advanced.flags;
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
        self.write(catalog::LANGUAGE_FILTER, Value::Integer(options.language));
    }

    fn translate_tag(&self, keyword: &str) -> Option<(String, String)> {
        let shown = settings_read::read(&self.settings, |preferences| {
            preferences.flag(catalog::SHOW_TAG_TRANSLATIONS)
        });
        (shown && self.tags.translatable())
            .then(|| translated(keyword, |prefix, tag| self.tags.translation(prefix, tag)))
    }

    fn random_range(&self) -> i32 {
        let value = RandomState::new().hash_one(());
        i32::try_from(value % RANGES).unwrap_or_default()
    }

    fn random_below(&self, count: usize) -> usize {
        let count = u64::try_from(count).unwrap_or(u64::MAX).max(1);
        let value = RandomState::new().hash_one(());
        usize::try_from(value % count).unwrap_or_default()
    }

    fn display(&self) -> ListDisplay {
        settings_read::read(&self.settings, |preferences| ListDisplay {
            grid: preferences.number(catalog::LIST_MODE) != 0,
            thumb_columns: preferences.number(catalog::THUMB_COLUMNS),
            wide_columns: preferences.number(catalog::DETAIL_SIZE) == 0,
            thumb_size: preferences.number(catalog::LIST_THUMB_SIZE),
            show_pages: preferences.flag(catalog::SHOW_GALLERY_PAGES),
            show_progress: preferences.flag(catalog::SHOW_READING_PROGRESS),
            japanese_title: preferences.flag(catalog::SHOW_JPN_TITLE),
            vote_status: preferences.flag(catalog::SHOW_VOTE_STATUS),
        })
    }
}

#[cfg(test)]
mod tests;
