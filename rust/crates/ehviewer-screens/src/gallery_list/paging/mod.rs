//! The pages a list has loaded and the loads it may start.
//!
//! Pages are paged in both directions from the first one: the cursors of the
//! first and last loaded page are the keys of a load before and a load after.
//! A load starts when an item shows within [`PREFETCH_DISTANCE`] of an edge
//! whose cursor is still there; one load runs at a time, and a reload
//! supersedes the one in flight. The kind of each load and what it does to the
//! query are `ehviewer_screen_rules::list_paging`'s.

use std::collections::HashSet;

use ehviewer_screen_rules::list_paging::Load;

use super::view::Row;
use crate::env::{FavoriteChange, LoadError};
use crate::gallery_actions::apply_favorite;
use crate::view::RowChanges;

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
    changes: RowChanges,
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
    pub fn new() -> Self {
        Self {
            rows: Vec::new(),
            changes: RowChanges::default(),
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

    /// Which rows changed.
    #[must_use]
    pub const fn row_changes(&self) -> &RowChanges {
        &self.changes
    }

    /// The row at `index` shows something else.
    pub(crate) fn mark(&mut self, index: usize) {
        self.changes.changed(index);
    }

    /// Every row may show something else.
    pub(crate) fn mark_all(&mut self) {
        self.changes.changed_all();
    }

    /// Marks the rows `differs` names.
    pub(crate) fn mark_where(&mut self, differs: impl Fn(&Row) -> bool) {
        for (index, row) in self.rows.iter().enumerate() {
            if differs(row) {
                self.changes.changed(index);
            }
        }
    }

    /// Applies a favorite change to the loaded rows.
    pub fn favorite_changed(&mut self, change: &FavoriteChange) {
        for (index, row) in self.rows.iter_mut().enumerate() {
            if apply_favorite(&mut row.gallery, change) {
                self.changes.changed(index);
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
    /// its page to that side, without the galleries already listed. A failed
    /// load keeps the rows.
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
                self.changes.replaced(self.rows.len());
            }
            (Load::Refresh { .. }, Err(error)) => self.refresh = LoadState::Error(error),
            (Load::Prepend, Ok(page)) => {
                let fresh = self.unlisted(page.rows);
                self.rows.splice(0..0, fresh);
                self.before = page.previous;
                self.prepend = Self::edge(self.before.as_ref());
                self.changes.replaced(self.rows.len());
            }
            (Load::Prepend, Err(error)) => self.prepend = LoadState::Error(error),
            (Load::Append, Ok(page)) => {
                let fresh = self.unlisted(page.rows);
                self.rows.extend(fresh);
                self.after = page.next;
                self.append = Self::edge(self.after.as_ref());
                self.changes.grown(self.rows.len());
            }
            (Load::Append, Err(error)) => self.append = LoadState::Error(error),
        }
    }

    /// The rows of `page` whose gallery the list does not have. A ranking
    /// that shifts between two requests repeats galleries across pages, and
    /// the renderer keys its rows by gallery.
    fn unlisted(&self, mut page: Vec<Row>) -> Vec<Row> {
        let mut seen: HashSet<i64> = self.rows.iter().map(|row| row.gallery.gallery_id).collect();
        page.retain(|row| seen.insert(row.gallery.gallery_id));
        page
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
