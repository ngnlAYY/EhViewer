//! The detail page's previews: which preview pages to read, how many at a time,
//! and which previews the grid already has.
//!
//! The page gives the first preview page. A preview that shows without its
//! page asks for the pages of its window (`ehviewer_domain::preview_paging`).
//! Across all of them at most as many pages load at a time as the download
//! thread setting says, read when a load starts; the others wait, the ones
//! asked for last first. The positions in view drop the waiting pages far
//! from them, so a fast scroll reads where it stops and every preview on
//! screen keeps its page. Every loaded preview is stored in the disk cache
//! when the setting that preloads thumbnails aggressively is on, read when the
//! page lands. The failure of a load shows, once no page is loading or
//! waiting, until its pages are asked for again, and a retry reads every page
//! that failed.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::sync::Arc;

use ehviewer_domain::contracts::{GalleryPreview, GalleryPreviewKind, GalleryPreviewPage};
use ehviewer_domain::preview_paging::{Load, missing_pages, refresh_key, window};
use ehviewer_thumbnail::prefetch::{around, preview_distance};
use ehviewer_thumbnail::request::Request;
use tokio::task::JoinSet;

use super::{GalleryDetailModel, Message};
use crate::env::Failure;
use crate::view::RowChanges;

/// How many positions around a shown preview are loaded ahead.
const PREFETCH_LIMIT: i32 = 100;

/// How many preview pages from those in view a waiting page stays wanted.
const KEPT_PAGES: i32 = 2;

/// Whether the previews are loading.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LoadState {
    /// No load runs and none failed.
    Idle,
    /// Preview pages are loading.
    Loading,
    /// Preview pages could not be loaded; a retry loads them again.
    Failed(Failure),
}

/// One position of the grid.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// The position in the gallery, from zero.
    pub position: i32,
    /// The preview's image once its page loaded.
    pub thumbnail: Option<Request>,
}

/// What the load of one preview page read.
pub(super) struct Landed {
    /// The grid the load was started for.
    pub(super) grid: u32,
    pub(super) page: i32,
    pub(super) result: Result<Vec<GalleryPreview>, Failure>,
}

/// The previews of one detail page.
pub(super) struct Previews {
    first: GalleryPreviewPage,
    cached: BTreeMap<i32, GalleryPreview>,
    reading: HashSet<i32>,
    /// The pages that wait for a turn to be read, the next one first.
    queued: VecDeque<i32>,
    state: LoadState,
    /// The pages whose load failed and was not asked for again.
    failed: BTreeMap<i32, Failure>,
    /// Which grid this is: replacing the previews makes another one.
    grid: u32,
    rows: RowChanges,
}

impl Previews {
    /// The previews the detail page gave.
    pub(super) fn new(first: &GalleryPreviewPage) -> Self {
        let mut previews = Self {
            first: first.clone(),
            cached: first
                .previews
                .iter()
                .map(|preview| (preview.position, preview.clone()))
                .collect(),
            reading: HashSet::new(),
            queued: VecDeque::new(),
            state: LoadState::Idle,
            failed: BTreeMap::new(),
            grid: 0,
            rows: RowChanges::default(),
        };
        previews.rows.replaced(previews.total());
        previews
    }

    /// Takes the previews of another page; the grid is another list.
    pub(super) fn replace(&mut self, first: &GalleryPreviewPage) {
        let rows = std::mem::take(&mut self.rows);
        let grid = self.grid.wrapping_add(1);
        *self = Self::new(first);
        self.grid = grid;
        self.rows = rows;
        self.rows.replaced(self.total());
    }

    /// Whether the previews are those of `page`.
    pub(super) fn is_of(&self, page: &GalleryPreviewPage) -> bool {
        self.first == *page
    }

    pub(super) const fn state(&self) -> &LoadState {
        &self.state
    }

    /// How many previews a page holds.
    fn page_size(&self) -> i32 {
        i32::try_from(self.first.previews.len()).unwrap_or(i32::MAX)
    }

    /// How many positions the grid has.
    pub(super) fn total(&self) -> usize {
        usize::try_from(self.first.total).unwrap_or(0)
    }

    /// The position of the gallery with its preview, when loaded.
    pub(super) fn item(&self, position: usize) -> Option<Item> {
        let position = i32::try_from(position)
            .ok()
            .filter(|position| *position < self.first.total)?;
        Some(Item {
            position,
            thumbnail: self.cached.get(&position).map(Request::preview),
        })
    }

    pub(super) const fn row_changes(&self) -> &RowChanges {
        &self.rows
    }

    /// The images to load into the caches while the preview at `index`
    /// shows.
    pub(super) fn prefetch(&self, index: usize) -> Vec<Request> {
        let sprites = self
            .first
            .previews
            .first()
            .is_some_and(|preview| preview.kind == GalleryPreviewKind::V2);
        let mut places: Vec<usize> = around(index, preview_distance(sprites), self.total())
            .into_iter()
            .flatten()
            .collect();
        places.dedup();
        places
            .into_iter()
            .filter_map(|place| {
                let position = i32::try_from(place).ok()?;
                self.cached.get(&position).map(Request::preview)
            })
            .collect()
    }

    /// The load the preview at `position` asks for: its window when it has no
    /// preview yet, else the neighbours within the prefetch distance that
    /// have none.
    pub(super) fn wanted(&self, position: i32) -> Vec<(Load, i32)> {
        let total = self.first.total;
        let size = self.page_size();
        if position < 0 || position >= total || size == 0 {
            return Vec::new();
        }
        if !self.cached.contains_key(&position) {
            let key = refresh_key(Some(position), size).unwrap_or(0);
            return vec![(Load::Refresh, key)];
        }
        let distance = size.min(PREFETCH_LIMIT);
        let mut loads = Vec::new();
        let ahead = (position + 1..=(position + distance).min(total - 1))
            .find(|place| !self.cached.contains_key(place));
        if let Some(key) = ahead {
            loads.push((Load::Append, key));
        }
        let behind = ((position - distance).max(0)..position)
            .rev()
            .find(|place| !self.cached.contains_key(place));
        if let Some(place) = behind {
            loads.push((Load::Prepend, place + 1));
        }
        loads
    }

    /// The pages of the window that are neither stored nor being read.
    pub(super) fn pages_of(&self, load: Load, key: i32) -> Vec<i32> {
        let size = self.page_size();
        let window = window(load, key, size, self.first.total);
        missing_pages(size, window.start, window.end, |position| {
            self.cached.contains_key(&position)
        })
        .unwrap_or_default()
        .into_iter()
        .filter(|page| !self.reading.contains(page))
        .collect()
    }

    /// Puts `pages` before every waiting one; whether any was new.
    fn enqueue(&mut self, pages: &[i32]) -> bool {
        let waiting = self.queued.len();
        self.queued.retain(|page| !pages.contains(page));
        let moved = waiting - self.queued.len();
        let mut added = 0;
        for &page in pages.iter().rev() {
            if !self.reading.contains(&page) && !self.queued.contains(&page) {
                self.queued.push_front(page);
                self.failed.remove(&page);
                added += 1;
            }
        }
        self.settle_state();
        added > moved
    }

    /// Drops the waiting pages far from the positions `first` to `last`.
    fn keep_near(&mut self, first: i32, last: i32) {
        let size = self.page_size();
        let total = self.first.total;
        if size == 0 || total <= 0 {
            return;
        }
        let page_of = |position: i32| position.clamp(0, total - 1) / size;
        let kept = page_of(first) - KEPT_PAGES..=page_of(last) + KEPT_PAGES;
        self.queued.retain(|page| kept.contains(page));
    }

    /// The next page to read while fewer than `threads` are being read.
    fn next_page(&mut self, threads: usize) -> Option<i32> {
        if self.reading.len() >= threads.max(1) {
            return None;
        }
        let page = self.queued.pop_front()?;
        self.reading.insert(page);
        Some(page)
    }

    fn settle_state(&mut self) {
        self.state = if self.reading.is_empty() && self.queued.is_empty() {
            self.failed
                .values()
                .next()
                .cloned()
                .map_or(LoadState::Idle, LoadState::Failed)
        } else {
            LoadState::Loading
        };
    }

    /// The pages a retry reads: every one whose load failed, while the
    /// failure shows.
    pub(super) fn failed_pages(&self) -> Vec<i32> {
        if matches!(self.state, LoadState::Failed(_)) {
            self.failed.keys().copied().collect()
        } else {
            Vec::new()
        }
    }

    /// Stores what a load read; returns the previews that are new. A load of
    /// a replaced grid is dropped. A failure stays until its pages are asked
    /// for again.
    pub(super) fn landed(&mut self, landed: Landed) -> Vec<GalleryPreview> {
        if landed.grid != self.grid {
            return Vec::new();
        }
        self.reading.remove(&landed.page);
        let fresh = match landed.result {
            Ok(previews) => {
                let mut fresh = Vec::new();
                for preview in previews {
                    let old = self.cached.insert(preview.position, preview.clone());
                    if old.as_ref() != Some(&preview)
                        && let Some(row) = usize::try_from(preview.position)
                            .ok()
                            .filter(|row| *row < self.total())
                    {
                        self.rows.changed(row);
                    }
                    if old.is_none() {
                        fresh.push(preview);
                    }
                }
                fresh
            }
            Err(failure) => {
                self.failed.insert(landed.page, failure);
                Vec::new()
            }
        };
        self.settle_state();
        fresh
    }
}

impl GalleryDetailModel {
    /// The images to load into the caches while the preview at `index` shows.
    #[must_use]
    pub fn prefetch(&self, index: usize) -> Vec<Request> {
        self.previews.prefetch(index)
    }

    /// How many positions the preview grid has.
    #[must_use]
    pub fn preview_count(&self) -> usize {
        self.previews.total()
    }

    /// The preview at `position` of the grid; `None` past its end.
    #[must_use]
    pub fn preview(&self, position: usize) -> Option<Item> {
        self.previews.item(position)
    }

    /// Which positions of the preview grid changed.
    #[must_use]
    pub const fn preview_changes(&self) -> &RowChanges {
        self.previews.row_changes()
    }

    /// The grid shows the positions `first` to `last`: drops the waiting
    /// preview pages far from them.
    pub fn previews_in_view(&mut self, first: i32, last: i32) {
        self.previews.keep_near(first, last);
    }

    /// The preview at `position` shows: loads the preview pages it needs.
    pub fn preview_shown(&mut self, position: i32) {
        let mut pages = Vec::new();
        for (load, key) in self.previews.wanted(position) {
            for page in self.previews.pages_of(load, key) {
                if !pages.contains(&page) {
                    pages.push(page);
                }
            }
        }
        self.load_previews(&pages);
    }

    /// Loads the previews again after a failure.
    pub fn retry_previews(&mut self) {
        let pages = self.previews.failed_pages();
        self.load_previews(&pages);
    }

    /// Queues the load of `pages` and starts what has a turn.
    fn load_previews(&mut self, pages: &[i32]) {
        if self.previews.enqueue(pages) {
            self.base.bump();
        }
        self.start_previews();
    }

    /// Reads waiting preview pages while the thread setting gives them turns.
    pub(super) fn start_previews(&mut self) {
        let threads = self.details.preview_settings().threads;
        while let Some(page) = self.previews.next_page(threads) {
            let grid = self.previews.grid;
            let details = Arc::clone(&self.details);
            let (gallery_id, token) = (self.gallery_id, self.token.clone());
            self.base.detach(async move {
                // A task of its own, so a panic inside the read fails its page
                // and gives the turn back; leaving the screen still aborts it.
                let mut read = JoinSet::new();
                read.spawn(async move { details.previews(gallery_id, token, page).await });
                let result = read
                    .join_next()
                    .await
                    .expect("one read was spawned")
                    .map_err(|error| Failure::new(error.to_string()))
                    .and_then(|read| read)
                    .map(|read| read.previews);
                Message::Previews(Landed { grid, page, result })
            });
        }
    }
}
