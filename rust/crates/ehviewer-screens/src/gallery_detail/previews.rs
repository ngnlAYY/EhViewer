//! The detail page's previews: which preview pages to read, how many at a time,
//! and which previews the grid already has.
//!
//! The page gives the first preview page. A preview that shows without its
//! page loads the pages of its window (`ehviewer_domain::preview_paging`);
//! the pages load at most as many at a time as the download thread setting
//! says, read when the load starts. Every loaded preview is stored in the disk
//! cache when the setting that preloads thumbnails aggressively is on, read
//! when the page lands. The failure of a load shows until its pages are
//! asked for again, and a retry reads every page that failed.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use ehviewer_domain::contracts::{GalleryPreview, GalleryPreviewKind, GalleryPreviewPage};
use ehviewer_domain::preview_paging::{Load, missing_pages, refresh_key, window};
use ehviewer_thumbnail::prefetch::{around, preview_distance};
use ehviewer_thumbnail::request::Request;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use super::{GalleryDetailModel, Message};
use crate::env::{Details, Failure};
use crate::view::RowChanges;

/// How many positions around a shown preview are loaded ahead.
const PREFETCH_LIMIT: i32 = 100;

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

/// The pages a load read.
pub(super) struct Landed {
    /// The grid the load was started for.
    pub(super) grid: u32,
    pub(super) pages: Vec<i32>,
    pub(super) result: Result<Vec<GalleryPreview>, Failure>,
}

/// The previews of one detail page.
pub(super) struct Previews {
    first: GalleryPreviewPage,
    cached: BTreeMap<i32, GalleryPreview>,
    reading: HashSet<i32>,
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

    /// Marks `pages` as being read.
    pub(super) fn begin(&mut self, pages: &[i32]) {
        self.reading.extend(pages.iter().copied());
        for page in pages {
            self.failed.remove(page);
        }
        self.state = LoadState::Loading;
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
        for page in &landed.pages {
            self.reading.remove(page);
        }
        match landed.result {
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
                if self.reading.is_empty() {
                    self.state = self
                        .failed
                        .values()
                        .next()
                        .cloned()
                        .map_or(LoadState::Idle, LoadState::Failed);
                }
                fresh
            }
            Err(failure) => {
                for page in landed.pages {
                    self.failed.insert(page, failure.clone());
                }
                self.state = LoadState::Failed(failure);
                Vec::new()
            }
        }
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

    /// The preview at `position` shows: loads the preview pages it needs.
    pub fn preview_shown(&mut self, position: i32) {
        let mut started = false;
        for (load, key) in self.previews.wanted(position) {
            let pages = self.previews.pages_of(load, key);
            started |= self.load_previews(pages);
        }
        if started {
            self.base.bump();
        }
    }

    /// Loads the previews again after a failure.
    pub fn retry_previews(&mut self) {
        let pages = self.previews.failed_pages();
        if self.load_previews(pages) {
            self.base.bump();
        }
    }

    /// Starts the load of `pages`; whether there were any.
    fn load_previews(&mut self, pages: Vec<i32>) -> bool {
        if pages.is_empty() {
            return false;
        }
        self.previews.begin(&pages);
        let grid = self.previews.grid;
        let threads = self.details.preview_settings().threads;
        let details = Arc::clone(&self.details);
        let (gallery_id, token) = (self.gallery_id, self.token.clone());
        self.base.detach(async move {
            Message::Previews(read(details, grid, gallery_id, token, pages, threads).await)
        });
        true
    }
}

/// Reads `pages` of the gallery's previews, `threads` at a time, in page
/// order.
pub(super) async fn read(
    details: Arc<dyn Details>,
    grid: u32,
    gallery_id: i64,
    token: String,
    pages: Vec<i32>,
    threads: usize,
) -> Landed {
    let gate = Arc::new(Semaphore::new(threads.max(1)));
    let mut tasks = JoinSet::new();
    for (index, page) in pages.iter().copied().enumerate() {
        let details = Arc::clone(&details);
        let token = token.clone();
        let gate = Arc::clone(&gate);
        tasks.spawn(async move {
            let _turn = gate.acquire_owned().await;
            (index, details.previews(gallery_id, token, page).await)
        });
    }
    let mut read = Vec::new();
    let mut result = Ok(());
    while let Some(joined) = tasks.join_next().await {
        match joined {
            Ok((index, Ok(page))) => read.push((index, page.previews)),
            Ok((_, Err(failure))) => {
                result = Err(failure);
                break;
            }
            Err(error) => {
                result = Err(Failure::new(error.to_string()));
                break;
            }
        }
    }
    read.sort_by_key(|(index, _)| *index);
    Landed {
        grid,
        pages,
        result: result.map(|()| {
            read.into_iter()
                .flat_map(|(_, previews)| previews)
                .collect()
        }),
    }
}
