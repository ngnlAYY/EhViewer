//! The loads of the list: the query moves, the request runs, the page lands.

use std::collections::HashSet;
use std::sync::Arc;

use ehviewer_domain::catalog_state::Action as Cursor;
use ehviewer_domain::contracts::{GalleryFavoritesPage, GalleryItemSummary};
use ehviewer_screen_rules::favorites::{self as steps, Action, Effect};
use ehviewer_screen_rules::list_paging::{self, Effect as PagingEffect, Load};
use ehviewer_screen_rules::list_pull::Effect as Pull;
use ehviewer_thumbnail::request::Request;

use super::{FavoritesModel, Message};
use crate::env::{CloudQuery, Failure, LoadError, LocalPage};
use crate::gallery_list::{LoadRequest, Page, Row};

impl FavoritesModel {
    /// The list shows a new query: the search bar comes back into view.
    pub(super) fn query_shown(&mut self) {
        let effects = steps::plan(Action::QueryShown {
            category: self.category,
            keyed: self.keyed(),
        });
        if effects.contains(&Effect::ShowSearchBar) {
            self.search_bar_resets += 1;
        }
    }

    pub(super) fn refresh(&mut self) {
        let request = self.pages.begin_refresh();
        self.begin(&request);
    }

    pub(super) fn retry_failed(&mut self) {
        if let Some(request) = self.pages.retry() {
            self.begin(&request);
        }
    }

    /// Moves the query for `request` and loads it.
    pub(super) fn begin(&mut self, request: &LoadRequest) {
        if matches!(request.load, Load::Refresh { .. }) && !self.heading().keep_place {
            self.scroll_resets += 1;
        }
        let local = steps::plan(Action::PagerShown {
            category: self.category,
        })
        .contains(&Effect::PageLocal);
        if local {
            self.begin_local(request);
        } else {
            self.begin_cloud(request);
        }
        self.states_changed();
    }

    fn begin_local(&mut self, request: &LoadRequest) {
        let offset = match request.load {
            Load::Append => request
                .key
                .as_deref()
                .and_then(|key| key.parse().ok())
                .unwrap_or_default(),
            _ => 0,
        };
        let mut keyword = None;
        for effect in steps::plan(Action::LocalSourceCreated {
            keyed: self.keyed(),
        }) {
            if effect == Effect::LoadLocalMatches {
                keyword.clone_from(&self.keyword);
            }
        }
        let (favorites, load) = (Arc::clone(&self.favorites), request.load);
        self.scope.spawn(&self.loads, async move {
            Message::Local {
                load,
                result: favorites.local(keyword, offset).await,
            }
        });
    }

    fn begin_cloud(&mut self, request: &LoadRequest) {
        let key = request.key.as_deref();
        for effect in list_paging::plan(request.load, false) {
            if let PagingEffect::IndexBefore | PagingEffect::IndexAfter = effect {
                let index = Cursor::Index {
                    cursor: key.map(str::to_owned),
                    forward: effect == PagingEffect::IndexAfter,
                };
                self.navigation = self.navigation.apply(&index);
            }
        }
        let query = CloudQuery {
            category: self.category.id(),
            keyword: self.keyword.clone(),
            navigation: self.navigation.clone(),
        };
        let (favorites, load) = (Arc::clone(&self.favorites), request.load);
        self.scope.spawn(&self.loads, async move {
            Message::Cloud {
                load,
                result: favorites.cloud(query).await,
            }
        });
    }

    /// A load state changed: a pull that waits for the loads to settle ends.
    pub(super) fn states_changed(&mut self) {
        if !self.pages.refresh_state().is_loading() && !self.pages.prepend_state().is_loading() {
            for effect in self.pulling.waiting.take().unwrap_or_default() {
                if effect == Pull::HideRefreshing {
                    self.pulling.refreshing = false;
                }
            }
        }
    }

    pub(super) fn landed_local(&mut self, load: Load, result: Result<LocalPage, Failure>) {
        let ex_hentai = self.lists.ex_hentai();
        let page = result.map(|page| Page {
            rows: rows(page.galleries, ex_hentai),
            previous: None,
            next: page.next.map(|next| next.to_string()),
        });
        self.landed(load, page);
    }

    pub(super) fn landed_cloud(
        &mut self,
        load: Load,
        result: Result<GalleryFavoritesPage, Failure>,
    ) {
        let ex_hentai = self.lists.ex_hentai();
        let page = result.map(|page| {
            for effect in steps::plan(Action::CloudPageLoaded) {
                if effect == Effect::RememberCategories {
                    self.favorites.remember(&page);
                }
            }
            let mut seen: HashSet<i64> = match load {
                Load::Refresh { .. } => HashSet::new(),
                _ => self
                    .pages
                    .rows()
                    .iter()
                    .map(|row| row.gallery.gallery_id)
                    .collect(),
            };
            let mut galleries = page.page.items;
            if steps::plan(Action::PagerShown {
                category: self.category,
            })
            .contains(&Effect::DropRepeatedGalleries)
            {
                galleries.retain(|gallery| seen.insert(gallery.gallery_id));
            }
            Page {
                rows: rows(galleries, ex_hentai),
                previous: page.page.previous,
                next: page.page.next,
            }
        });
        self.landed(load, page);
    }

    fn landed(&mut self, load: Load, page: Result<Page, Failure>) {
        self.pages.landed(load, page.map_err(LoadError::Failed));
        if matches!(load, Load::Refresh { .. }) {
            let shown: HashSet<i64> = self
                .pages
                .rows()
                .iter()
                .map(|row| row.gallery.gallery_id)
                .collect();
            self.selected.retain(|gid| shown.contains(gid));
        }
        self.refresh_row_meta();
        self.states_changed();
    }
}

fn rows(galleries: Vec<GalleryItemSummary>, ex_hentai: bool) -> Vec<Row> {
    galleries
        .into_iter()
        .map(|gallery| Row {
            thumbnail: Request::gallery(&gallery.thumbnail_key, ex_hentai, None),
            gallery,
        })
        .collect()
}
