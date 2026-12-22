//! The paged list the gallery lists and the favorites share: the loaded
//! pages, what each row shows of the host, the pull to refresh and the body
//! and footer the load states give.

use ehviewer_screen_rules::list_paging::Load;
use ehviewer_screen_rules::list_pull::{self, Action, Effect};
use ehviewer_thumbnail::prefetch::{DETAIL_LIST_DISTANCE, THUMB_LIST_DISTANCE, around};

use super::paging::{LoadRequest, LoadState, Page, Paging};
use super::row_meta::RowMeta;
use super::view::{Body, Footer};
use crate::env::{Details, ListDisplay, LoadError};

/// The state of one paged list.
#[derive(Default)]
pub(crate) struct Pager {
    pub(crate) pages: Paging,
    meta: RowMeta,
    /// The display settings the rows were last read with.
    display: ListDisplay,
    /// Whether the refresh indicator of a pull shows.
    pub(crate) refreshing: bool,
    /// What a pull does once the loads settle.
    waiting: Option<Vec<Effect>>,
    /// How many times the list started over without a pull.
    pub(crate) scroll_resets: u64,
    /// Whether the rows stay in view while the reload in flight runs.
    pub(crate) kept: bool,
}

impl Pager {
    pub(crate) fn body(&self) -> Body {
        let empty = self.pages.rows().is_empty();
        match self.pages.refresh_state() {
            LoadState::Loading if !(self.refreshing || (self.kept && !empty)) => Body::Spinner,
            LoadState::Error(error) => Body::Failed(error.clone()),
            LoadState::NotLoading { .. } if empty => Body::Empty,
            _ => Body::Rows,
        }
    }

    pub(crate) fn footer(&self) -> Footer {
        match self.pages.append_state() {
            LoadState::Loading => Footer::Loading,
            LoadState::Error(LoadError::NoHits) | LoadState::NotLoading { .. } => Footer::None,
            LoadState::Error(error) => Footer::Failed(error.clone()),
        }
    }

    /// A load started: a reload that is not a pull and does not keep its
    /// place starts the list over.
    pub(crate) fn started(&mut self, load: Load, keeps_place: bool) {
        if matches!(load, Load::Refresh { .. }) && !keeps_place {
            self.scroll_resets += 1;
        }
    }

    /// A load state changed: a pull that waits for the loads to settle ends.
    pub(crate) fn settle(&mut self) {
        if !self.pages.refresh_state().is_loading() && !self.pages.prepend_state().is_loading() {
            for effect in self.waiting.take().unwrap_or_default() {
                if effect == Effect::HideRefreshing {
                    self.refreshing = false;
                }
            }
        }
    }

    /// A load ended.
    pub(crate) fn landed(&mut self, load: Load, result: Result<Page, LoadError>) {
        if matches!(load, Load::Refresh { .. }) {
            self.kept = false;
        }
        self.pages.landed(load, result);
    }

    /// Reads again what the rows show of the host, under the display settings
    /// `display`, and marks the rows that read differently.
    pub(crate) fn refresh_meta(&mut self, details: &dyn Details, display: ListDisplay) {
        let before: Vec<_> = self.shown_meta().collect();
        self.meta.refresh(
            details,
            self.pages.rows().iter().map(|row| row.gallery.gallery_id),
            display.show_progress,
        );
        if display == self.display {
            let changed: Vec<usize> = self
                .shown_meta()
                .zip(before)
                .enumerate()
                .filter(|(_, (now, before))| now != before)
                .map(|(index, _)| index)
                .collect();
            for index in changed {
                self.pages.mark(index);
            }
        } else {
            self.display = display;
            self.pages.mark_all();
        }
    }

    /// Whether the gallery of a loaded row is in the download list.
    pub(crate) fn downloaded(&self, gallery_id: i64) -> bool {
        self.meta.is_downloaded(gallery_id)
    }

    /// The page the reader stopped at in the gallery of a loaded row, counted
    /// from one, when progress shows and it was read past its first page.
    pub(crate) fn read_progress(&self, gallery_id: i64) -> Option<i32> {
        self.meta.read_progress(gallery_id)
    }

    /// The rows whose covers load while the row at `index` shows: the ones a
    /// few places before and after it, ascending. The grid of thumbnails looks
    /// further than the list with details.
    pub(crate) fn prefetch(&self, index: usize, grid: bool) -> Vec<usize> {
        let count = self.pages.rows().len();
        if index >= count {
            return Vec::new();
        }
        let distance = if grid {
            THUMB_LIST_DISTANCE
        } else {
            DETAIL_LIST_DISTANCE
        };
        let mut places: Vec<usize> = around(index, distance, count)
            .into_iter()
            .flatten()
            .collect();
        places.dedup();
        places
    }

    fn shown_meta(&self) -> impl Iterator<Item = (bool, Option<i32>)> + '_ {
        self.pages.rows().iter().map(|row| {
            let gallery_id = row.gallery.gallery_id;
            (self.downloaded(gallery_id), self.read_progress(gallery_id))
        })
    }
}

/// A screen over a [`Pager`].
pub(crate) trait PagedScreen {
    fn pager_mut(&mut self) -> &mut Pager;

    /// Moves the screen's query for `request` and loads it.
    fn begin(&mut self, request: &LoadRequest);

    /// The screen's reload of a pull.
    fn reload_pulled(&mut self);

    /// Reloads from the start.
    fn refresh(&mut self) {
        let pager = self.pager_mut();
        pager.kept = false;
        let request = pager.pages.begin_refresh();
        self.begin(&request);
    }

    /// Starts the load that failed.
    fn retry_failed(&mut self) {
        if let Some(request) = self.pager_mut().pages.retry() {
            self.begin(&request);
        }
    }

    /// The row at `index` shows; whether that started a load.
    fn load_around(&mut self, index: usize) -> bool {
        let request = self.pager_mut().pages.item_shown(index);
        if let Some(request) = &request {
            self.begin(request);
        }
        request.is_some()
    }

    /// The list was pulled down.
    fn pulled(&mut self) {
        let at_start = self.pager_mut().pages.prepend_state().end_reached();
        let mut effects = list_pull::update(Action::Pulled { at_start }).into_iter();
        while let Some(effect) = effects.next() {
            match effect {
                Effect::ShowRefreshing => self.pager_mut().refreshing = true,
                Effect::Reload => self.reload_pulled(),
                Effect::RetryFailed => self.retry_failed(),
                Effect::AwaitLoads => {
                    self.pager_mut().waiting = Some(effects.by_ref().collect());
                    break;
                }
                Effect::HideRefreshing => self.pager_mut().refreshing = false,
                Effect::OfferPull => {}
            }
        }
    }
}
