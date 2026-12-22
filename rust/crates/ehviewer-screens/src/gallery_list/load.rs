//! The loads of the list: the query moves, the request runs, the page lands.

use std::sync::Arc;

use ehviewer_domain::catalog_state::{Action as Cursor, Neighbors, toplist_neighbors};
use ehviewer_domain::contracts::{GalleryItemSummary, GalleryPage};
use ehviewer_screen_rules::gallery_list as steps;
use ehviewer_screen_rules::list_paging::{self, Effect as PagingEffect, Load};
use ehviewer_thumbnail::request::Request;

use super::pager::{PagedScreen, Pager};
use super::paging::{LoadRequest, Page};
use super::view::{Mode, Row};
use super::{Facts, GalleryListModel, Message, query};
use crate::env::LoadError;

impl GalleryListModel {
    pub(super) fn mode(&self) -> Mode {
        Mode::from_code(self.query.mode).unwrap_or(Mode::Normal)
    }
}

impl PagedScreen for GalleryListModel {
    fn pager_mut(&mut self) -> &mut Pager {
        &mut self.pager
    }

    fn reload_pulled(&mut self) {
        self.act(&steps::Action::ListPulled, &mut Facts::default());
    }

    /// Moves the query for `request` and loads it.
    fn begin(&mut self, request: &LoadRequest) {
        self.pager.started(request.load, self.pager.refreshing);
        let key = request.key.as_deref();
        let mut neighbors = None;
        for effect in list_paging::update(request.load, self.mode() == Mode::Toplist) {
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
        self.base.spawn(&self.loads, async move {
            Message::Loaded {
                load,
                neighbors,
                result: lists.load(query).await,
            }
        });
        self.pager.settle();
    }
}

impl GalleryListModel {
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
        self.pager.landed(load, result);
        self.refresh_row_meta();
        self.pager.settle();
    }
}

fn row(gallery: GalleryItemSummary, ex_hentai: bool) -> Row {
    Row {
        thumbnail: Request::gallery(&gallery.thumbnail_key, ex_hentai, None),
        gallery,
    }
}
