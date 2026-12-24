//! Reading the list and keeping its cards current.

use std::collections::{HashMap, HashSet};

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
    }

    pub(super) fn rebuild_sheet(&mut self) {
        self.sheet = self.read_sheet();
    }

    pub(super) fn refresh_reads(&mut self) {
        self.reads.clear();
        if self.options.show_progress && !self.shown.is_empty() {
            self.reads = self.details.read_pages(&self.shown);
        }
    }

    /// Reads which of the shown downloads have a newer version.
    pub(super) fn read_newer(&mut self) {
        self.newer = self.versions.newer(&self.shown);
    }

    /// Reads the newer versions again and marks the cards whose mark flipped.
    pub(super) fn refresh_marks(&mut self) {
        self.read_newer();
        for (index, card) in self.cards.iter_mut().enumerate() {
            let newer = self.newer.contains(&card.gallery.gallery_id);
            if card.newer != newer {
                card.newer = newer;
                self.changes.changed(index);
            }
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
                    &self.newer,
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
