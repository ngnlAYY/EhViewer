//! The pages a list has loaded and the loads it may start.
//!
//! Pages are paged in both directions from the first one: the cursors of the
//! first and last loaded page are the keys of a load before and a load after.
//! A load starts when an item shows within [`PREFETCH_DISTANCE`] of an edge
//! whose cursor is still there; one load runs at a time, and a reload
//! supersedes the one in flight. The kind of each load and what it does to the
//! query are `ehviewer_domain::screen::list_paging`'s.

use ehviewer_domain::screen::list_paging::Load;

use super::view::Row;
use crate::env::{FavoriteChange, LoadError};

/// The galleries a page of the site shows; the page size the lists are
/// configured with. The site decides how many a page has.
pub const PAGE_SIZE: usize = 25;

/// How close to the first or last loaded item an item shows before the page
/// beyond it loads. It is smaller than a page, so a jump does not load an
/// additional page before it.
pub const PREFETCH_DISTANCE: usize = 20;

/// Where one kind of load stands.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LoadState {
    /// Nothing runs; `end_reached` says whether there is no page that way.
    NotLoading {
        /// Whether no page lies in this direction.
        end_reached: bool,
    },
    /// A load runs.
    Loading,
    /// The last load failed.
    Error(LoadError),
}

impl LoadState {
    const IDLE: Self = Self::NotLoading { end_reached: false };

    /// Whether a load runs.
    #[must_use]
    pub const fn is_loading(&self) -> bool {
        matches!(self, Self::Loading)
    }

    /// Whether nothing runs and the last load did not fail.
    #[must_use]
    pub const fn is_settled(&self) -> bool {
        matches!(self, Self::NotLoading { .. })
    }

    /// Whether there is no page in this direction.
    #[must_use]
    pub const fn end_reached(&self) -> bool {
        matches!(self, Self::NotLoading { end_reached: true })
    }
}

/// A load the list starts.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LoadRequest {
    /// The kind of load.
    pub load: Load,
    /// The key of a load before or after a page: the cursor of the edge page.
    pub key: Option<String>,
}

/// A loaded page: its rows and the cursors of the pages around it.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    /// The page's galleries.
    pub rows: Vec<Row>,
    /// The cursor of the page before.
    pub previous: Option<String>,
    /// The cursor of the page after.
    pub next: Option<String>,
}

/// The loaded rows and the three load states.
#[derive(Debug)]
pub struct Paging {
    rows: Vec<Row>,
    refresh: LoadState,
    prepend: LoadState,
    append: LoadState,
    before: Option<String>,
    after: Option<String>,
    in_flight: bool,
}

impl Paging {
    /// A list with nothing loaded.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            rows: Vec::new(),
            refresh: LoadState::IDLE,
            prepend: LoadState::IDLE,
            append: LoadState::IDLE,
            before: None,
            after: None,
            in_flight: false,
        }
    }

    /// The loaded rows, first page first.
    #[must_use]
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Applies a favorite change to the loaded rows.
    pub fn favorite_changed(&mut self, change: &FavoriteChange) {
        for row in &mut self.rows {
            if row.gallery.gallery_id == change.gallery_id {
                row.gallery.favorite_slot = change.slot;
                row.gallery.favorite_name.clone_from(&change.name);
                row.gallery.favorite_note.clone_from(&change.note);
            }
        }
    }

    /// The state of the first load and of reloads.
    #[must_use]
    pub const fn refresh_state(&self) -> &LoadState {
        &self.refresh
    }

    /// The state of loads before the first page.
    #[must_use]
    pub const fn prepend_state(&self) -> &LoadState {
        &self.prepend
    }

    /// The state of loads after the last page.
    #[must_use]
    pub const fn append_state(&self) -> &LoadState {
        &self.append
    }

    /// Starts a reload. The rows stay until the page arrives; a load before
    /// or after that was running is superseded.
    pub fn begin_refresh(&mut self) -> LoadRequest {
        self.refresh = LoadState::Loading;
        for state in [&mut self.prepend, &mut self.append] {
            if state.is_loading() {
                *state = LoadState::IDLE;
            }
        }
        self.in_flight = true;
        LoadRequest {
            load: Load::Refresh { keyed: false },
            key: None,
        }
    }

    /// The item at `index` shows: starts the load before or after the loaded
    /// pages when it is close to their edge and nothing else loads.
    pub fn item_shown(&mut self, index: usize) -> Option<LoadRequest> {
        if self.in_flight || !self.refresh.is_settled() {
            return None;
        }
        if index < PREFETCH_DISTANCE
            && self.prepend == LoadState::IDLE
            && let Some(key) = self.before.clone()
        {
            return Some(self.begin(Load::Prepend, key));
        }
        let after_index = self.rows.len().saturating_sub(index + 1);
        if after_index < PREFETCH_DISTANCE
            && self.append == LoadState::IDLE
            && let Some(key) = self.after.clone()
        {
            return Some(self.begin(Load::Append, key));
        }
        None
    }

    /// Starts the load that failed: the reload, else the one before, else the
    /// one after the pages.
    pub fn retry(&mut self) -> Option<LoadRequest> {
        if self.in_flight {
            return None;
        }
        if matches!(self.refresh, LoadState::Error(_)) {
            return Some(self.begin_refresh());
        }
        if matches!(self.prepend, LoadState::Error(_)) {
            let key = self.before.clone()?;
            return Some(self.begin(Load::Prepend, key));
        }
        if matches!(self.append, LoadState::Error(_)) {
            let key = self.after.clone()?;
            return Some(self.begin(Load::Append, key));
        }
        None
    }

    /// A load ended. A reload replaces the rows; a load before or after adds
    /// its page to that side. A failed load keeps the rows.
    pub fn landed(&mut self, load: Load, result: Result<Page, LoadError>) {
        self.in_flight = false;
        match (load, result) {
            (Load::Refresh { .. }, Ok(page)) => {
                self.rows = page.rows;
                self.before = page.previous;
                self.after = page.next;
                self.refresh = LoadState::IDLE;
                self.prepend = Self::edge(self.before.as_ref());
                self.append = Self::edge(self.after.as_ref());
            }
            (Load::Refresh { .. }, Err(error)) => self.refresh = LoadState::Error(error),
            (Load::Prepend, Ok(page)) => {
                self.rows.splice(0..0, page.rows);
                self.before = page.previous;
                self.prepend = Self::edge(self.before.as_ref());
            }
            (Load::Prepend, Err(error)) => self.prepend = LoadState::Error(error),
            (Load::Append, Ok(page)) => {
                self.rows.extend(page.rows);
                self.after = page.next;
                self.append = Self::edge(self.after.as_ref());
            }
            (Load::Append, Err(error)) => self.append = LoadState::Error(error),
        }
    }

    fn begin(&mut self, load: Load, key: String) -> LoadRequest {
        match load {
            Load::Prepend => self.prepend = LoadState::Loading,
            _ => self.append = LoadState::Loading,
        }
        self.in_flight = true;
        LoadRequest {
            load,
            key: Some(key),
        }
    }

    const fn edge(cursor: Option<&String>) -> LoadState {
        LoadState::NotLoading {
            end_reached: cursor.is_none(),
        }
    }
}

impl Default for Paging {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
