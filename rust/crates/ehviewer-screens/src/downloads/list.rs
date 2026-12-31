//! Reading the list and keeping its cards current.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use ehviewer_download::item::state_code;

use super::view::Card;
use super::{DownloadsModel, cards};
use crate::env::DownloadItem;

impl DownloadsModel {
    /// Reads the list again: the downloads, the ones the filter shows and how
    /// far they were read.
    pub(super) fn reload(&mut self) {
        self.restoring = false;
        if self.shown_filter != self.filter {
            self.shown_filter.clone_from(&self.filter);
            self.search_bar_resets += 1;
        }
        self.options = self.downloads.options();
        self.items = self.downloads.items();
        self.shown = self.downloads.visible(
            self.filter.mode,
            self.filter.label.as_deref(),
            self.filter.state.map(state_code),
            &self.filter.keyword,
        );
        let shown: HashSet<i64> = self.shown.iter().copied().collect();
        self.selected.retain(|gid| shown.contains(gid));
        self.refresh_reads();
        self.read_newer();
        self.rebuild_cards();
        self.rebuild_sheet();
        self.close_stale_update();
    }

    /// The revision of [`row_changes`](Self::row_changes) at which the side
    /// sheet last changed.
    #[must_use]
    pub const fn sheet_revision(&self) -> u64 {
        self.sheet_revision
    }

    pub(super) fn rebuild_sheet(&mut self) {
        let sheet = self.read_sheet();
        if *self.sheet != sheet {
            self.sheet = Arc::new(sheet);
            self.changes.touched();
            self.sheet_revision = self.changes.revision();
        }
    }

    pub(super) fn refresh_reads(&mut self) {
        self.reads.clear();
        if self.options.show_progress && !self.shown.is_empty() {
            self.reads = self.details.read_pages(&self.shown);
        }
    }

    pub(super) fn rebuild_cards(&mut self) {
        let ex_hentai = self.lists.ex_hentai();
        let by_gid: HashMap<i64, &DownloadItem> =
            self.items.iter().map(|item| (item.gid(), item)).collect();
        let selected: HashSet<i64> = self.selected.iter().copied().collect();
        let cards: Vec<Card> = self
            .shown
            .iter()
            .filter_map(|gid| by_gid.get(gid).copied())
            .map(|item| {
                cards::card(
                    item,
                    self.options.japanese_title,
                    ex_hentai,
                    selected.contains(&item.gid()),
                    &self.reads,
                    self.pill(item.gid()),
                )
            })
            .collect();
        self.set_cards(cards);
    }

    /// Sets the check marks to the selection and marks the cards that flipped;
    /// nothing else of a card depends on it, so no card is built anew.
    pub(super) fn recheck_cards(&mut self) {
        let selected: HashSet<i64> = self.selected.iter().copied().collect();
        for (index, card) in self.cards.iter_mut().enumerate() {
            let checked = selected.contains(&card.gallery.gallery_id);
            if card.checked != checked {
                card.checked = checked;
                self.changes.changed(index);
            }
        }
    }

    /// Takes `cards` as the list and marks what reads differently.
    fn set_cards(&mut self, cards: Vec<Card>) {
        let appended = self.cards.len() <= cards.len()
            && self
                .cards
                .iter()
                .zip(&cards)
                .all(|(old, new)| old.gallery.gallery_id == new.gallery.gallery_id);
        if appended {
            for (index, (old, new)) in self.cards.iter().zip(&cards).enumerate() {
                if old != new {
                    self.changes.changed(index);
                }
            }
            if cards.len() > self.cards.len() {
                self.changes.grown(cards.len());
            }
        } else {
            self.changes.replaced(cards.len());
        }
        self.cards = cards;
    }
}
