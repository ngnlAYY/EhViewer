//! Cached per-row download and reading-progress lookups shared across list
//! screens.

use std::collections::{HashMap, HashSet};

use crate::env::Details;

/// Cached download membership and reading progress keyed by gallery ID.
#[derive(Default)]
pub(crate) struct RowMeta {
    downloaded: HashSet<i64>,
    reads: HashMap<i64, i32>,
}

impl RowMeta {
    /// Refreshes cached download membership and reading progress for `gids`
    /// in two batched lookups.
    pub(crate) fn refresh(
        &mut self,
        details: &dyn Details,
        gids: impl Iterator<Item = i64>,
        include_reads: bool,
    ) {
        let gids: Vec<i64> = gids.collect();
        self.downloaded = details.has_downloads(&gids);
        if include_reads {
            self.reads = details.read_pages(&gids);
        } else {
            self.reads.clear();
        }
    }

    pub(crate) fn is_downloaded(&self, gallery_id: i64) -> bool {
        self.downloaded.contains(&gallery_id)
    }

    pub(crate) fn read_progress(&self, gallery_id: i64) -> Option<i32> {
        self.reads
            .get(&gallery_id)
            .copied()
            .filter(|&page| page > 0)
            .map(|page| page + 1)
    }
}
