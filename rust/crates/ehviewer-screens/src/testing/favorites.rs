//! The favorites screen's side of the host over memory.

use std::ops::Range;
use std::sync::Mutex;

use ehviewer_domain::contracts::{GalleryFavoritesPage, GalleryItemSummary};
use ehviewer_domain::favorite_batch::Plan;
use ehviewer_locks::Locked;

use super::{Queue, gallery, page};
use crate::env::{CloudQuery, Failure, Favorites, LocalPage, Work};

/// What the screen asked of the host, in order.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Call {
    Recent(i32),
    Local(Option<String>, usize),
    Cloud(CloudQuery),
    Remember(Vec<i32>),
    Batch {
        plan: Plan,
        gids: Vec<i64>,
        source: i32,
        destination: Option<i32>,
    },
}

/// A favorites page of the galleries `gids` with the cursors around it; the
/// ten categories hold `10 * (n + 1)` galleries each.
pub(crate) fn cloud_page(
    gids: Range<i64>,
    previous: Option<&str>,
    next: Option<&str>,
) -> GalleryFavoritesPage {
    GalleryFavoritesPage {
        categories: (0..10).map(|n| format!("Shelf {n}")).collect(),
        counts: (0..10).map(|n| 10 * (n + 1)).collect(),
        page: page(gids, previous, next),
    }
}

/// The favorites of the host: the local ones in memory, the cloud pages and
/// the batch results a test releases one by one.
pub(crate) struct ScriptedFavorites {
    calls: Mutex<Vec<Call>>,
    pub signed_in: Mutex<bool>,
    recent: Mutex<i32>,
    pub names: Mutex<Vec<String>>,
    pub counts: Mutex<Vec<i32>>,
    pub cloud_count: Mutex<i32>,
    pub local: Mutex<Vec<GalleryItemSummary>>,
    pub local_failure: Mutex<Option<Failure>>,
    /// The page sizes the local list asked for, in order.
    pub limits: Mutex<Vec<usize>>,
    pub random: Mutex<Option<GalleryItemSummary>>,
    pub cloud: Queue<Result<GalleryFavoritesPage, Failure>>,
    pub batches: Queue<Result<(), Failure>>,
}

impl Default for ScriptedFavorites {
    fn default() -> Self {
        Self {
            calls: Mutex::default(),
            signed_in: Mutex::new(true),
            recent: Mutex::new(-2),
            names: Mutex::new((0..10).map(|n| format!("Shelf {n}")).collect()),
            counts: Mutex::new((0..10).map(|n| 10 * (n + 1)).collect()),
            cloud_count: Mutex::new(550),
            local: Mutex::default(),
            local_failure: Mutex::default(),
            limits: Mutex::default(),
            random: Mutex::default(),
            cloud: Queue::default(),
            batches: Queue::default(),
        }
    }
}

impl ScriptedFavorites {
    /// The calls so far, in order.
    pub(crate) fn calls(&self) -> Vec<Call> {
        self.calls.locked().clone()
    }

    /// The category the screen opens with now.
    pub(crate) fn recent_now(&self) -> i32 {
        *self.recent.locked()
    }

    /// The category the screen opens with.
    pub(crate) fn remember_category(&self, category: i32) {
        *self.recent.locked() = category;
    }

    /// The local favorites are the galleries `gids`.
    pub(crate) fn fill_local(&self, gids: Range<i64>) {
        *self.local.locked() = gids.map(gallery).collect();
    }
}

impl Favorites for ScriptedFavorites {
    fn signed_in(&self) -> bool {
        *self.signed_in.locked()
    }

    fn recent_category(&self) -> i32 {
        *self.recent.locked()
    }

    fn set_recent_category(&self, category: i32) {
        self.calls.locked().push(Call::Recent(category));
        *self.recent.locked() = category;
    }

    fn names(&self) -> Vec<String> {
        self.names.locked().clone()
    }

    fn counts(&self) -> Vec<i32> {
        self.counts.locked().clone()
    }

    fn cloud_count(&self) -> i32 {
        *self.cloud_count.locked()
    }

    fn local_count(&self) -> usize {
        self.local.locked().len()
    }

    fn local(
        &self,
        keyword: Option<String>,
        offset: usize,
        limit: usize,
    ) -> Work<Result<LocalPage, Failure>> {
        self.calls
            .locked()
            .push(Call::Local(keyword.clone(), offset));
        self.limits.locked().push(limit);
        let result = if let Some(failure) = self.local_failure.locked().clone() {
            Err(failure)
        } else {
            let matching: Vec<GalleryItemSummary> = self
                .local
                .locked()
                .iter()
                .filter(|gallery| {
                    keyword
                        .as_ref()
                        .is_none_or(|word| gallery.title.contains(word))
                })
                .cloned()
                .collect();
            let end = (offset + limit).min(matching.len());
            Ok(LocalPage {
                galleries: matching[offset.min(end)..end].to_vec(),
                next: (end < matching.len()).then_some(end),
            })
        };
        Box::pin(async move { result })
    }

    fn random_local(&self) -> Option<GalleryItemSummary> {
        self.random.locked().clone()
    }

    fn cloud(&self, query: CloudQuery) -> Work<Result<GalleryFavoritesPage, Failure>> {
        self.calls.locked().push(Call::Cloud(query));
        let answer = self.cloud.next();
        Box::pin(async move { answer.await.expect("an answer") })
    }

    fn remember(&self, page: &GalleryFavoritesPage) {
        self.calls
            .locked()
            .push(Call::Remember(page.counts.clone()));
    }

    fn run_batch(
        &self,
        plan: Plan,
        galleries: Vec<GalleryItemSummary>,
        source: i32,
        destination: Option<i32>,
    ) -> Work<Result<(), Failure>> {
        self.calls.locked().push(Call::Batch {
            plan,
            gids: galleries.iter().map(|gallery| gallery.gallery_id).collect(),
            source,
            destination,
        });
        let answer = self.batches.next();
        Box::pin(async move { answer.await.expect("an answer") })
    }
}
