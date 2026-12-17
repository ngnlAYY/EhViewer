//! The loads of the list: the query moves, the request runs, the page lands.

use std::sync::Arc;

use ehviewer_domain::catalog_state::{Action as Cursor, Neighbors, toplist_neighbors};
use ehviewer_domain::contracts::{GalleryItemSummary, GalleryPage};
use ehviewer_screen_rules::list_paging::{self, Effect as PagingEffect, Load};
use ehviewer_screen_rules::list_pull::Effect as Pull;
use ehviewer_thumbnail::request::Request;

use super::paging::{LoadRequest, LoadState, Page};
use super::view::{Body, Mode, Row};
use super::{GalleryListModel, Message, query};
use crate::env::LoadError;

impl GalleryListModel {
    pub(super) fn mode(&self) -> Mode {
        Mode::from_code(self.query.mode).unwrap_or(Mode::Normal)
    }

    pub(super) fn body(&self) -> Body {
        match self.pages.refresh_state() {
            LoadState::Loading if !self.pulling.refreshing => Body::Spinner,
            LoadState::Error(error) => Body::Failed(error.clone()),
            LoadState::NotLoading { .. } if self.pages.rows().is_empty() => Body::Empty,
            _ => Body::Rows,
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
        if matches!(request.load, Load::Refresh { .. }) && !self.pulling.refreshing {
            self.scroll_resets += 1;
        }
        let key = request.key.as_deref();
        let mut neighbors = None;
        for effect in list_paging::plan(request.load, self.mode() == Mode::Toplist) {
            match effect {
                PagingEffect::GoToPage => {
                    if let Some(page) = key.and_then(|key| key.parse().ok()) {
                        query::navigate(&mut self.query, &Cursor::Page(page));
                    }
                }
                PagingEffect::IndexBefore | PagingEffect::IndexAfter => {
                    let index = Cursor::Index {
                        cursor: key.map(str::to_owned),
                        forward: effect == PagingEffect::IndexAfter,
                    };
                    query::navigate(&mut self.query, &index);
                }
                PagingEffect::LoadNumberedPage => {
                    neighbors = Some(toplist_neighbors(query::page(&self.query)));
                }
                PagingEffect::LoadLinkedPage => {}
            }
        }
        let (lists, query, load) = (Arc::clone(&self.lists), self.query.clone(), request.load);
        self.scope.spawn(&self.loads, async move {
            Message::Loaded {
                load,
                neighbors,
                result: lists.load(query).await,
            }
        });
        self.states_changed();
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

    pub(super) fn landed(
        &mut self,
        load: Load,
        neighbors: Option<Neighbors>,
        result: Result<GalleryPage, LoadError>,
    ) {
        let ex_hentai = self.lists.ex_hentai();
        let result = result.map(|page| {
            let (previous, next) = neighbors.map_or((page.previous, page.next), |near| {
                (
                    near.previous.map(|page| page.to_string()),
                    near.next.map(|page| page.to_string()),
                )
            });
            Page {
                rows: page
                    .items
                    .into_iter()
                    .map(|gallery| row(gallery, ex_hentai))
                    .collect(),
                previous,
                next,
            }
        });
        self.pages.landed(load, result);
        self.refresh_row_meta();
        self.states_changed();
    }
}

fn row(gallery: GalleryItemSummary, ex_hentai: bool) -> Row {
    Row {
        thumbnail: Request::gallery(&gallery.thumbnail_key, ex_hentai, None),
        gallery,
    }
}
