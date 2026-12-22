//! The loads of the list: the query moves, the request runs, the page lands.

use std::collections::HashSet;
use std::sync::Arc;

use ehviewer_domain::catalog_state::Action as Cursor;
use ehviewer_domain::contracts::{GalleryFavoritesPage, GalleryItemSummary};
use ehviewer_screen_rules::favorites::{self as steps, Action, Effect};
use ehviewer_screen_rules::list_paging::{self, Effect as PagingEffect, Load};
use ehviewer_thumbnail::request::Request;

use super::{Facts, FavoritesModel, Message};
use crate::env::{CloudQuery, Failure, LOCAL_PAGE_SIZE, LoadError, LocalPage};
use crate::gallery_list::pager::{PagedScreen, Pager};
use crate::gallery_list::{LoadRequest, Page, Row};

impl PagedScreen for FavoritesModel {
    fn pager_mut(&mut self) -> &mut Pager {
        &mut self.pager
    }

    /// Moves the query for `request` and loads it.
    fn begin(&mut self, request: &LoadRequest) {
        let keeps_place = self.pager.kept || self.heading().keep_place;
        self.pager.started(request.load, keeps_place);
        let local = steps::update(Action::PagerShown {
            category: self.category,
        })
        .contains(&Effect::PageLocal);
        if local {
            self.begin_local(request);
        } else {
            self.begin_cloud(request);
        }
        self.pager.settle();
    }

    fn reload_pulled(&mut self) {
        self.act(Action::ListPulled, &mut Facts::default());
    }
}

impl FavoritesModel {
    /// The list shows a new query: the search bar comes back into view.
    pub(super) fn query_shown(&mut self) {
        let effects = steps::update(Action::QueryShown {
            category: self.category,
            keyed: self.keyed(),
        });
        if effects.contains(&Effect::ShowSearchBar) {
            self.search_bar_resets += 1;
        }
    }

    /// Reloads from the start while the rows stay in view.
    pub(super) fn reload_in_place(&mut self) {
        if !self.pager.pages.refresh_state().is_loading() {
            self.pager.kept = true;
        }
        let request = self.pager.pages.begin_refresh();
        self.begin(&request);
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
        for effect in steps::update(Action::LocalSourceCreated {
            keyed: self.keyed(),
        }) {
            if effect == Effect::LoadLocalMatches {
                keyword.clone_from(&self.keyword);
            }
        }
        // A reload behind the rows reads as many as are loaded.
        let limit = match request.load {
            Load::Refresh { .. } if self.pager.kept => self.rows().len().max(LOCAL_PAGE_SIZE),
            _ => LOCAL_PAGE_SIZE,
        };
        let (favorites, load) = (Arc::clone(&self.favorites), request.load);
        self.base.spawn(&self.loads, async move {
            Message::Local {
                load,
                result: favorites.local(keyword, offset, limit).await,
            }
        });
    }

    fn begin_cloud(&mut self, request: &LoadRequest) {
        let key = request.key.as_deref();
        for effect in list_paging::update(request.load, false) {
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
        self.base.spawn(&self.loads, async move {
            Message::Cloud {
                load,
                result: favorites.cloud(query).await,
            }
        });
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
            for effect in steps::update(Action::CloudPageLoaded) {
                if effect == Effect::RememberCategories {
                    self.favorites.remember(&page);
                }
            }
            let mut seen: HashSet<i64> = match load {
                Load::Refresh { .. } => HashSet::new(),
                _ => self
                    .rows()
                    .iter()
                    .map(|row| row.gallery.gallery_id)
                    .collect(),
            };
            let mut galleries = page.page.items;
            if steps::update(Action::PagerShown {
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
        self.pager.landed(load, page.map_err(LoadError::Failed));
        if matches!(load, Load::Refresh { .. }) {
            let shown: HashSet<i64> = self
                .rows()
                .iter()
                .map(|row| row.gallery.gallery_id)
                .collect();
            self.selected.retain(|gid| shown.contains(gid));
        }
        self.refresh_row_meta();
        self.rebuild_sheet();
        self.pager.settle();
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
