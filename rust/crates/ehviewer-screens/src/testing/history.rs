//! The history screen's side of the host over memory.

use std::sync::Mutex;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_locks::Locked;

use crate::env::{Failure, Histories, HistoryOptions, HistoryPage, Work};

/// What the screen asked of the host, in order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Call {
    First(Option<String>, i32),
    After(Option<String>, i32, i32, i32),
    Delete(i64),
    Clear,
}

/// A history in memory, newest first.
pub(crate) struct ScriptedHistories {
    pub galleries: Mutex<Vec<GalleryItemSummary>>,
    pub options: Mutex<HistoryOptions>,
    /// How many visits were stored.
    pub generation: Mutex<u64>,
    /// The failure the next operation answers with.
    pub failure: Mutex<Option<Failure>>,
    calls: Mutex<Vec<Call>>,
}

impl Default for ScriptedHistories {
    fn default() -> Self {
        Self {
            galleries: Mutex::default(),
            options: Mutex::new(HistoryOptions {
                show_pages: true,
                show_progress: false,
                animate_items: true,
            }),
            generation: Mutex::default(),
            failure: Mutex::default(),
            calls: Mutex::default(),
        }
    }
}

impl ScriptedHistories {
    /// The calls received, in order.
    pub(crate) fn calls(&self) -> Vec<Call> {
        self.calls.locked().clone()
    }

    fn matching(&self, keyword: Option<&str>) -> Vec<GalleryItemSummary> {
        self.galleries
            .locked()
            .iter()
            .filter(|gallery| keyword.is_none_or(|word| gallery.title.contains(word)))
            .cloned()
            .collect()
    }

    fn slice(
        &self,
        keyword: Option<&str>,
        from: usize,
        size: usize,
    ) -> Result<HistoryPage, Failure> {
        if let Some(failure) = self.failure.locked().take() {
            return Err(failure);
        }
        let all = self.matching(keyword);
        let end = (from + size).min(all.len());
        Ok(HistoryPage {
            total: i32::try_from(all.len()).unwrap(),
            next: (end < all.len()).then(|| i32::try_from(end).unwrap()),
            galleries: all[from.min(end)..end].to_vec(),
        })
    }

    fn write(&self, call: Call) -> Result<(), Failure> {
        self.calls.locked().push(call);
        self.failure.locked().take().map_or(Ok(()), Err)
    }
}

impl Histories for ScriptedHistories {
    fn options(&self) -> HistoryOptions {
        *self.options.locked()
    }

    fn generation(&self) -> u64 {
        *self.generation.locked()
    }

    fn first(&self, keyword: Option<String>, size: i32) -> Work<Result<HistoryPage, Failure>> {
        self.calls.locked().push(Call::First(keyword.clone(), size));
        let page = self.slice(keyword.as_deref(), 0, usize::try_from(size).unwrap());
        Box::pin(async move { page })
    }

    fn after(
        &self,
        keyword: Option<String>,
        key: i32,
        size: i32,
        total: i32,
    ) -> Work<Result<HistoryPage, Failure>> {
        self.calls
            .locked()
            .push(Call::After(keyword.clone(), key, size, total));
        let page = self.slice(
            keyword.as_deref(),
            usize::try_from(key).unwrap(),
            usize::try_from(size).unwrap(),
        );
        Box::pin(async move { page })
    }

    fn delete(&self, gallery_id: i64) -> Work<Result<(), Failure>> {
        let result = self.write(Call::Delete(gallery_id));
        if result.is_ok() {
            self.galleries
                .locked()
                .retain(|gallery| gallery.gallery_id != gallery_id);
        }
        Box::pin(async move { result })
    }

    fn clear(&self) -> Work<Result<(), Failure>> {
        let result = self.write(Call::Clear);
        if result.is_ok() {
            self.galleries.locked().clear();
        }
        Box::pin(async move { result })
    }
}
