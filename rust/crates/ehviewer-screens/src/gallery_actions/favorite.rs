//! Adding the gallery to the favorites or removing it.

use ehviewer_domain::entry_actions::{FavoriteEntry, Slot, favorite_entry, favorite_selection};
use ehviewer_domain::screen::common_operations::{Action as Step, Effect, Placement, plan};

use super::{GalleryActions, Message, NOT_FAVORITED, NOTE_LIMIT, Notice, Sheet};
use crate::env::Failure;
use crate::scope::Slot as Work;

impl GalleryActions {
    /// Adds the gallery to the favorites where the settings decide the slot,
    /// else asks.
    pub(super) fn add_favorite(&mut self) {
        let Some(gallery) = self.gallery.clone() else {
            return;
        };
        let entry = favorite_entry(
            self.details.signed_in(),
            Slot::from_id(gallery.favorite_slot),
            Slot::from_id(self.details.default_favorite_slot()),
            gallery.favorite_note.is_none(),
        );
        let placement = match entry {
            FavoriteEntry::Decided(_) => Placement::Decided,
            FavoriteEntry::Ask { fetch_note, .. } => Placement::Ask { fetch_note },
        };
        let effects = plan(Step::FavouriteRequested(placement));
        match entry {
            FavoriteEntry::Decided(slot) => {
                if effects.contains(&Effect::ApplyChosen) {
                    self.change_favorite(slot.map_or(NOT_FAVORITED, Slot::id), "", true);
                }
            }
            FavoriteEntry::Ask { remove_row, .. } => {
                if effects.contains(&Effect::FetchNote) {
                    self.favoring = Some(remove_row);
                    let work = self
                        .details
                        .favorite_note(gallery.gallery_id, gallery.token.clone());
                    self.scope
                        .spawn(&Work::default(), async move { Message::Note(work.await) });
                } else if effects.contains(&Effect::AskSlot) {
                    self.ask_slot(remove_row);
                }
            }
        }
    }

    /// The row picked in the favorite question, with the note typed there:
    /// the removal row (when there is one), the local favorites, then the ten
    /// cloud categories.
    pub fn pick_favorite_slot(&mut self, row: usize, note: &str) {
        let Some(Sheet::FavoriteSlot { remove_row, .. }) = self.sheet else {
            return;
        };
        let Ok(slot) = favorite_selection(row, remove_row) else {
            return;
        };
        self.sheet = None;
        let note: String = note.chars().take(NOTE_LIMIT).collect();
        self.change_favorite(slot.map_or(NOT_FAVORITED, Slot::id), &note, true);
        self.changes.bump();
    }

    pub(super) fn ask_slot(&mut self, remove_row: bool) {
        let Some(gallery) = &self.gallery else { return };
        self.sheet = Some(Sheet::FavoriteSlot {
            names: self.details.favorite_categories(),
            remove_row,
            current: gallery.favorite_slot,
            note: gallery
                .favorite_note
                .as_deref()
                .unwrap_or_default()
                .chars()
                .take(NOTE_LIMIT)
                .collect(),
        });
    }

    /// Moves the gallery to `slot` with `note`; `adding` names the message
    /// that follows.
    pub(super) fn change_favorite(&mut self, slot: i32, note: &str, adding: bool) {
        let Some(gallery) = self.gallery.clone() else {
            return;
        };
        let work = self.details.change_favorite(gallery, slot, note.to_owned());
        self.scope.spawn(&Work::default(), async move {
            Message::Favorite {
                adding,
                result: work.await,
            }
        });
    }

    /// The note of the cloud favorite arrived; a dismissed question ignores
    /// it.
    pub(super) fn note_fetched(&mut self, result: Result<String, Failure>) {
        let Some(remove_row) = self.favoring.take() else {
            return;
        };
        match result {
            Ok(note) => {
                if let Some(gallery) = &mut self.gallery {
                    gallery.favorite_note = Some(note);
                }
                self.ask_slot(remove_row);
            }
            Err(_) => self.favorite_ended(true, true),
        }
    }

    /// A favorite change ended.
    pub(super) fn favorite_ended(&mut self, adding: bool, failed: bool) {
        let effects = plan(Step::FavouriteChanged { adding, failed });
        self.notice = match effects.first() {
            Some(Effect::SayFavourited) => Some(Notice::Favorited),
            Some(Effect::SayFavouriteFailed) => Some(Notice::FavoriteFailed),
            Some(Effect::SayUnfavourited) => Some(Notice::Unfavorited),
            Some(Effect::SayUnfavouriteFailed) => Some(Notice::UnfavoriteFailed),
            _ => return,
        };
    }
}
